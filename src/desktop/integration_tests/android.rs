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
