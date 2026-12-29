//! Real xdg-shell surfaces and wire keyboard events, with the Android profile.
use super::*;
use crate::{input, shell::SystemKey};

impl Harness {
    fn press_navigation(&mut self, key: SystemKey) {
        let w = self.state.display.size.w as f32;
        let h = self.state.display.size.h as f32;
        let home = self.state.windows.space.elements().next().is_none();
        let items = input::dock_items(&self.state);
        self.state
            .shell
            .reflow_dock(w, h, home, self.state.overview.visible(), &items);
        let area = self.state.shell.navigation_area(w, h);
        let x = area.x + area.w * (key as u32 as f32 + 0.5) / 3.;
        let pos = (f64::from(x), f64::from(area.y + area.h / 2.)).into();
        assert_eq!(self.state.shell.system_key(w, h, pos), Some(key));
        input::on_pointer_motion(&mut self.state, pos, 50);
        input::pointer_button(&mut self.state, 0x110, true, 51);
        input::pointer_button(&mut self.state, 0x110, false, 52);
        self.pump();
        assert!(self.state.swallowed_buttons.is_empty());
        assert!(self.state.forwarded_buttons.is_empty());
    }
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn android_back_delivers_exact_escape_pairs_and_home_restores_the_selected_task() {
    if !crate::config::android_test() {
        return;
    }
    let mut h = Harness::new();
    let _keyboard = h
        .client
        .seat
        .as_ref()
        .unwrap()
        .get_keyboard(&h.queue.handle(), ());
    let a = h.window("Notes", 60);
    let b = h.window("Photos", 90);
    assert_eq!(h.client.keyboard_focus, Some(1));
    assert!(h.state.window_props(&b).maximized);
    h.press_navigation(SystemKey::Back);
    assert_eq!(
        h.client.key_events,
        [(Some(1), 1, true), (Some(1), 1, false)]
    );
    h.client.key_events.clear();
    h.key(9, true);
    h.press_navigation(SystemKey::Back);
    assert_eq!(h.client.key_events, [(Some(1), 1, true)]);
    h.key(9, false);
    h.pump();
    assert_eq!(
        h.client.key_events,
        [(Some(1), 1, true), (Some(1), 1, false)]
    );
    h.client.key_events.clear();
    input::open_launcher(&mut h.state, crate::shell::navigation_rect(1920., 1080.));
    h.tap(38);
    assert_eq!(h.state.shell.launcher_query, "a");
    h.press_navigation(SystemKey::Back);
    assert!(h.state.shell.launcher_open);
    assert!(h.state.shell.launcher_query.is_empty());
    h.press_navigation(SystemKey::Back);
    assert!(!h.state.shell.launcher_open);
    assert!(h.client.key_events.is_empty());
    h.press_navigation(SystemKey::Home);
    assert!(h.state.window_props(&a).minimized && h.state.window_props(&b).minimized);
    assert_eq!(h.client.keyboard_focus, None);
    h.press_navigation(SystemKey::Recents);
    assert!(h.state.overview.open);
    let selected = h.state.overview.items[h.state.overview.selected]
        .window
        .clone();
    h.tap(36);
    h.pump();
    assert_eq!(h.state.windows.focused.as_ref(), Some(&selected));
    assert!(!h.state.window_props(&selected).minimized);
    assert!(
        h.client.key_events.is_empty(),
        "shell keys leaked to the client"
    );
    assert!(h.state.keyboard.pressed_keys().is_empty());
}

impl Harness {
    fn carousel_gesture(&mut self, r: crate::shell::RectF, dx: f64, dy: f64) {
        let start = (f64::from(r.x + r.w / 2.), f64::from(r.y + r.h / 2.));
        input::on_pointer_motion(&mut self.state, start.into(), 100);
        input::pointer_button(&mut self.state, 0x110, true, 101);
        input::on_pointer_motion(&mut self.state, (start.0 + dx, start.1 + dy).into(), 120);
        self.state.tick_overview(1. / 60.);
        input::pointer_button(&mut self.state, 0x110, false, 133);
        self.pump();
        self.state.sync_overview();
        assert!(self.state.swallowed_buttons.is_empty());
        assert!(self.state.forwarded_buttons.is_empty());
    }
}

#[test]
#[ignore = "requires real Wayland xdg-shell surfaces"]
fn android_recents_pans_pairs_cancels_and_closes_the_visible_app() {
    if !crate::config::android_test() {
        return;
    }
    let mut h = Harness::new();
    let a = h.window("Notes", 60);
    let b = h.window("Photos", 90);
    let c = h.window("Maps", 130);
    let (w, height) = (h.state.display.size.w as f32, h.state.display.size.h as f32);
    let layout = overview::Carousel::new(w, height);
    let main = layout.buttons(false);
    let choice = layout.buttons(true);
    let selected = |h: &Harness| {
        h.state.overview.items[h.state.overview.selected]
            .window
            .clone()
    };
    h.press_navigation(SystemKey::Recents);
    assert_eq!(selected(&h), c);
    // A diagonal movement follows the initial horizontal intent. It must
    // not send close to any app, even past the vertical close threshold.
    h.carousel_gesture(layout.preview, -250., -100.);
    assert_eq!(h.state.overview.recent_count(), (1, 3));
    assert_eq!(selected(&h), b);
    h.carousel_gesture(main[3].1, 0., 0.);
    assert_eq!(selected(&h), a);
    h.state.overview.scroll(-84., true);
    assert_eq!(selected(&h), b);
    h.carousel_gesture(main[1].1, 0., 0.);
    assert_eq!(h.state.overview.pending_split.as_ref().unwrap().window, b);
    h.carousel_gesture(choice[2].1, 0., 0.);
    assert!(h.state.overview.pending_split.is_none());
    assert!(h.state.overview.open);
    h.tap(110); // Home
    assert_eq!(selected(&h), c);
    h.carousel_gesture(main[1].1, 0., 0.);
    assert_eq!(selected(&h), b);
    h.carousel_gesture(choice[1].1, 0., 0.);
    assert_eq!(
        h.state.overview.pending_split.as_ref().unwrap().side,
        split::Side::Right
    );
    h.carousel_gesture(layout.preview, 0., 0.);
    assert!(!h.state.overview.open);
    let split = h.state.split.as_ref().unwrap();
    assert_eq!(split.left, b);
    assert_eq!(split.right, c);
    h.state.end_split();
    h.pump();
    h.press_navigation(SystemKey::Recents);
    let task = selected(&h);
    h.carousel_gesture(layout.preview, 14., -145.);
    assert_eq!(h.state.overview.recent_count().1, 2);
    assert!(!h.state.overview.items.iter().any(|i| i.window == task));
    // Removing the pressed client between a button down and up must never
    // close the app that takes its place.
    let r = main[2].1;
    let p = (f64::from(r.x + r.w / 2.), f64::from(r.y + r.h / 2.)).into();
    input::on_pointer_motion(&mut h.state, p, 170);
    input::pointer_button(&mut h.state, 0x110, true, 171);
    let gone = selected(&h);
    h.state.request_close_window(&gone);
    h.pump();
    h.state.sync_overview();
    input::pointer_button(&mut h.state, 0x110, false, 182);
    h.pump();
    h.state.sync_overview();
    assert_eq!(h.state.overview.recent_count(), (0, 1));
    h.carousel_gesture(main[2].1, 0., 0.);
    assert_eq!(h.state.overview.recent_count(), (0, 0));
    h.carousel_gesture(layout.open_apps(), 0., 0.);
    assert!(h.state.shell.launcher_open && !h.state.overview.open);
}
