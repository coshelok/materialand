use super::*;
#[test]
fn inertia_distance_is_independent_of_refresh_rate() {
    let expected = coast(1000.0, 0.5, 9.0);
    for hz in [30, 60, 144, 240, 360] {
        let (mut distance, mut speed) = (0.0, 1000.0);
        for _ in 0..hz / 2 {
            let step = coast(speed, 1.0 / f64::from(hz), 9.0);
            distance += step.0;
            speed = step.1;
        }
        assert!((distance - expected.0).abs() < 0.00001);
        assert!((speed - expected.1).abs() < 0.00001);
    }
}

fn state() -> (smithay::reexports::wayland_server::Display<State>, State) {
    let mut display = smithay::reexports::wayland_server::Display::new().unwrap();
    let apps = (0..96)
        .map(|i| config::AppEntry {
            name: format!("App {i}"),
            exec: "/bin/true".into(),
            icon: String::new(),
            terminal: false,
            actions: Default::default(),
            search_terms: Default::default(),
            desktop_id: None,
            desktop_file: Some(format!("/apps/{i}.desktop").into()),
        })
        .collect();
    let mut state = State::new(
        &mut display,
        crate::graphics::text::Fonts::load().unwrap(),
        apps,
        vec![],
        crate::theme::ThemeSpec::default(),
    );
    state.shell.set_reduce_motion(true);
    state.shell.launcher_open = true;
    state.shell.set_launcher_open(true);
    state.shell.set_reduce_motion(false);
    let r = shell::launcher_viewport(state.display.size.w as f32, state.display.size.h as f32);
    state.cursor = (f64::from(r.x + r.w / 2.0), f64::from(r.y + r.h / 2.0)).into();
    (display, state)
}
fn flick(state: &mut State) {
    assert!(input(state, "pad".into(), None, Some(20.0), 1000));
    assert!(input(state, "pad".into(), None, Some(20.0), 1016));
    assert!(input(state, "pad".into(), None, Some(0.0), 1020));
}
#[test]
fn finger_motion_is_direct_release_coasts_and_touch_stops_it() {
    let (_display, mut state) = state();
    flick(&mut state);
    assert_eq!(state.shell.launcher_scroll(), 40.0);
    assert!(state.touchpad_scroll.coasting);
    input(&mut state, "pad".into(), Some(0.0), None, 1021);
    assert!(
        state.touchpad_scroll.coasting,
        "a second axis stop must not cancel the flick"
    );
    assert!(tick(&mut state, 1.0 / 144.0));
    assert!(state.shell.launcher_scroll() > 40.0);
    stop(&mut state);
    let stopped = state.shell.launcher_scroll();
    assert!(!tick(&mut state, 0.1));
    state.shell.tick(0.1);
    assert_eq!(state.shell.launcher_scroll(), stopped);
}
#[test]
fn pauses_boundaries_and_reduced_motion_do_not_leave_inertia_running() {
    let (_display, mut state) = state();
    input(&mut state, "pad".into(), None, Some(20.0), 1000);
    input(&mut state, "pad".into(), None, Some(20.0), 1016);
    input(&mut state, "pad".into(), None, Some(0.0), 1500);
    assert!(!tick(&mut state, 0.1));
    state.shell.set_reduce_motion(true);
    flick(&mut state);
    assert!(!tick(&mut state, 0.1));
    state.shell.set_reduce_motion(false);
    flick(&mut state);
    for _ in 0..300 {
        tick(&mut state, 1.0 / 60.0);
    }
    assert!(!state.touchpad_scroll.coasting);
    state.shell.scroll_launcher(1920.0, 1080.0, 100000.0);
    state.shell.follow_touchpad_scroll();
    flick(&mut state);
    assert!(!tick(&mut state, 1.0 / 60.0));
}
#[test]
fn changed_layers_consume_the_old_sequence_without_scrolling_the_new_panel() {
    let (_display, mut state) = state();
    input(&mut state, "pad".into(), None, Some(20.0), 1000);
    super::super::navigation::open_shade(&mut state, true);
    input(&mut state, "pad".into(), None, Some(200.0), 1016);
    input(&mut state, "pad".into(), None, Some(0.0), 1020);
    assert_eq!(state.shell.shade_scroll, 0.0);
    assert!(!tick(&mut state, 0.1));
}
#[test]
fn device_and_column_ownership_survive_cursor_motion() {
    let (_display, mut state) = state();
    state.shell.set_reduce_motion(true);
    state.shell.launcher_open = false;
    state.shell.set_launcher_open(false);
    state.shell.set_quick_settings_open(true);
    state.shell.notifications = crate::notifications::Snapshot {
        available: true,
        items: (0..40)
            .map(|id| crate::notifications::Notice {
                id,
                app: "App".into(),
                summary: "Message".into(),
                body: "body".into(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let rect = shell::notification_panel(1920.0, 1080.0);
    state.cursor = (
        f64::from(rect.x + rect.w / 2.0),
        f64::from(rect.y + rect.h / 2.0),
    )
        .into();
    input(&mut state, "pad".into(), None, Some(20.0), 1000);
    let before = state.shell.touchpad_scroll_positions();
    input(&mut state, "other".into(), None, Some(100.0), 1010);
    assert_eq!(before, state.shell.touchpad_scroll_positions());
    state.cursor = (100.0, 400.0).into();
    input(&mut state, "pad".into(), None, Some(20.0), 1016);
    assert_eq!(state.shell.shade_scroll, 0.0);
    assert!(state.shell.touchpad_scroll_positions().2 > before.2);
}
#[test]
fn home_turns_one_existing_page_per_horizontal_sequence_and_ignores_vertical_motion() {
    let (_display, mut state) = state();
    state.shell.set_reduce_motion(true);
    state.shell.launcher_open = false;
    state.shell.set_launcher_open(false);
    // State::new uses an in-memory workspace until load_home is requested.
    let per_page = shell::home_layout(1920.0, 1080.0).per_page;
    state
        .shell
        .place_home_app(state.shell.apps[0].clone(), per_page)
        .unwrap();
    let grid = shell::home_layout(1920.0, 1080.0).grid;
    state.cursor = (f64::from(grid.x + 60.0), f64::from(grid.y + 60.0)).into();
    input(&mut state, "pad".into(), Some(1.0), Some(100.0), 1000);
    assert_eq!(
        state
            .shell
            .home_drop_index(1920.0, 1080.0, state.cursor)
            .unwrap()
            / per_page,
        0
    );
    input(&mut state, "pad".into(), Some(80.0), Some(1.0), 1016);
    assert_eq!(
        state
            .shell
            .home_drop_index(1920.0, 1080.0, state.cursor)
            .unwrap()
            / per_page,
        1
    );
    input(&mut state, "pad".into(), Some(180.0), None, 1032);
    assert_eq!(
        state
            .shell
            .home_drop_index(1920.0, 1080.0, state.cursor)
            .unwrap()
            / per_page,
        1
    );
    input(&mut state, "pad".into(), Some(0.0), None, 1048);
    input(&mut state, "pad".into(), Some(-80.0), None, 1064);
    assert_eq!(
        state
            .shell
            .home_drop_index(1920.0, 1080.0, state.cursor)
            .unwrap()
            / per_page,
        0
    );
}

fn workspace() -> (smithay::reexports::wayland_server::Display<State>, State) {
    let (display, mut state) = state();
    state.display.size = (1920, 1080).into();
    state.shell.set_reduce_motion(true);
    state.shell.launcher_open = false;
    state.shell.set_launcher_open(false);
    state.shell.sync_home_context(1920., 1080., true, false);
    let per_page = shell::home_layout(1920., 1080.).per_page;
    for i in 0..3 {
        let app = state.shell.apps[i].clone();
        state.shell.place_home_app(app, per_page * i + 5).unwrap();
    }
    state.shell.set_reduce_motion(false);
    state.cursor = (1300., 501.).into();
    assert_eq!(state.shell.home_pages(1920., 1080.), 3);
    (display, state)
}

#[test]
fn android_home_page_pointer_geometry_is_held_reversible_and_cancellable() {
    if !config::android_test() {
        return;
    }
    let (_display, mut s) = workspace();
    let pitch = shell::home_layout(1920., 1080.).page_pitch(config::design().home.page_gap);
    let start = s.shell.home_tile_rect(1920., 1080., 0);
    on_pointer_motion(&mut s, (1300., 501.).into(), 0);
    pointer_button(&mut s, BTN_LEFT, true, 1);
    for (time, dx) in [(16, 270.), (32, 531.), (48, 320.)] {
        on_pointer_motion(&mut s, (1300. - dx, 501.).into(), time);
        let x = s.shell.home_tile_rect(1920., 1080., 0).x;
        assert!(
            (x - start.x + dx as f32).abs() < 0.001,
            "{time}, {x}, {}",
            start.x
        );
        assert!((s.shell.home_page_position() - dx as f32 / pitch).abs() < 1e-5);
        assert!(!s.shell.tick(1.));
        assert_eq!(s.shell.home_tile_rect(1920., 1080., 0).x, x);
    }
    let before = s.shell.home_page_position();
    cancel_swipe(&mut s);
    assert_eq!(s.shell.home_page_position(), before);
    pointer_button(&mut s, BTN_LEFT, false, 64);
    assert!(s.swallowed_buttons.is_empty() && s.forwarded_buttons.is_empty());
    assert!(!s.shell.tick(1.));
    assert_eq!(s.shell.home_page_position(), 0.);
    assert!(!s.shell.launcher_open && !s.shell.quick_settings_open);
}

#[test]
fn android_home_page_one_motion_flick_keeps_the_press_and_expires_on_hold() {
    if !config::android_test() {
        return;
    }
    for (time, page) in [(56, 1), (156, 0)] {
        let (_display, mut s) = workspace();
        on_pointer_motion(&mut s, (1300., 501.).into(), 0);
        pointer_button(&mut s, BTN_LEFT, true, 1);
        on_pointer_motion(&mut s, (1050., 501.).into(), 39);
        on_pointer_motion(&mut s, (1050., 501.).into(), time);
        pointer_button(&mut s, BTN_LEFT, false, time);
        assert_eq!(s.shell.home_page(), page);
        s.shell.tick(1.);
        assert_eq!(s.shell.home_page_position(), page as f32);
    }
}

#[test]
fn android_home_page_finger_ignores_stale_velocity_cross_axis_stop_and_other_devices() {
    if !config::android_test() {
        return;
    }
    let (_display, mut s) = workspace();
    let travel = 2. * f64::from(config::design().input.touchpad.swipe_distance);
    for (pause, target) in [(true, 0), (false, 1)] {
        assert!(input(&mut s, "pad".into(), Some(travel * 0.1), None, 10));
        assert!(input(&mut s, "pad".into(), Some(travel * 0.2), None, 26));
        assert!(input(&mut s, "other".into(), Some(travel), None, 27));
        assert!(input(&mut s, "pad".into(), None, Some(0.), 28));
        let p = s.shell.home_page_position();
        assert!((p - 0.3).abs() < 1e-5);
        assert!(!tick(&mut s, 1.));
        assert_eq!(s.shell.home_page_position(), p);
        assert!(input(
            &mut s,
            "pad".into(),
            Some(0.),
            None,
            if pause { 500 } else { 29 }
        ));
        assert_eq!(s.shell.home_page_position(), p);
        assert_eq!(s.shell.home_page(), target);
        assert!(s.shell.tick(1. / 240.));
        let delta = s.shell.home_page_position() - p;
        assert!(if pause { delta < 0. } else { delta > 0. });
        assert!(!s.shell.tick(1.));
        assert_eq!(s.shell.home_page_position(), target as f32);
    }
}

#[test]
fn android_home_page_swipe_uses_one_owner_reverses_at_edges_and_respects_reduce_motion() {
    if !config::android_test() {
        return;
    }
    let (_display, mut s) = workspace();
    let travel = 2. * f64::from(config::design().input.touchpad.swipe_distance);
    for reduce in [false, true] {
        s.shell.set_reduce_motion(reduce);
        swipe_begin(&mut s, "pad".into(), 3);
        swipe_update(&mut s, "pad", -3. * travel, 0., 10);
        assert_eq!(s.shell.home_page_position(), 1.);
        swipe_update(&mut s, "pad", travel * 0.25, -2. * travel, 30);
        assert_eq!(s.shell.home_page_position(), 0.75);
        assert!(!s.shell.launcher_open);
        swipe_end(&mut s, "pad", false, 31);
        assert_eq!(s.shell.home_page(), 0);
        if reduce {
            assert_eq!(s.shell.home_page_position(), 0.);
        }
        assert!(!s.shell.tick(1.));
        swipe_begin(&mut s, "pad".into(), 3);
        swipe_update(&mut s, "pad", -0.6 * travel, 0., 40);
        let p = s.shell.home_page_position();
        assert!((p - 0.6).abs() < 1e-5);
        swipe_end(&mut s, "pad", true, 42);
        assert_eq!(s.shell.home_page(), 0);
        s.shell.tick(1.);
    }
    s.shell.set_reduce_motion(false);
    swipe_begin(&mut s, "pad".into(), 3);
    swipe_update(&mut s, "pad", -0.85 * travel, 0., 50);
    s.display.size = (1366, 768).into();
    swipe_end(&mut s, "pad", false, 51);
    assert!(!s.shell.tick(1.));
    assert_eq!(s.shell.home_page_position(), 0.);
}

#[test]
fn android_home_page_fast_fling_near_the_target_limits_overshoot_and_accepts_regrab() {
    if !config::android_test() {
        return;
    }
    let (_display, mut s) = workspace();
    let travel = 2. * f64::from(config::design().input.touchpad.swipe_distance);
    for hz in [60., 144., 240.] {
        s.shell.set_reduce_motion(true);
        s.shell.turn_home_page(1920., 1080., i32::MIN);
        s.shell.set_reduce_motion(false);
        swipe_begin(&mut s, "pad".into(), 3);
        swipe_update(&mut s, "pad", -0.15 * travel, 0., 10);
        swipe_update(&mut s, "pad", -0.84 * travel, 0., 40);
        swipe_end(&mut s, "pad", false, 41);
        assert_eq!(s.shell.home_page(), 1);
        for _ in 0..hz as u32 {
            s.shell.tick(1. / hz);
            assert!(
                s.shell.home_page_position() <= 1.004,
                "{} at {hz}Hz",
                s.shell.home_page_position()
            );
        }
        assert_eq!(s.shell.home_page_position(), 1.);
        s.shell.turn_home_page(1920., 1080., 1);
        s.shell.tick(0.06);
        let p = s.shell.home_page_position();
        swipe_begin(&mut s, "pad".into(), 3);
        swipe_update(&mut s, "pad", 0.1 * travel, 0., 90);
        assert!((s.shell.home_page_position() - p + 0.1).abs() < 1e-5);
        swipe_end(&mut s, "pad", true, 100);
        assert_eq!(s.shell.home_page(), 2);
    }
}

#[test]
fn android_home_page_nested_pixel_scroll_waits_for_both_axes_to_stop() {
    if !config::android_test() {
        return;
    }
    let (_display, mut s) = workspace();
    let travel = 2. * f64::from(config::design().input.touchpad.swipe_distance);
    assert!(!nested_home(&mut s, "window".into(), 0., 20., 10));
    assert!(nested_home(&mut s, "window".into(), travel * 0.6, 0., 20));
    let p = s.shell.home_page_position();
    assert!(nested_home(&mut s, "window".into(), 0., 20., 30));
    assert!(!s.shell.tick(1.));
    assert_eq!(s.shell.home_page_position(), p);
    assert!(nested_home(&mut s, "window".into(), 0., 0., 600));
    assert!(!s.shell.tick(1.));
    assert_eq!(s.shell.home_page_position(), 1.);
    assert!(s.touchpad_scroll.owner.is_none());
    s.shell.launcher_open = true;
    s.shell.set_launcher_open(true);
    assert!(!nested_home(&mut s, "window".into(), 30., 0., 700));
    assert!(s.touchpad_scroll.owner.is_none());
}

#[test]
fn android_home_page_widget_editor_keeps_an_empty_destination_until_cancel() {
    if !config::android_test() {
        return;
    }
    let (_display, mut s) = workspace();
    s.shell.set_reduce_motion(true);
    s.shell.turn_home_page(1920., 1080., 2);
    s.shell.open_widget_editor(1920., 1080.);
    s.shell.widget_key(Keysym::Escape, false);
    s.shell.widget_key(Keysym::Page_Down, false);
    assert_eq!(s.shell.home_page(), 3);
    s.shell.clamp_home_page(1920., 1080.);
    assert_eq!(s.shell.home_page_position(), 3.);
    swipe_begin(&mut s, "pad".into(), 3);
    swipe_update(&mut s, "pad", 90., 0., 100);
    swipe_end(&mut s, "pad", false, 101);
    assert!(!nested_home(&mut s, "window".into(), 30., 0., 110));
    assert_eq!(s.shell.home_page_position(), 3.);
    s.shell.close_widget_editor(false);
    assert_eq!(s.shell.home_page_position(), 2.);
}
