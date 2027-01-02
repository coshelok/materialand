//! Winit owns only the host window/EGL framebuffer. Client coordinates stay logical.
#[cfg(feature = "inspection")]
mod inspection;
use crate::{app, graphics::scene, input, Result};
use calloop::{generic::Generic, EventLoop, Interest, Mode as PollMode, PostAction};
use smithay::{
    backend::{
        input::{AbsolutePositionEvent, Event, InputEvent},
        renderer::{damage::OutputDamageTracker, gles::GlesRenderer, Color32F, ImportDma},
        winit::{self, WinitEvent},
    },
    output::Mode,
    utils::{Physical, Size, Transform},
};
use std::{os::fd::AsFd, time::Instant};
pub fn run() -> Result<()> {
    #[cfg(feature = "inspection")]
    let mut trace = inspection::Trace::open()?;
    let (mut backend, events) = winit::init_from_attributes::<GlesRenderer>(
        ::winit::window::Window::default_attributes()
            .with_inner_size(::winit::dpi::PhysicalSize::new(1920, 1080))
            .with_title("MateriaLand")
            .with_visible(true),
    )?;
    backend.window().set_cursor_visible(false);
    let formats = backend
        .renderer()
        .dmabuf_formats()
        .iter()
        .copied()
        .collect();
    let mut event_loop = EventLoop::<Vec<WinitEvent>>::try_new()?;
    let (ping, source) = calloop::ping::make_ping()?;
    event_loop.handle().insert_source(source, |_, _, _| ())?;
    let wake = app::Wake(Some(ping));
    let (mut display, mut state) = app::create(formats, wake.clone())?;
    // Connect to the host before publishing our own socket to children.
    let listener = app::runtime::socket()?;
    let _bus = app::session_bus::SessionBus::start();
    state.notifications = crate::notifications::Notifications::start(wake.clone());
    let mut size = backend.window_size();
    let mut refresh = host_refresh(backend.window());
    resize(&mut state, size, refresh);
    let mut tracker = OutputDamageTracker::new(size, 1.0, Transform::Flipped180);
    let mut last_swap_size = None;
    let mut ticker = app::Ticker::new(&mut state, wake);
    let mut animating = false;
    let mut dirty = true;
    let handle = event_loop.handle();
    handle.insert_source(events, |event, _, pending| pending.push(event))?;
    for fd in [listener.as_fd(), display.as_fd()] {
        handle.insert_source(
            Generic::new(fd.try_clone_to_owned()?, Interest::READ, PollMode::Level),
            |_, _, _| Ok(PostAction::Continue),
        )?;
    }
    let mut pending = Vec::new();
    let mut next_frame = Instant::now();
    while state.running {
        let timeout = if dirty || animating {
            if !dirty {
                state.prepare_during_wait(next_frame.saturating_duration_since(Instant::now()));
            }
            next_frame.saturating_duration_since(Instant::now())
        } else {
            state.idle_delay()
        };
        event_loop.dispatch(timeout, &mut pending)?;
        let mut resize_to = None;
        for event in pending.drain(..) {
            match event {
                WinitEvent::Resized { size, .. } => resize_to = Some(size),
                WinitEvent::Redraw => dirty = true,
                WinitEvent::Focus(false) => {
                    input::cancel(&mut state);
                    dirty = true;
                }
                WinitEvent::CloseRequested => state.running = false,
                WinitEvent::Input(event) => {
                    #[cfg(feature = "inspection")]
                    trace.input();
                    dirty = true;
                    match event {
                        InputEvent::Keyboard { event } => input::on_keyboard(&mut state, &event),
                        InputEvent::PointerMotionAbsolute { event } => {
                            let location = event.position_transformed(state.display.size);
                            input::on_pointer_motion(&mut state, location, event.time_msec());
                        }
                        InputEvent::PointerButton { event } => {
                            input::on_pointer_button(&mut state, &event)
                        }
                        InputEvent::PointerAxis { event } => {
                            input::on_pointer_axis::<winit::WinitInput>(&mut state, event)
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if !state.running {
            break;
        }
        let next_refresh = host_refresh(backend.window());
        if next_refresh != refresh {
            refresh = next_refresh;
            resize(&mut state, size, refresh);
            dirty = true;
        }
        let budget = app::frame_interval(Some(refresh));
        if let Some(next) = resize_to.filter(|next| next.w > 0 && next.h > 0 && *next != size) {
            size = next;
            resize(&mut state, size, refresh);
            tracker = OutputDamageTracker::new(size, 1.0, Transform::Flipped180);
            dirty = true;
        }
        app::clients::accept(&mut display, &listener)?;
        dirty |= app::clients::dispatch(&mut display, &mut state)? > 0;
        if let Some(settings) = &ticker.settings {
            dirty |= settings.poll(&mut state,|args,state|{
                if args["op"]=="display"{Ok(serde_json::json!({"nested":true,"width":state.display.size.w,"height":state.display.size.h,"refresh":refresh}))}
                else{Err("The host controls this output".into())}
            });
        }
        if Instant::now() < next_frame {
            // A worker or client may have woken us before the next presentation slot.
            dirty = true;
            continue;
        }
        let frame_start = Instant::now();
        let was_animating = animating;
        animating = ticker.tick(&mut state, budget);
        #[cfg(feature = "inspection")]
        trace.tick(frame_start, refresh, animating);
        dirty |= was_animating || animating;
        if dirty && size.w > 0 && size.h > 0 {
            // Smithay keeps the EGL window bound between swaps. On the first frame
            // or after a resize the fresh tracker requests the entire output.
            // Bind errors leave the scene dirty; a later event/tick can retry safely.
            // On Mesa, querying buffer age can latch the old back buffer
            // before Winit has resized its EGL window. A fresh tracker needs
            // a complete frame in any case.
            let age = if last_swap_size == Some(size) {
                backend.buffer_age().unwrap_or(0)
            } else {
                0
            };
            let rendered = match backend.bind() {
                Ok((renderer, mut framebuffer)) => {
                    state.validate_imports(renderer);
                    let elements = scene::build_ui(&mut state, renderer, size);
                    #[cfg(feature = "inspection")]
                    trace.scene();
                    let result = tracker
                        .render_output(renderer, &mut framebuffer, age, &elements, Color32F::BLACK)
                        .map(|result| result.damage.cloned())
                        .map_err(|error| tracing::warn!(?error, "nested frame failed"));
                    #[cfg(feature = "inspection")]
                    trace.render(renderer, &framebuffer, size, matches!(result, Ok(Some(_))));
                    result
                }
                Err(error) => {
                    tracing::warn!(?error, "nested framebuffer unavailable");
                    Err(())
                }
            };
            if let Ok(damage) = rendered {
                if let Some(rects) = damage {
                    backend.submit(Some(&rects))?;
                    last_swap_size = Some(size);
                    #[cfg(feature = "inspection")]
                    trace.submit(backend.renderer());
                }
                state.shell.window_frame_presented();
                scene::send_frames_all(&state);
                display.flush_clients()?;
                dirty = false;
            }
        }
        #[cfg(feature = "inspection")]
        trace.finish(&state)?;
        next_frame = frame_start + budget;
    }
    Ok(())
}
fn host_refresh(window: &::winit::window::Window) -> i32 {
    window
        .current_monitor()
        .and_then(|monitor| monitor.refresh_rate_millihertz())
        .and_then(|refresh| i32::try_from(refresh).ok())
        .filter(|refresh| *refresh > 0)
        .unwrap_or(60_000)
}
fn resize(state: &mut crate::desktop::State, size: Size<i32, Physical>, refresh: i32) {
    if size.w > 0 && size.h > 0 {
        state.set_output_mode(Mode { size, refresh });
    }
}
