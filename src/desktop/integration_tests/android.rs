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
    let active_card = |h: &Harness| {
        h.state
            .overview_pose(w, height, h.state.overview.selected)
            .visible_rect()
    };
    h.press_navigation(SystemKey::Recents);
    assert_eq!(selected(&h), c);
    // A diagonal movement follows the initial horizontal intent. It must
    // not send close to any app, even past the vertical close threshold.
    h.carousel_gesture(active_card(&h), -250., -100.);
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
    h.carousel_gesture(active_card(&h), 0., 0.);
    assert!(!h.state.overview.open);
    let split = h.state.split.as_ref().unwrap();
    assert_eq!(split.left, b);
    assert_eq!(split.right, c);
    h.state.end_split();
    h.pump();
    h.press_navigation(SystemKey::Recents);
    let task = selected(&h);
    h.carousel_gesture(active_card(&h), 14., -145.);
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

#[test]
#[ignore = "requires real Wayland xdg-shell surfaces"]
fn android_recents_entered_mid_launch_reverses_without_replacing_the_crop_or_activating_hidden_controls(
) {
    if !crate::config::android_test() {
        return;
    }
    let mut h = Harness::new();
    let app = h.window("Opening", 128);
    h.state.shell.set_reduce_motion(false);
    h.state.shell.set_window_launch_origin(
        &app,
        crate::shell::RectF {
            x: 120.,
            y: 120.,
            w: 60.,
            h: 60.,
        },
    );
    h.state.shell.window_frame_built(&app);
    h.state.shell.window_frame_presented();
    h.state.shell.tick(1. / 144.);
    h.state.shell.tick(0.06);
    let frame = h.state.window_frame_rect(&app).unwrap();
    let start = h.state.desktop_window_pose(&app, frame);
    let w = h.state.display.size.w as f32;
    let height = h.state.display.size.h as f32;
    let center =
        |r: crate::shell::RectF| (f64::from(r.x + 0.5 * r.w), f64::from(r.y + 0.5 * r.h)).into();
    h.state.open_overview();
    let pose = h.state.overview_pose(w, height, 0);
    assert_eq!(pose.visible_rect(), start.visible_rect());
    assert_eq!(pose.alpha, start.alpha);
    let close = overview::Carousel::new(w, height).buttons(false)[2].1;
    assert!(h.state.overview_hit(w, height, center(close)).is_none());
    h.state.tick_overview(0.04);
    let mid = h.state.overview_pose(w, height, 0);
    let hit = h
        .state
        .overview_hit(w, height, center(mid.visible_rect()))
        .unwrap();
    assert_eq!(hit.index, 0);
    assert_eq!(hit.action, overview::OverviewAction::Select);
    h.state.overview.close(false);
    assert_eq!(
        h.state.overview_pose(w, height, 0).visible_rect(),
        mid.visible_rect()
    );
    h.state.open_overview();
    assert_eq!(
        h.state.overview_pose(w, height, 0).visible_rect(),
        mid.visible_rect()
    );
    h.state.shell.set_reduce_motion(true);
    h.state.tick_overview(0.);
    assert_eq!(h.state.overview_pose(w, height, 0).alpha, 1.);
    h.state.overview.close(true);
    assert!(!h.state.overview.visible());
    assert_eq!(h.state.desktop_window_pose(&app, frame).target, frame);
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn android_home_to_recents_carries_departures_and_early_selection_reverses_one() {
    if !crate::config::android_test() {
        return;
    }
    let mut h = Harness::new();
    let a = h.window("Notes", 60);
    let b = h.window("Photos", 90);
    let w = h.state.display.size.w as f32;
    let height = h.state.display.size.h as f32;
    h.state.shell.set_reduce_motion(false);
    crate::input::show_home(&mut h.state);
    for window in [&a, &b] {
        assert!(h.state.shell.awaiting_window_frame(window));
        h.state.shell.window_frame_built(window);
    }
    h.state.shell.window_frame_presented();
    h.state.shell.tick(1. / 144.);
    h.state.shell.tick(0.06);
    let before = h.state.shell.departure_pose(&b).unwrap().1;
    assert!(before.alpha > 0. && before.alpha < 1.);
    h.state.open_overview();
    let order = h.state.overview_order();
    assert_eq!(order.len(), 2);
    let i = *order.last().unwrap();
    assert_eq!(h.state.overview.items[i].window, b);
    let start = h.state.overview_pose(w, height, i);
    assert_eq!(start.visible_rect(), before.visible_rect());
    assert_eq!(start.alpha, before.alpha);
    assert!(h.state.windows.focused.is_none());
    assert!(h.state.windows.space.elements().next().is_none());
    h.state.shell.tick(0.035);
    h.state.tick_overview(0.035);
    let mid = h.state.overview_pose(w, height, i);
    let r = mid.visible_rect();
    let center = (f64::from(r.x + 0.5 * r.w), f64::from(r.y + 0.5 * r.h)).into();
    let hit = h.state.overview_hit(w, height, center).unwrap();
    assert_eq!(hit.index, i);
    assert_eq!(hit.action, overview::OverviewAction::Select);
    h.state.overview_action(hit);
    let after = h.state.overview_pose(w, height, i);
    assert_eq!(mid.visible_rect(), after.visible_rect());
    assert_eq!(mid.alpha, after.alpha);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&b));
    assert!(h.state.shell.departure_pose(&b).is_none());
    assert!(h.state.shell.is_opening(&b));
    assert!(h.state.window_props(&a).minimized);
    h.state.shell.tick(2.);
    h.state.tick_overview(2.);
    assert!(!h.state.overview.visible());
    assert!(!h.state.shell.is_opening(&b));
    assert!(h.state.shell.departure_pose(&a).is_none());
}

#[test]
#[ignore = "requires real Wayland xdg-shell surfaces"]
fn android_recents_home_keeps_live_cards_through_reversal_and_early_restore() {
    if !crate::config::android_test() {
        return;
    }
    let mut h = Harness::new();
    let a = h.window("Notes", 60);
    let b = h.window("Photos", 90);
    let w = h.state.display.size.w as f32;
    let height = h.state.display.size.h as f32;
    h.state.shell.set_reduce_motion(false);
    h.state.open_overview();
    h.state.tick_overview(2.);
    h.state.overview.navigate(1, false);
    h.state.tick_overview(0.038);
    let order = h.state.overview_order();
    let poses = |state: &State| {
        (0..2)
            .map(|i| state.overview_pose(w, height, i))
            .collect::<Vec<_>>()
    };
    let before = poses(&h.state);
    input::show_home(&mut h.state);
    assert_eq!(order, h.state.overview_order());
    h.state.sync_overview();
    assert!(h.state.overview.items.iter().all(|item| !item.minimized));
    assert!(h.state.windows.focused.is_none());
    for window in [&a, &b] {
        assert!(h.state.window_props(window).minimized);
        assert!(h.state.shell.departure_pose(window).is_none());
    }
    for (a, b) in before.iter().zip(poses(&h.state)) {
        assert_eq!(a.visible_rect(), b.visible_rect());
        assert_eq!(a.alpha, b.alpha);
    }
    h.state.tick_overview(0.055);
    let retreat = poses(&h.state);
    for (a, b) in before.iter().zip(&retreat) {
        assert!(b.visible_rect().w < a.visible_rect().w);
        assert!(b.alpha < a.alpha && b.alpha > 0.);
    }
    h.state.open_overview();
    for (a, b) in retreat.iter().zip(poses(&h.state)) {
        assert_eq!(a.visible_rect(), b.visible_rect());
        assert_eq!(a.alpha, b.alpha);
    }
    h.state.tick_overview(0.037);
    let index = h.state.overview.selected;
    let selected = h.state.overview.items[index].window.clone();
    let start = h.state.overview_pose(w, height, index);
    h.state.overview_action(overview::OverviewHit {
        index,
        action: overview::OverviewAction::Select,
    });
    let end = h.state.overview_pose(w, height, index);
    assert_eq!(start.visible_rect(), end.visible_rect());
    assert_eq!(start.alpha, end.alpha);
    assert_eq!(h.state.windows.focused.as_ref(), Some(&selected));
    assert!(!h.state.shell.is_opening(&selected));
    h.state.tick_overview(2.);
    assert!(!h.state.overview.visible());
    assert_eq!(h.state.windows.space.elements().count(), 1);
    h.state.shell.set_reduce_motion(true);
    h.state.open_overview();
    input::show_home(&mut h.state);
    assert!(!h.state.overview.visible());
    assert!(h.state.windows.focused.is_none());
    assert!(h.state.windows.space.elements().next().is_none());
}

#[test]
#[ignore = "requires Wayland socket sendmsg permitted by the execution environment"]
fn android_home_before_a_cold_commit_leaves_a_restorable_task() {
    if !crate::config::android_test() {
        return;
    }
    let mut h = Harness::new();
    h.state.shell.set_reduce_motion(false);
    let app = crate::shell::Shell::builtin_settings().unwrap();
    let origin = crate::shell::RectF {
        x: 1380.,
        y: 120.,
        w: 56.,
        h: 56.,
    };
    h.state.shell.remember_app_launch(4, &app, origin);
    h.press_navigation(SystemKey::Home);
    let window = h.window("org.materialand.Settings", 80);
    assert!(h.state.window_props(&window).minimized);
    assert!(h.state.windows.focused.is_none());
    assert!(h.state.windows.space.element_location(&window).is_none());
    assert!(h.state.windows.recent.contains(&window));
    assert!(h.state.shell.departure_pose(&window).is_none());
    let serial = h.state.next_serial();
    h.state.restore_window(&window, serial);
    h.pump();
    assert_eq!(h.state.windows.focused.as_ref(), Some(&window));
    assert_eq!(
        h.state.window_frame_rect(&window).unwrap().y,
        crate::shell::top_inset()
    );
}
