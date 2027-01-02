//! In-process Wayland clients exercise actual configure/ack/buffer transactions.
use super::*;
use smithay::reexports::wayland_protocols::xdg::activation::v1::client::{
    xdg_activation_token_v1, xdg_activation_v1,
};
use smithay::reexports::{
    rustix::fs::{memfd_create, MemfdFlags},
    wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base},
    wayland_server::Display,
};
use std::{fs::File, io::Write, os::fd::AsFd, os::unix::net::UnixStream, sync::Arc};
use wayland_client::{
    delegate_noop,
    protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_registry, wl_shm, wl_shm_pool, wl_surface,
    },
    Connection, Dispatch, QueueHandle,
};
#[derive(Default)]
struct Client {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm: Option<xdg_wm_base::XdgWmBase>,
    windows: Vec<ClientWindow>,
    activation: Option<xdg_activation_v1::XdgActivationV1>,
    seat: Option<wayland_client::protocol::wl_seat::WlSeat>,
    tokens: Vec<String>,
    keyboard_focus: Option<usize>,
    key_events: Vec<(Option<usize>, u32, bool)>,
}
struct ClientWindow {
    surface: wl_surface::WlSurface,
    xdg: xdg_surface::XdgSurface,
    top: xdg_toplevel::XdgToplevel,
    size: (i32, i32),
    color: u8,
    closed: bool,
    ignore_close: bool,
    close_requests: usize,
    defer_configures: bool,
    pending_configures: Vec<(u32, (i32, i32))>,
}
impl Dispatch<wl_registry::WlRegistry, ()> for Client {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind(name, version.min(4), qh, ()))
                }
                "wl_shm" => state.shm = Some(registry.bind(name, 1, qh, ())),
                "xdg_wm_base" => state.wm = Some(registry.bind(name, version.min(5), qh, ())),
                "xdg_activation_v1" => state.activation = Some(registry.bind(name, 1, qh, ())),
                "wl_seat" => state.seat = Some(registry.bind(name, 1, qh, ())),
                _ => {}
            }
        }
    }
}
impl Dispatch<xdg_wm_base::XdgWmBase, ()> for Client {
    fn event(
        _: &mut Self,
        wm: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm.pong(serial);
        }
    }
}
impl Dispatch<xdg_toplevel::XdgToplevel, usize> for Client {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => {
                // Zero is the client's choice, not a one-pixel configure.
                if width > 0 {
                    state.windows[*index].size.0 = width;
                }
                if height > 0 {
                    state.windows[*index].size.1 = height;
                }
            }
            xdg_toplevel::Event::Close => {
                let window = &mut state.windows[*index];
                window.close_requests += 1;
                if window.ignore_close {
                    return;
                }
                window.closed = true;
                window.top.destroy();
                window.xdg.destroy();
                window.surface.destroy();
            }
            _ => {}
        }
    }
}
impl Dispatch<xdg_surface::XdgSurface, usize> for Client {
    fn event(
        state: &mut Self,
        _xdg: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        index: &usize,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            if state.windows[*index].closed {
                return;
            }
            let size = state.windows[*index].size;
            if state.windows[*index].defer_configures {
                state.windows[*index]
                    .pending_configures
                    .push((serial, size));
            } else {
                state.commit_configure(*index, serial, size, qh);
            }
        }
    }
}
impl Client {
    fn commit_configure(
        &self,
        index: usize,
        serial: u32,
        size: (i32, i32),
        qh: &QueueHandle<Self>,
    ) {
        let window = &self.windows[index];
        window.xdg.ack_configure(serial);
        let (w, h) = size;
        let fd = memfd_create("materialand-test", MemfdFlags::CLOEXEC).unwrap();
        let mut file = File::from(fd);
        let pixels = [window.color, 80, 120, 255].repeat((w * h) as usize);
        file.write_all(&pixels).unwrap();
        let pool = self
            .shm
            .as_ref()
            .unwrap()
            .create_pool(file.as_fd(), w * h * 4, qh, ());
        let buffer = pool.create_buffer(0, w, h, w * 4, wl_shm::Format::Argb8888, qh, ());
        window.xdg.set_window_geometry(0, 0, w, h);
        window.surface.attach(Some(&buffer), 0, 0);
        window.surface.damage(0, 0, w, h);
        window.surface.commit();
        pool.destroy();
        buffer.destroy();
    }
}

delegate_noop!(Client: ignore wl_compositor::WlCompositor);
delegate_noop!(Client: ignore wl_shm::WlShm);
delegate_noop!(Client: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Client: ignore wl_surface::WlSurface);
delegate_noop!(Client: ignore wl_buffer::WlBuffer);
delegate_noop!(Client: ignore xdg_activation_v1::XdgActivationV1);
delegate_noop!(Client: ignore wayland_client::protocol::wl_seat::WlSeat);
impl Dispatch<wl_keyboard::WlKeyboard, ()> for Client {
    fn event(
        client: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { surface, .. } => {
                client.keyboard_focus = client.windows.iter().position(|w| w.surface == surface);
            }
            wl_keyboard::Event::Leave { .. } => client.keyboard_focus = None,
            wl_keyboard::Event::Key { key, state, .. } => client.key_events.push((
                client.keyboard_focus,
                key,
                state == wayland_client::WEnum::Value(wl_keyboard::KeyState::Pressed),
            )),
            _ => {}
        }
    }
}
impl Dispatch<xdg_activation_token_v1::XdgActivationTokenV1, ()> for Client {
    fn event(
        state: &mut Self,
        _: &xdg_activation_token_v1::XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token } = event {
            state.tokens.push(token);
        }
    }
}
struct Harness {
    display: Display<State>,
    state: State,
    connection: Connection,
    queue: wayland_client::EventQueue<Client>,
    client: Client,
    _registry: wl_registry::WlRegistry,
    server_client: smithay::reexports::wayland_server::Client,
}
impl Harness {
    fn key(&mut self, code: u32, pressed: bool) {
        use smithay::backend::input::KeyState;
        crate::input::keyboard_event(
            &mut self.state,
            code.into(),
            if pressed {
                KeyState::Pressed
            } else {
                KeyState::Released
            },
            20,
        );
    }
    fn tap(&mut self, code: u32) {
        self.key(code, true);
        self.key(code, false);
    }
    fn activation_token(&mut self, serial: Serial, source: usize) -> String {
        let request = self
            .client
            .activation
            .as_ref()
            .unwrap()
            .get_activation_token(&self.queue.handle(), ());
        request.set_serial(serial.into(), self.client.seat.as_ref().unwrap());
        request.set_surface(&self.client.windows[source].surface);
        request.commit();
        self.pump();
        request.destroy();
        self.client.tokens.pop().unwrap()
    }
    fn new() -> Self {
        let mut display = Display::<State>::new().unwrap();
        let mut state = State::new(
            &mut display,
            Fonts::load().unwrap(),
            vec![],
            vec![],
            ThemeSpec::default(),
        );
        state.shell.set_reduce_motion(true);
        let (a, b) = UnixStream::pair().unwrap();
        let server_client = display
            .handle()
            .insert_client(a, Arc::new(ClientState::default()))
            .unwrap();
        let connection = Connection::from_socket(b).unwrap();
        let queue = connection.new_event_queue();
        let registry = connection.display().get_registry(&queue.handle(), ());
        let mut harness = Self {
            display,
            state,
            connection,
            queue,
            client: Client::default(),
            _registry: registry,
            server_client,
        };
        harness.pump();
        assert!(harness.client.wm.is_some());
        harness
    }
    fn pump(&mut self) {
        for _ in 0..20 {
            self.connection.flush().unwrap();
            self.display.dispatch_clients(&mut self.state).unwrap();
            self.display
                .backend()
                .flush(Some(self.server_client.id()))
                .unwrap();
            if let Some(guard) = self.connection.prepare_read() {
                let backend = self.connection.backend();
                let fd = backend.poll_fd();
                let mut pollfd = libc::pollfd {
                    fd: std::os::fd::AsRawFd::as_raw_fd(&fd),
                    events: libc::POLLIN,
                    revents: 0,
                };
                // A bounded poll allows queued events to arrive without a blocking roundtrip.
                let ready = unsafe { libc::poll(&mut pollfd, 1, 2) };
                if ready > 0 {
                    guard.read().unwrap();
                }
            }
            self.queue.dispatch_pending(&mut self.client).unwrap();
        }
    }
    fn window(&mut self, title: &str, color: u8) -> Window {
        self.window_with_role(title, color, None, None)
    }
    fn window_with_role(
        &mut self,
        title: &str,
        color: u8,
        parent: Option<usize>,
        max: Option<(i32, i32)>,
    ) -> Window {
        let index = self.client.windows.len();
        let qh = self.queue.handle();
        let surface = self
            .client
            .compositor
            .as_ref()
            .unwrap()
            .create_surface(&qh, ());
        let xdg = self
            .client
            .wm
            .as_ref()
            .unwrap()
            .get_xdg_surface(&surface, &qh, index);
        let top = xdg.get_toplevel(&qh, index);
        top.set_title(title.into());
        top.set_app_id(title.into());
        top.set_min_size(240, 180);
        if let Some(parent) = parent {
            top.set_parent(Some(&self.client.windows[parent].top));
        }
        if let Some((w, h)) = max {
            top.set_max_size(w, h);
        }
        self.client.windows.push(ClientWindow {
            surface: surface.clone(),
            xdg,
            top,
            size: (400, 300),
            color,
            closed: false,
            ignore_close: false,
            close_requests: 0,
            defer_configures: false,
            pending_configures: Vec::new(),
        });
        surface.commit();
        self.pump();
        self.state
            .windows
            .order
            .iter()
            .find(|window| self.state.window_meta(window).title == title)
            .unwrap()
            .clone()
    }
}
#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn opening_window_consumes_hits_on_content_outside_its_xdg_geometry() {
    let mut h = Harness::new();
    let window = h.window("Extended client content", 180);
    let client = &h.client.windows[0];
    client
        .xdg
        .set_window_geometry(40, 40, client.size.0 - 80, client.size.1 - 80);
    client.surface.commit();
    h.pump();
    h.state.shell.set_reduce_motion(false);
    h.state.shell.set_window_launch_origin(
        &window,
        crate::shell::RectF {
            x: 200.0,
            y: 300.0,
            w: 100.0,
            h: 100.0,
        },
    );
    let frame = h.state.window_frame_rect(&window).unwrap();
    let pose = h.state.shell.window_presentation(&window, frame);
    let origin = h.state.window_surface_origin(&window);
    let source = (f64::from(origin.x + 10), f64::from(origin.y + 10));
    let point = Point::from((
        f64::from(frame.x.round())
            + (source.0 - f64::from(frame.x.round())) * pose.scale()
            + f64::from((pose.target.x - frame.x).round()),
        f64::from(frame.y.round())
            + (source.1 - f64::from(frame.y.round())) * f64::from(pose.target.h / frame.h)
            + f64::from((pose.target.y - frame.y).round()),
    ));
    assert!(
        !pose.target.contains(point),
        "fixture is outside the animated frame"
    );
    assert!(
        matches!(h.state.window_under(point), Some(super::hit_test::WindowHit::Opening(hit)) if hit == window)
    );
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn titlebar_release_outside_or_under_overlay_does_not_close_the_client() {
    use smithay::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;
    let mut h = Harness::new();
    let window = h.window("Titlebar controls", 180);
    h.state
        .request_mode(window.toplevel().unwrap().clone(), Mode::ServerSide);
    h.pump();
    assert!(h.state.window_server_decor(&window));
    let geometry = h.state.windows.space.element_geometry(&window).unwrap();
    let layout = crate::shell::decor_layout(geometry);
    let point = Point::from((f64::from(layout.close.0), f64::from(layout.close.1)));
    crate::input::on_pointer_motion(&mut h.state, point, 1);
    h.state
        .shell
        .decoration_controls
        .begin(window.clone(), crate::shell::DecorButton::Close);
    h.pump();
    assert_eq!(
        h.client.windows[0].close_requests, 0,
        "press does not close"
    );
    crate::input::finish_compositor_press(&mut h.state, (0.0, 0.0).into());
    h.pump();
    assert_eq!(
        h.client.windows[0].close_requests, 0,
        "release outside cancels"
    );

    h.state
        .shell
        .decoration_controls
        .begin(window.clone(), crate::shell::DecorButton::Close);
    h.state.swallowed_buttons.insert(0x110);
    crate::input::prepare_shell_overlay(&mut h.state);
    h.state.shell.set_launcher_open(true);
    h.state.shell.launcher_open = true;
    h.state.swallowed_buttons.remove(&0x110);
    crate::input::finish_compositor_press(&mut h.state, point);
    h.pump();
    assert_eq!(
        h.client.windows[0].close_requests, 0,
        "overlay blocks release"
    );
    assert!(
        h.state.shell.launcher_open,
        "old release must not close the new overlay"
    );
    h.state.shell.launcher_open = false;
    h.state.shell.set_launcher_open(false);

    h.state
        .shell
        .decoration_controls
        .begin(window.clone(), crate::shell::DecorButton::Close);
    crate::input::finish_compositor_press(&mut h.state, point);
    h.pump();
    assert_eq!(h.client.windows[0].close_requests, 1);
    assert!(!h.state.windows.props.contains_key(&window));
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn activation_needs_recent_user_input_and_tokens_are_consumed() {
    let mut h = Harness::new();
    let source = h.window("Source", 180);
    let target = h.window("Target", 200);
    h.state.minimize_window(&target);
    h.pump();
    assert_eq!(h.state.windows.focused.as_ref(), Some(&source));
    let serial = h.state.next_serial();
    // Merely knowing a serial does not authorize a background focus request.
    let token = h.activation_token(serial, 0);
    h.client
        .activation
        .as_ref()
        .unwrap()
        .activate(token, &h.client.windows[1].surface);
    h.pump();
    assert!(h.state.window_props(&target).minimized);
    assert_eq!(h.state.activation_state.tokens().count(), 0);

    h.state
        .record_activation_input(serial, &source.wl_surface().unwrap());
    let token = h.activation_token(serial, 0);
    assert_eq!(h.state.activation_state.tokens().count(), 1);
    // One delivered event may issue only one valid token.
    let duplicate = h.activation_token(serial, 0);
    h.client
        .activation
        .as_ref()
        .unwrap()
        .activate(duplicate, &h.client.windows[1].surface);
    h.pump();
    assert!(h.state.window_props(&target).minimized);
    h.client
        .activation
        .as_ref()
        .unwrap()
        .activate(token.clone(), &h.client.windows[1].surface);
    h.pump();
    assert!(!h.state.window_props(&target).minimized);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&target));
    assert_eq!(h.state.activation_state.tokens().count(), 0);
    h.state.minimize_window(&target);
    h.client
        .activation
        .as_ref()
        .unwrap()
        .activate(token, &h.client.windows[1].surface);
    h.pump();
    assert!(h.state.window_props(&target).minimized);

    let serial = h.state.next_serial();
    h.state.activation_inputs.record(
        serial,
        h.server_client.id(),
        Instant::now() - std::time::Duration::from_secs(6),
    );
    h.activation_token(serial, 0);
    assert_eq!(h.state.activation_state.tokens().count(), 0);
}
#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn rejected_close_keeps_window_visible_and_save_dialog_accessible() {
    for reduced in [false, true] {
        let mut h = Harness::new();
        h.state.shell.set_reduce_motion(reduced);
        let window = h.window("Unsaved document", 180);
        h.client.windows[0].ignore_close = true;
        h.state.request_close_window(&window);
        h.pump();
        assert_eq!(h.client.windows[0].close_requests, 1);
        let frame = h.state.window_frame_rect(&window).unwrap();
        for _ in 0..180 {
            h.state.shell.tick(1.0 / 60.0);
            let pose = h.state.shell.window_presentation(&window, frame);
            assert_eq!(pose.alpha, 1.0);
            assert_eq!(pose.target, frame);
            assert!(h.state.window_has_content(&window));
        }
        assert_eq!(h.state.windows.focused.as_ref(), Some(&window));
        let dialog = h.window("Save changes?", 200);
        assert_eq!(h.state.windows.focused.as_ref(), Some(&dialog));
        h.state.request_close_window(&dialog);
        h.pump();
        assert!(h.state.window_has_content(&window));
        // A cancelled request must not suppress a later explicit close.
        h.client.windows[0].ignore_close = false;
        h.state.request_close_window(&window);
        h.pump();
        assert_eq!(h.client.windows[0].close_requests, 2);
        assert!(!h.state.windows.props.contains_key(&window));
    }
}
#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn real_clients_survive_overview_minimize_split_resize_and_pair_member_close() {
    let mut h = Harness::new();
    let a = h.window("App A", 180);
    let b = h.window("App B", 220);
    assert!(h.state.window_has_content(&a) && h.state.window_has_content(&b));
    h.state.minimize_window(&a);
    h.pump();
    assert!(h.state.window_props(&a).minimized);
    h.state.open_overview();
    h.pump();
    assert_eq!(h.state.overview.items.len(), 2);
    let index = h
        .state
        .overview
        .items
        .iter()
        .position(|item| item.window == a)
        .unwrap();
    h.state.overview_action(overview::OverviewHit {
        index,
        action: overview::OverviewAction::Select,
    });
    h.pump();
    assert!(!h.state.window_props(&a).minimized);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&a));
    h.state.open_overview();
    let first = h
        .state
        .overview
        .items
        .iter()
        .position(|item| item.window == a)
        .unwrap();
    let second = h
        .state
        .overview
        .items
        .iter()
        .position(|item| item.window == b)
        .unwrap();
    let split_hit = |index| overview::OverviewHit {
        index,
        action: overview::OverviewAction::Split,
    };
    h.state.overview_action(split_hit(first));
    assert_eq!(
        h.state.overview.pending_split.as_ref().map(|c| &c.window),
        Some(&a)
    );
    // Tapping the same icon cancels selection; a second app completes the pair.
    h.state.overview_action(split_hit(first));
    assert!(h.state.overview.pending_split.is_none());
    h.state.overview_action(split_hit(first));
    let original_mode = h.state.display.handle.current_mode().unwrap();
    h.state.set_output_mode(Mode {
        size: (400, 768).into(),
        refresh: original_mode.refresh,
    });
    h.pump();
    h.state.overview_action(split_hit(second));
    assert!(h.state.split.is_none());
    assert_eq!(
        h.state.overview.pending_split.as_ref().map(|c| &c.window),
        Some(&a)
    );
    assert!(h.state.overview.notice.is_some());
    h.state.set_output_mode(original_mode);
    h.pump();
    h.state.overview_action(split_hit(second));
    assert!(h.state.overview.pending_split.is_none());
    assert!(!h.state.overview.open);
    assert_eq!(
        h.state
            .split
            .as_ref()
            .map(|split| (&split.left, &split.right)),
        Some((&a, &b))
    );
    h.pump();
    assert!(h.state.split.is_some());
    let divider = h.state.split_divider().unwrap();
    // The enlarged grab zone deliberately overlaps each paired client's CSD.
    for dx in [-9.0, 0.0, 9.0] {
        let point = (
            f64::from(divider.x + divider.w / 2.0 + dx),
            f64::from(divider.y + 100.0),
        )
            .into();
        assert!(h.state.split_divider_hit(point));
    }
    h.state.cursor = (
        f64::from(divider.x + divider.w / 2.0 + 9.0),
        f64::from(divider.y + 100.0),
    )
        .into();
    h.state.begin_split_drag();
    let center_before = h.state.split_divider().unwrap().x;
    h.state.move_split_divider(h.state.cursor.x as f32);
    assert_eq!(
        h.state.split_divider().unwrap().x,
        center_before,
        "off-center grab moved the divider"
    );
    h.state.move_split_divider(850.0);
    h.state.tick_split(1.0 / 144.0);
    h.pump();
    let left = h.state.split_area_for(&a).unwrap();
    let right = h.state.split_area_for(&b).unwrap();
    assert_eq!(a.geometry().size, left.size);
    assert_eq!(b.geometry().size, right.size);
    assert!(left.loc.x + left.size.w < right.loc.x);
    assert_eq!(left.loc.x, h.state.available_area().loc.x);
    assert_eq!(
        right.loc.x + right.size.w,
        h.state.available_area().loc.x + h.state.available_area().size.w
    );
    h.state.finish_interaction(0x110);
    assert!(h.state.split.is_some());
    // A client resize request on either inner edge resizes the pair, not one
    // restored floating window in the middle of the screen.
    for (window, edges) in [
        (
            &a,
            ResizeEdges {
                right: true,
                ..Default::default()
            },
        ),
        (
            &b,
            ResizeEdges {
                left: true,
                ..Default::default()
            },
        ),
    ] {
        let geometry = h.state.windows.space.element_geometry(window).unwrap();
        h.state.begin_resize(window.clone(), edges, geometry, 0x110);
        assert!(matches!(h.state.interaction, Interaction::SplitDivider));
        assert!(h.state.split.is_some());
        h.state.finish_interaction(0x110);
    }
    assert!(
        matches!(h.state.window_under((f64::from(left.loc.x+20),f64::from(left.loc.y+30)).into()),Some(super::hit_test::WindowHit::Client{window,..}) if window==a)
    );
    h.state.set_output_mode(Mode {
        size: (1024, 768).into(),
        refresh: 144_000,
    });
    h.pump();
    assert!(h.state.split.is_some());
    assert_eq!(a.geometry().size, h.state.split_area_for(&a).unwrap().size);
    h.state.request_close_window(&a);
    h.pump();
    assert!(!h.state.windows.props.contains_key(&a));
    assert!(h.state.split.is_none());
    assert!(h.state.window_has_content(&b));
    assert!(b.toplevel().unwrap().alive());
}
#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn overview_close_sends_a_real_close_and_maximizing_exits_split() {
    let mut h = Harness::new();
    let a = h.window("One", 180);
    let b = h.window("Two", 210);
    // Tablet mode maximizes primary windows on creation. Start both windows
    // floating so `original` is the size the split must restore.
    h.state.set_maximized(&a, false);
    h.state.set_maximized(&b, false);
    h.pump();
    let original = b.geometry().size;
    h.state.set_maximized(&b, true);
    h.pump();
    h.state.start_split(a.clone(), b.clone(), split::Side::Left);
    h.pump();
    h.state.set_maximized(&a, true);
    h.pump();
    assert!(h.state.split.is_none());
    assert_eq!(b.geometry().size, original);
    h.state.open_overview();
    let index = h
        .state
        .overview
        .items
        .iter()
        .position(|item| item.window == b)
        .unwrap();
    h.state.overview_action(overview::OverviewHit {
        index,
        action: overview::OverviewAction::Close,
    });
    h.pump();
    h.state.sync_overview();
    assert!(!h.state.overview.items.iter().any(|item| item.window == b));
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn minimizing_unmaps_input_immediately_and_restore_reverses_the_visual() {
    let mut h = Harness::new();
    let a = h.window("Background", 180);
    let b = h.window("Foreground", 220);
    h.state.shell.set_reduce_motion(false);
    h.state.minimize_window(&b);
    assert!(h.state.window_props(&b).minimized);
    assert!(h.state.windows.space.element_location(&b).is_none());
    assert_eq!(h.state.windows.focused.as_ref(), Some(&a));
    assert!(h.state.shell.departure_pose(&b).is_some());
    h.state.shell.window_frame_built(&b);
    h.state.shell.window_frame_presented();
    for _ in 0..8 {
        h.state.shell.tick(1.0 / 120.0);
    }
    let (_, before) = h.state.shell.departure_pose(&b).unwrap();
    let center = (
        f64::from(before.target.x + before.target.w / 2.0),
        f64::from(before.target.y + before.target.h / 2.0),
    )
        .into();
    assert!(
        matches!(h.state.window_under(center), Some(hit_test::WindowHit::Opening(w)) if w == b)
    );
    let serial = h.state.next_serial();
    h.state.restore_window(&b, serial);
    assert!(!h.state.window_props(&b).minimized);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&b));
    assert!(h.state.shell.departure_pose(&b).is_none());
    let frame = h.state.window_frame_rect(&b).unwrap();
    let after = h.state.shell.window_presentation(&b, frame);
    assert!((before.target.w - after.target.w).abs() < 0.01);
    assert!((before.target.x - after.target.x).abs() < 0.01);
    assert_eq!(before.alpha, after.alpha);
    h.state.minimize_window(&b);
    h.state.shell.set_reduce_motion(true);
    assert!(h.state.shell.departure_pose(&b).is_none());
    assert!(h.state.window_props(&b).minimized);
    h.state.restore_window(&b, serial);
    assert!(!h.state.shell.is_opening(&b));
    assert!(h.state.window_has_content(&b));
}
#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn tablet_primary_windows_fill_workarea_while_dialogs_remain_floating() {
    let mut h = Harness::new();
    let primary = h.window("Primary", 180);
    assert!(h.state.window_props(&primary).maximized);
    assert_eq!(
        primary.geometry().size,
        h.state.window_available_area(&primary).size
    );
    let dialog = h.window_with_role("Dialog", 190, Some(0), None);
    assert!(!h.state.window_props(&dialog).maximized);
    assert_eq!(dialog.geometry().size, (400, 300).into());
    let parent_geometry = h.state.windows.space.element_geometry(&primary).unwrap();
    let dialog_geometry = h.state.windows.space.element_geometry(&dialog).unwrap();
    assert_eq!(
        dialog_geometry.loc.x,
        parent_geometry.loc.x + (parent_geometry.size.w - 400) / 2
    );
    let utility = h.window_with_role("Utility", 200, None, Some((400, 300)));
    assert!(!h.state.window_props(&utility).maximized);
    assert!(utility.geometry().size.w <= 400 && utility.geometry().size.h <= 300);
    let late = h.window("Late parent", 210);
    assert!(h.state.window_props(&late).tablet_managed);
    h.client.windows[3]
        .top
        .set_parent(Some(&h.client.windows[0].top));
    h.pump();
    assert!(!h.state.window_props(&late).maximized);
    assert!(!h.state.window_props(&late).tablet_managed);
    h.state.set_maximized(&primary, false);
    h.pump();
    assert!(!h.state.window_props(&primary).maximized);
    assert!(!h.state.window_props(&primary).tablet_managed);
}
#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn mode_transitions_wait_for_latest_commit_and_keep_stale_buffers_inside_the_old_contour() {
    let mut h = Harness::new();
    let window = h.window("Mode transitions", 180);
    h.state.set_maximized(&window, false);
    h.pump();
    let original = h.state.window_frame_rect(&window).unwrap();
    let location = h.state.windows.space.element_location(&window).unwrap();
    h.state.shell.set_reduce_motion(false);
    h.client.windows[0].defer_configures = true;
    h.state.set_fullscreen(&window, true);
    h.pump();
    assert!(!h.state.has_fullscreen_window());
    assert_eq!(
        h.state.windows.space.element_location(&window),
        Some(location)
    );
    assert_eq!(
        h.state.mode_window_pose(&window, original).unwrap().target,
        original
    );
    let old = *h.client.windows[0].pending_configures.last().unwrap();
    h.state.set_fullscreen(&window, false);
    h.pump();
    let latest = *h.client.windows[0].pending_configures.last().unwrap();
    assert_ne!(old.0, latest.0);
    h.client
        .commit_configure(0, old.0, old.1, &h.queue.handle());
    h.pump();
    assert!(h.state.windows.pending_mode.contains_key(&window));
    assert!(!h.state.has_fullscreen_window());
    let source = h.state.window_frame_rect(&window).unwrap();
    assert_eq!(
        h.state.window_transition_contour(&window, source),
        Some(original)
    );
    let pose = h.state.mode_window_pose(&window, source).unwrap();
    assert!((pose.target.w / source.w - pose.target.h / source.h).abs() < 0.00001);
    h.client
        .commit_configure(0, latest.0, latest.1, &h.queue.handle());
    h.pump();
    assert!(!h.state.windows.pending_mode.contains_key(&window));
    assert_eq!(
        h.state.shell.window_geometry_contour(&window),
        Some(original)
    );
    h.state.shell.window_frame_built(&window);
    h.state.shell.window_frame_presented();
    h.state.shell.tick(0.016);
    h.state.shell.set_reduce_motion(true);
    assert!(h.state.shell.window_geometry_contour(&window).is_none());
    assert!(h.state.window_has_content(&window));
}
#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn split_with_delayed_buffers_preserves_aspect_and_consumes_transformed_hits() {
    let mut h = Harness::new();
    let left = h.window("Split left", 100);
    let right = h.window("Split right", 180);
    h.client.windows[0].defer_configures = true;
    h.client.windows[1].defer_configures = true;
    assert!(h
        .state
        .start_split(left.clone(), right.clone(), split::Side::Left));
    h.pump();
    for window in [&left, &right] {
        let source = h.state.window_frame_rect(window).unwrap();
        let pose = h.state.split_pose(window, source).unwrap();
        let contour = h.state.window_transition_contour(window, source).unwrap();
        assert!((pose.target.w / source.w - pose.target.h / source.h).abs() < 0.00001);
        let center = (
            f64::from(contour.x + contour.w / 2.0),
            f64::from(contour.y + contour.h / 2.0),
        )
            .into();
        assert!(
            matches!(h.state.window_under(center), Some(hit_test::WindowHit::Opening(hit)) if &hit == window)
        );
    }
    h.state.move_split_divider(700.0);
    h.state.tick_split(1.0 / 60.0);
    h.state.end_split();
    assert!(h.state.windows.pending_mode.contains_key(&left));
    assert!(h.state.windows.pending_mode.contains_key(&right));
    for window in h.client.windows.iter_mut().take(2) {
        window.defer_configures = false;
    }
    h.pump();
    assert!(!h.state.windows.pending_mode.contains_key(&left));
    assert!(!h.state.windows.pending_mode.contains_key(&right));
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn pinned_app_restores_last_used_window_after_home() {
    let mut h = Harness::new();
    let app = crate::config::AppEntry {
        name: "Editor".into(),
        exec: "editor".into(),
        icon: "editor".into(),
        actions: Default::default(),
        search_terms: Default::default(),
        desktop_id: None,
        desktop_file: Some("/applications/editor.desktop".into()),
        terminal: false,
    };
    h.state.shell.pinned = vec![app];
    let first = h.window("First", 160);
    let second = h.window("Second", 180);
    for window in &h.client.windows {
        window.top.set_app_id("editor".into());
        window.surface.commit();
    }
    h.pump();
    for (selected, other) in [(&first, &second), (&second, &first)] {
        let serial = h.state.next_serial();
        h.state.focus_window(Some(selected.clone()), serial);
        let before = h.state.windows.recent.clone();
        crate::input::show_home(&mut h.state);
        assert_eq!(h.state.windows.recent, before);
        let items = crate::input::dock_items(&h.state);
        assert!(
            matches!(&items[1],crate::shell::DockItem::Focus {window,pinned:true,..} if window == selected)
        );
        assert!(
            matches!(&items[2],crate::shell::DockItem::Focus {window,pinned:false,..} if window == other)
        );
        let size = h.state.display.size;
        h.state.shell.sync_dock(size.w as f32, &items);
        let r = h
            .state
            .shell
            .dock_item_rect(size.w as f32, size.h as f32, items.len(), 1);
        h.state.shell.press_dock = Some(1);
        crate::input::finish_compositor_press(
            &mut h.state,
            ((r.x + r.w / 2.) as f64, (r.y + r.h / 2.) as f64).into(),
        );
        assert_eq!(h.state.windows.focused.as_ref(), Some(selected));
        assert!(!h.state.window_props(selected).minimized);
        assert!(h.state.window_props(other).minimized);
        let serial = h.state.next_serial();
        h.state.restore_window(other, serial);
        h.pump();
    }
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn horizontal_swipe_switches_the_last_two_tasks_and_respects_overlays() {
    let mut h = Harness::new();
    let _older = h.window("Older", 100);
    let first = h.window("First", 160);
    let second = h.window("Second", 180);
    let swipe = |state: &mut State, dx, cancelled| {
        crate::input::swipe_begin(state, "pad".into(), 3);
        crate::input::swipe_update(state, "pad", dx, 1.0, 20);
        crate::input::swipe_end(state, "pad", cancelled, 30);
    };
    h.state.minimize_window(&first);
    for reduced in [true, false] {
        h.state.shell.set_reduce_motion(reduced);
        assert_eq!(h.state.windows.focused.as_ref(), Some(&second));
        swipe(&mut h.state, 110., true);
        assert_eq!(h.state.windows.focused.as_ref(), Some(&second));
        swipe(&mut h.state, -110., false);
        assert_eq!(h.state.windows.focused.as_ref(), Some(&first));
        assert!(!h.state.window_props(&first).minimized);
        swipe(&mut h.state, 110., false);
        assert_eq!(h.state.windows.focused.as_ref(), Some(&second));
        h.state.open_overview();
        swipe(&mut h.state, 110., false);
        assert!(h.state.overview.open);
        assert_eq!(h.state.windows.focused.as_ref(), Some(&second));
        h.state.overview.close(true);
        h.pump();
    }
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn app_menu_restores_the_selected_window_and_never_redirects_a_stale_row() {
    let mut h = Harness::new();
    let app = crate::config::AppEntry {
        name: "Editor".into(),
        exec: "editor".into(),
        icon: "editor".into(),
        search_terms: Default::default(),
        desktop_id: None,
        desktop_file: Some("/applications/editor.desktop".into()),
        terminal: false,
        actions: Default::default(),
    };
    h.state.shell.pinned = vec![app.clone()];
    let first = h.window("First", 160);
    let second = h.window("Second", 180);
    for window in &h.client.windows {
        window.top.set_app_id("editor".into());
        window.surface.commit();
    }
    h.pump();
    h.state.minimize_window(&first);
    let anchor = (300., 480.).into();
    let pick = |state: &mut State, index: usize| {
        let menu = state.shell.app_menu.as_mut().unwrap();
        let size = state.display.size;
        let button = menu.layout(size.w as f32, size.h as f32).button(index);
        menu.pressed = Some(index);
        (f64::from(button.x + 12.), f64::from(button.y + 12.)).into()
    };
    h.state.show_app_menu(app.clone(), anchor);
    let menu = h.state.shell.app_menu.as_ref().unwrap();
    let crate::shell::MenuTarget::Shortcut { windows, .. } = &menu.target else {
        panic!("expected a shortcut menu")
    };
    assert_eq!(
        windows.as_slice(),
        [
            (second.clone(), "Second".into()),
            (first.clone(), "First".into())
        ]
    );
    let pos = pick(&mut h.state, 3);
    crate::input::finish_compositor_press(&mut h.state, pos);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&first));
    assert!(!h.state.window_props(&first).minimized);
    h.state.show_app_menu(app, anchor);
    let pos = pick(&mut h.state, 3);
    h.state.request_close_window(&second);
    h.pump();
    assert!(!h.state.windows.order.contains(&second));
    crate::input::finish_compositor_press(&mut h.state, pos);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&first));
    assert!(h.state.shell.app_menu.is_none());
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn launcher_search_restores_a_minimized_window_by_title() {
    use crate::{input, shell};
    let mut h = Harness::new();
    h.state.shell.set_reduce_motion(true);
    let draft = h.window("Draft Report", 160);
    let current = h.window("Other", 180);
    h.state.minimize_window(&draft);
    input::open_launcher(
        &mut h.state,
        shell::RectF {
            x: 0.,
            y: 0.,
            w: 40.,
            h: 40.,
        },
    );
    let size = h.state.display.size;
    let (w, height) = (size.w as f32, size.h as f32);
    h.state.shell.set_scope(shell::Scope::Windows);
    h.state.shell.select_result(w, height, 1);
    h.client.windows[1].top.set_title("Other (playing)".into());
    h.client.windows[1].surface.commit();
    h.pump();
    assert!(h.state.sync_search_windows(&input::dock_items(&h.state)));
    assert_eq!(h.state.shell.launcher_selection, Some(1));
    let shell::SearchItem::Window(index) = h.state.shell.search_results()[1] else {
        panic!("expected the minimized window");
    };
    assert_eq!(h.state.shell.result_window(index).as_ref(), Some(&draft));
    h.state.shell.clear_launcher_query();
    for c in "draft".chars() {
        h.state.shell.launcher_push(c);
    }
    assert!(matches!(
        h.state.shell.search_results().first(),
        Some(shell::SearchItem::Window(_))
    ));
    assert!(h.state.shell.result_app(0).is_none());
    let row = h.state.shell.result_layout(w, height).rect(0, 0.);
    let point = (f64::from(row.right() - 30.), f64::from(row.y + row.h / 2.)).into();
    assert_eq!(
        h.state.shell.launcher_hit(w, height, point),
        shell::LauncherHit::Tile(0)
    );
    h.state.shell.press_launch = Some(0);
    input::finish_compositor_press(&mut h.state, point);
    assert!(!h.state.shell.launcher_open);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&draft));
    assert!(!h.state.window_props(&draft).minimized);
    assert!(!h.state.window_props(&current).minimized);
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn titlebar_drag_waits_for_restore_and_resizes_from_the_outer_shadow() {
    use crate::{input, shell};
    use smithay::input::pointer::{CursorIcon, CursorImageStatus};
    use smithay::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;
    let mut h = Harness::new();
    let window = h.window("Editor", 180);
    h.state
        .request_mode(window.toplevel().unwrap().clone(), Mode::ServerSide);
    h.pump();
    assert!(h.state.window_props(&window).maximized);
    let geom = |state: &State| state.windows.space.element_geometry(&window).unwrap();
    let title = |state: &State| {
        let header = shell::decor_layout(geom(state)).titlebar;
        Point::from((
            f64::from(header.x + header.w * 0.5),
            f64::from(header.y + header.h * 0.5),
        ))
    };
    let click = |state: &mut State, time| {
        input::pointer_button(state, 0x110, true, time);
        input::pointer_button(state, 0x110, false, time + 10);
    };
    let full = geom(&h.state);
    let grip = title(&h.state);
    input::on_pointer_motion(&mut h.state, grip, 1);
    input::pointer_button(&mut h.state, 0x110, true, 10);
    input::on_pointer_motion(&mut h.state, grip + Point::from((2., 1.)), 20);
    assert_eq!(geom(&h.state), full);
    assert!(h.state.window_props(&window).maximized);
    h.client.windows[0].defer_configures = true;
    input::on_pointer_motion(&mut h.state, grip + Point::from((35., 80.)), 30);
    h.pump();
    assert!(!h.state.window_props(&window).maximized);
    assert_eq!(
        geom(&h.state),
        full,
        "old buffer remains at the old location"
    );
    let new_grip = grip + Point::from((100., 160.));
    input::on_pointer_motion(&mut h.state, new_grip, 40);
    let latest = *h.client.windows[0].pending_configures.last().unwrap();
    h.client.windows[0].defer_configures = false;
    h.client
        .commit_configure(0, latest.0, latest.1, &h.queue.handle());
    h.pump();
    assert_eq!(title(&h.state), new_grip);
    input::pointer_button(&mut h.state, 0x110, false, 60);
    assert!(matches!(h.state.interaction, Interaction::None));
    let normal = geom(&h.state);
    click(&mut h.state, 100);
    assert!(
        !h.state.window_props(&window).maximized,
        "a drag breaks the double click"
    );
    click(&mut h.state, 260);
    h.pump();
    assert!(h.state.window_props(&window).maximized);
    assert_eq!(geom(&h.state), full);
    input::on_pointer_motion(&mut h.state, grip, 500);
    click(&mut h.state, 600);
    click(&mut h.state, 800);
    h.pump();
    assert_eq!(geom(&h.state), normal);
    let edge = (f64::from(normal.loc.x - 4), f64::from(normal.loc.y + 100)).into();
    input::on_pointer_motion(&mut h.state, edge, 870);
    assert!(matches!(
        input::cursor_image(&h.state),
        CursorImageStatus::Named(CursorIcon::EwResize)
    ));
    input::pointer_button(&mut h.state, 0x110, true, 900);
    input::on_pointer_motion(&mut h.state, edge - Point::from((56., 0.)), 920);
    input::pointer_button(&mut h.state, 0x110, false, 940);
    h.pump();
    assert_eq!(geom(&h.state).size.w, normal.size.w + 56);
    assert_eq!(geom(&h.state).loc.x, normal.loc.x - 56);
    assert!(h.state.swallowed_buttons.is_empty());
    assert!(h.state.forwarded_buttons.is_empty());

    let latest_grip = title(&h.state);
    input::on_pointer_motion(&mut h.state, latest_grip, 1000);
    input::pointer_button(&mut h.state, 0x110, true, 1020);
    input::on_pointer_motion(&mut h.state, latest_grip + Point::from((10., 20.)), 1040);
    h.state.minimize_window(&window);
    input::on_pointer_motion(&mut h.state, latest_grip + Point::from((50., 50.)), 1060);
    input::pointer_button(&mut h.state, 0x110, false, 1080);
    assert!(h.state.windows.space.element_location(&window).is_none());
    assert!(h.state.window_props(&window).minimized);
    assert!(h.state.swallowed_buttons.is_empty());
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn switcher_keeps_focus_until_alt_release_and_preserves_wire_key_pairs() {
    let mut h = Harness::new();
    let _keyboard = h
        .client
        .seat
        .as_ref()
        .unwrap()
        .get_keyboard(&h.queue.handle(), ());
    let a = h.window("Notes", 64);
    let b = h.window("Editor", 128);
    let c = h.window("Terminal", 200);
    h.state.minimize_window(&b);
    h.pump();
    assert_eq!(h.client.keyboard_focus, Some(2));

    // Alt-Tab, another step and reverse. Only the original client sees Alt.
    h.key(64, true);
    h.tap(23);
    let picker = h.state.switcher.as_ref().unwrap();
    assert_eq!(picker.windows, [c.clone(), b.clone(), a.clone()]);
    assert_eq!(picker.selected, 1);
    h.tap(23);
    assert_eq!(h.state.switcher.as_ref().unwrap().selected, 2);
    h.key(50, true);
    h.tap(23);
    h.key(50, false);
    assert_eq!(h.state.switcher.as_ref().unwrap().selected, 1);
    h.pump();
    assert_eq!(h.client.keyboard_focus, Some(2));
    assert!(h.state.window_props(&b).minimized);
    h.key(64, false);
    h.pump();
    assert_eq!(h.state.windows.focused.as_ref(), Some(&b));
    assert_eq!(h.client.keyboard_focus, Some(1));
    assert!(!h.state.window_props(&b).minimized);
    assert_eq!(
        h.client.key_events,
        [
            (Some(2), 56, true),
            (Some(2), 42, true),
            (Some(2), 42, false),
            (Some(2), 56, false)
        ]
    );

    // Reverse wrap from the front. Escape keeps the former MRU order.
    h.client.key_events.clear();
    h.key(64, true);
    h.key(50, true);
    h.tap(23);
    h.key(50, false);
    let picker = h.state.switcher.as_ref().unwrap();
    assert_eq!(picker.windows[picker.selected], a);
    h.tap(9);
    h.key(64, false);
    h.pump();
    assert!(h.state.switcher.is_none());
    assert_eq!(h.client.keyboard_focus, Some(1));
    assert!(h
        .client
        .key_events
        .iter()
        .all(|(index, key, _)| *index == Some(1) && matches!(key, 42 | 56)));

    // Seat pause while Tab is physically down. Late releases must be inert.
    h.client.key_events.clear();
    h.key(64, true);
    h.key(23, true);
    crate::input::cancel(&mut h.state);
    h.key(64, false);
    h.key(23, false);
    h.pump();
    assert!(h.state.switcher.is_none());
    assert!(h.state.swallowed_keys.is_empty());
    assert!(h.state.keyboard.pressed_keys().is_empty());
    assert_eq!(
        h.client.key_events,
        [(Some(1), 56, true), (Some(1), 56, false)]
    );

    // From Home the first chord returns to the most recently active task.
    crate::input::show_home(&mut h.state);
    h.key(64, true);
    h.key(23, true);
    assert_eq!(h.state.switcher.as_ref().unwrap().selected, 0);
    h.key(64, false);
    h.key(23, false);
    h.pump();
    assert_eq!(h.client.keyboard_focus, Some(1));
    assert_eq!(h.state.windows.focused.as_ref(), Some(&b));
    assert!(!h.state.window_props(&b).minimized);
    assert!(h.state.window_props(&a).minimized && h.state.window_props(&c).minimized);
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn switcher_pointer_and_window_removal_cannot_activate_a_different_card() {
    use crate::input;
    let mut h = Harness::new();
    let a = h.window("Notes", 64);
    let b = h.window("Editor", 128);
    let c = h.window("Terminal", 200);
    let point = |state: &State, index| {
        let r = state
            .switcher
            .as_ref()
            .unwrap()
            .layout(state.display.size)
            .card(index);
        Point::from((f64::from(r.x + r.w * 0.5), f64::from(r.y + r.h * 0.5)))
    };
    h.key(64, true);
    h.tap(23);
    let p1 = point(&h.state, 1);
    let p2 = point(&h.state, 2);
    input::on_pointer_motion(&mut h.state, p1, 21);
    input::pointer_button(&mut h.state, 0x110, true, 22);
    input::on_pointer_motion(&mut h.state, p2, 23);
    input::pointer_button(&mut h.state, 0x110, false, 24);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&c));
    assert!(h.state.switcher.is_some());
    input::pointer_button(&mut h.state, 0x110, true, 25);
    input::pointer_button(&mut h.state, 0x110, false, 26);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&a));
    assert!(h.state.switcher.is_none());
    h.key(64, false);
    assert!(!h.state.shell.consume_menu_release);
    h.key(64, true);
    h.tap(23);
    let p = point(&h.state, 1);
    input::on_pointer_motion(&mut h.state, p, 30);
    input::pointer_button(&mut h.state, 0x110, true, 31);
    h.state.request_close_window(&c);
    h.pump();
    assert!(h.state.switcher.is_none());
    input::pointer_button(&mut h.state, 0x110, false, 32);
    h.key(64, false);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&a));
    assert!(h.state.swallowed_buttons.is_empty());
    assert!(!h.state.shell.consume_menu_release);

    h.key(64, true);
    h.tap(23);
    input::on_pointer_motion(&mut h.state, (100., 100.).into(), 40);
    input::pointer_button(&mut h.state, 0x110, true, 41);
    input::pointer_button(&mut h.state, 0x110, false, 42);
    h.key(64, false);
    assert!(h.state.switcher.is_none());
    assert_eq!(h.state.windows.focused.as_ref(), Some(&a));
    assert!(h.state.forwarded_buttons.is_empty());
    h.key(64, true);
    h.tap(23);
    h.tap(36);
    h.key(64, false);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&b));
}

mod switcher_render;

mod window_keys;

mod android;
