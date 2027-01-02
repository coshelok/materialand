use super::*;

fn geom(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Logical> {
    Rectangle::new((x, y).into(), (w, h).into())
}

fn edges(left: bool, right: bool, top: bool, bottom: bool) -> ResizeEdges {
    ResizeEdges {
        left,
        right,
        top,
        bottom,
    }
}

#[test]
fn resize_right_grows_width_keeps_origin() {
    let (g, size) = compute_resize(
        geom(100, 100, 400, 300),
        edges(false, true, false, false),
        50,
        0,
    );
    assert_eq!(size, (450, 300));
    assert_eq!(g.loc, (100, 100).into());
}

#[test]
fn resize_left_keeps_right_edge_fixed() {
    let (g, size) = compute_resize(
        geom(100, 100, 400, 300),
        edges(true, false, false, false),
        50,
        0,
    );
    assert_eq!(size, (350, 300));
    assert_eq!(g.loc.x, 150);
    assert_eq!(g.loc.x + g.size.w, 500, "right edge must not move");
}

#[test]
fn resize_top_keeps_bottom_edge_fixed() {
    let (g, size) = compute_resize(
        geom(100, 100, 400, 300),
        edges(false, false, true, false),
        0,
        30,
    );
    assert_eq!(size, (400, 270));
    assert_eq!(g.loc.y, 130);
    assert_eq!(g.loc.y + g.size.h, 400, "bottom edge must not move");
}

#[test]
fn resize_clamps_to_minimum_size() {
    let (g, size) = compute_resize(
        geom(100, 100, 400, 300),
        edges(true, false, false, false),
        1000,
        0,
    );
    assert_eq!(size.0, 320);
    assert_eq!(
        g.loc.x + g.size.w,
        500,
        "right edge stays fixed when clamped"
    );

    let (_, size) = compute_resize(
        geom(100, 100, 400, 300),
        edges(false, false, false, true),
        0,
        -1000,
    );
    assert_eq!(size.1, 200);
}

#[test]
fn spawn_ignores_empty_command() {
    // No program name: must be a no-op rather than a panic/index error.
    Launches::default().spawn_program(&[], "Unused");
}

#[test]
fn animated_clock_navigation_uses_drawn_geometry_and_matching_release() {
    use crate::{graphics::text::Fonts, theme::ThemeSpec};
    use smithay::reexports::wayland_server::Display;
    let mut display = Display::new().unwrap();
    let mut state = State::new(
        &mut display,
        Fonts::load().unwrap(),
        vec![],
        vec![],
        ThemeSpec::default(),
    );
    state.shell.set_calendar_open(true);
    state.shell.calendar.year = 2026;
    state.shell.calendar.month = 12;
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    let placement = state.shell.calendar_placement(w, h);
    let source = placement.source;
    let calendar = &config::design().calendar;
    let next_x = source.w - calendar.nav_right - calendar.nav_width / 2.0;
    let next_y = calendar.nav_y + calendar.nav_height / 2.0;
    let position = Point::from((
        f64::from(placement.target.x + next_x * placement.target.w / source.w),
        f64::from(placement.target.y + next_y * placement.target.h / source.h),
    ));
    assert!(matches!(
        target::target(&state, position),
        target::Target::Shell(target::Control::Calendar(shell::CalendarAction::Next))
    ));
    target::press(
        &mut state,
        target::Control::Calendar(shell::CalendarAction::Next),
        position,
    );
    actions::finish_compositor_press(&mut state, position);
    assert_eq!(
        (state.shell.calendar.year, state.shell.calendar.month),
        (2027, 1)
    );
    target::press(
        &mut state,
        target::Control::Calendar(shell::CalendarAction::Next),
        position,
    );
    actions::finish_compositor_press(&mut state, (900.0, 650.0).into());
    assert_eq!(
        (state.shell.calendar.year, state.shell.calendar.month),
        (2027, 1)
    );
}

fn tablet_state() -> (smithay::reexports::wayland_server::Display<State>, State) {
    let mut display = smithay::reexports::wayland_server::Display::new().unwrap();
    let state = State::new(
        &mut display,
        crate::graphics::text::Fonts::load().unwrap(),
        vec![],
        vec![],
        crate::theme::ThemeSpec::default(),
    );
    (display, state)
}
#[test]
fn appearance_retry_stays_in_the_fixed_header_and_does_not_reach_tiles() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    state.shell.appearance_error = Some("Config needs repair".into());
    for (w, h) in [(320, 640), (1280, 800)] {
        state.display.size = (w, h).into();
        state.shell.shade_scroll = 200.0;
        for notifications in [false, true] {
            state.shell.notifications_open = notifications;
            let rect = state.shell.appearance_status_rect(
                shell::quick_settings_rect(w as f32, h as f32),
                shell::shade_split(w as f32),
            );
            let position = (
                f64::from(rect.right() - 20.0),
                f64::from(rect.y + rect.h / 2.0),
            )
                .into();
            assert!(matches!(
                target::target(&state, position),
                target::Target::Shell(target::Control::AppearanceRetry)
            ), "retry target at {w}x{h}, notifications={notifications}, rect={rect:?}, open={}, progress={}", state.shell.quick_settings_open, state.shell.quick_settings_progress());
            target::press(&mut state, target::Control::AppearanceRetry, position);
            assert!(state.shell.consume_menu_release);
            actions::finish_compositor_press(&mut state, position);
            assert!(state.shell.quick_settings_open);
            assert!(!state.shell.consume_menu_release);
        }
    }
}

#[test]
fn navigation_actions_and_gestures_select_distinct_layers() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    navigation::perform(&mut state, shell::NavAction::Overview);
    assert!(state.overview.open);
    let swipe = |state: &mut State, fingers, dy| {
        swipe_begin(state, "pad".into(), fingers);
        state.launcher_swipe.update("pad", 0.0, dy);
        swipe_end(state, "pad", false, 100);
    };
    swipe(&mut state, 4, 100.0); // Overview owns the downward dismissal.
    assert!(!state.overview.open && !state.shell.quick_settings_open);
    swipe(&mut state, 4, 100.0);
    assert!(!state.shell.quick_settings_open);
    swipe(&mut state, 3, 100.0);
    assert!(state.shell.quick_settings_open);
    swipe(&mut state, 4, -100.0); // Recents cannot replace the shade.
    assert!(state.shell.quick_settings_open && !state.shell.launcher_open);
    swipe(&mut state, 3, -100.0);
    assert!(!state.overview.open && !state.shell.quick_settings_open);
    swipe(&mut state, 4, -100.0);
    assert!(state.overview.open);
    swipe(&mut state, 3, -100.0);
    assert!(state.overview.open && !state.shell.launcher_open);
    swipe(&mut state, 4, 100.0);
    swipe(&mut state, 3, -100.0);
    assert!(state.shell.launcher_open && !state.overview.open);
    swipe(&mut state, 4, -100.0);
    assert!(state.shell.launcher_open && !state.overview.open);
    swipe(&mut state, 3, 100.0);
    assert!(!state.shell.launcher_open);
}

#[test]
fn swipes_track_hold_reverse_and_cancel_without_switching_panels() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(false);
    swipe_begin(&mut state, "pad".into(), 3);
    swipe_update(&mut state, "pad", 0.0, 35.0, 10);
    assert!(state.shell.quick_settings_open);
    let held = state.shell.quick_settings_progress();
    assert!((held - 0.25).abs() < 0.001);
    state.shell.tick(0.5);
    assert_eq!(
        state.shell.quick_settings_progress(),
        held,
        "holding must not auto-complete"
    );
    swipe_begin(&mut state, "other".into(), 4);
    swipe_update(&mut state, "other", 0.0, -100.0, 20);
    swipe_end(&mut state, "other", false, 22);
    assert_eq!(state.shell.quick_settings_progress(), held);
    swipe_update(&mut state, "pad", 0.0, -28.0, 30);
    assert!(state.shell.quick_settings_progress() < held);
    assert!(!state.shell.launcher_open && !state.overview.open);
    swipe_end(&mut state, "pad", true, 40);
    assert!(!state.shell.quick_settings_open);
    state.shell.tick(1.0);
    assert!(state.shell.quick_settings_progress().abs() < 0.001);

    // A cancelled closing swipe restores the original open state.
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    state.shell.set_reduce_motion(false);
    swipe_begin(&mut state, "pad".into(), 3);
    swipe_update(&mut state, "pad", 0.0, -35.0, 50);
    assert!((state.shell.quick_settings_progress() - 0.75).abs() < 0.001);
    swipe_end(&mut state, "pad", true, 60);
    state.shell.tick(1.0);
    assert!(state.shell.quick_settings_open);
    assert_eq!(state.shell.quick_settings_progress(), 1.0);
}

#[test]
fn swipe_release_uses_recent_velocity_but_a_pause_uses_distance() {
    for pause in [false, true] {
        let (_display, mut state) = tablet_state();
        state.shell.set_reduce_motion(false);
        swipe_begin(&mut state, "pad".into(), 3);
        swipe_update(&mut state, "pad", 0.0, 20.0, 10);
        swipe_update(&mut state, "pad", 0.0, 20.0, 30);
        assert!(state.shell.quick_settings_progress() < 0.5);
        let pose = state.shell.quick_settings_progress();
        swipe_end(&mut state, "pad", false, if pause { 250 } else { 32 });
        assert_eq!(state.shell.quick_settings_open, !pause);
        assert_eq!(
            state.shell.quick_settings_progress(),
            pose,
            "release must not jump"
        );
        state.shell.tick(1.0);
        assert!(
            (state.shell.quick_settings_progress() - if pause { 0.0 } else { 1.0 }).abs() < 0.001
        );
    }
}

#[test]
fn drawer_and_recents_track_and_interruptions_never_leave_half_open_layers() {
    for fingers in [3, 4] {
        let (_display, mut state) = tablet_state();
        state.shell.set_reduce_motion(false);
        swipe_begin(&mut state, "pad".into(), fingers);
        swipe_update(&mut state, "pad", 0.0, -35.0, 10);
        let progress = if fingers == 3 {
            state.shell.launcher_progress()
        } else {
            state.overview.progress()
        };
        assert!((progress - 0.25).abs() < 0.001);
        state.shell.tick(0.5);
        state.overview.tick(0.5);
        assert_eq!(
            if fingers == 3 {
                state.shell.launcher_progress()
            } else {
                state.overview.progress()
            },
            progress
        );
        prepare_shell_overlay(&mut state);
        state.shell.tick(1.0);
        state.overview.tick(1.0);
        assert!(!state.shell.launcher_open && !state.overview.open);
        assert!(state.shell.launcher_progress().abs() < 0.001);
        assert!(state.overview.progress().abs() < 0.001);
        swipe_end(&mut state, "pad", false, 20);
        assert!(!state.shell.launcher_open && !state.overview.open);
    }
}

#[test]
fn swipe_axis_resize_and_reduced_motion_are_respected() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(false);
    swipe_begin(&mut state, "pad".into(), 3);
    swipe_update(&mut state, "pad", 100.0, 20.0, 10);
    swipe_end(&mut state, "pad", false, 20);
    assert!(!state.shell.quick_settings_open);
    swipe_begin(&mut state, "pad".into(), 3);
    swipe_update(&mut state, "pad", 0.0, 35.0, 30);
    state.display.size.w += 100;
    swipe_update(&mut state, "pad", 0.0, 35.0, 40);
    assert!(!state.shell.quick_settings_open);
    state.shell.set_reduce_motion(true);
    swipe_begin(&mut state, "pad".into(), 3);
    swipe_update(&mut state, "pad", 0.0, 100.0, 50);
    assert_eq!(state.shell.quick_settings_progress(), 0.0);
    swipe_end(&mut state, "pad", false, 60);
    assert_eq!(state.shell.quick_settings_progress(), 1.0);
}
#[test]
fn scrolled_shade_hits_exactly_one_offset_and_keeps_header_out_of_tiles() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    state.shell.shade_scroll = 84.0;
    let r = shell::quick_setting_tile_rect(1920.0, 1080.0, QuickAction::ReduceMotion).unwrap();
    let point = (
        f64::from(r.x + r.w / 2.0),
        f64::from(r.y + r.h / 2.0 - state.shell.shade_scroll),
    )
        .into();
    assert!(matches!(
        target::target(&state, point),
        target::Target::Shell(target::Control::Quick(QuickAction::ReduceMotion))
    ));
    let card = shell::quick_settings_rect(1920.0, 1080.0);
    let header = (f64::from(card.x + 40.0), f64::from(card.y + 30.0)).into();
    assert!(!matches!(
        target::target(&state, header),
        target::Target::Shell(target::Control::Quick(_))
    ));
}
#[test]
fn shade_brightness_drag_uses_its_drawn_track_and_stays_out_of_the_tiles() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    state.shell.brightness_available = true;
    let r = shell::android_shade::shade_brightness_rect(1920.0, 1080.0);
    let point = (f64::from(r.x + r.w / 2.0), f64::from(r.y + r.h / 2.0)).into();
    let target::Target::Shell(target::Control::ShadeBrightness(value)) =
        target::target(&state, point)
    else {
        panic!("drawn brightness capsule was not routed to its slider");
    };
    target::press(&mut state, target::Control::ShadeBrightness(value), point);
    assert!(matches!(state.interaction, Interaction::ShadeBrightness));
    on_pointer_motion(
        &mut state,
        (f64::from(r.x - 20.0), f64::from(r.y + r.h / 2.0)).into(),
        1,
    );
    assert_eq!(state.brightness, shell::BRIGHTNESS_MIN);
    on_pointer_motion(
        &mut state,
        (f64::from(r.right() + 20.0), f64::from(r.y + r.h / 2.0)).into(),
        2,
    );
    assert_eq!(state.brightness, shell::BRIGHTNESS_MAX);
    state.finish_interaction(BTN_LEFT);
    assert!(matches!(state.interaction, Interaction::None));
    state.shell.brightness_available = false;
    assert!(matches!(
        target::target(&state, point),
        target::Target::Shell(target::Control::Block)
    ));
}
#[test]
fn home_search_opens_the_app_drawer_from_the_visible_capsule() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    let r = shell::home_layout(1920.0, 1080.0).search;
    let point = (f64::from(r.x + r.w / 2.0), f64::from(r.y + r.h / 2.0)).into();
    assert!(matches!(
        target::target(&state, point),
        target::Target::Shell(target::Control::Home(shell::HomeHit::Search))
    ));
    target::press(
        &mut state,
        target::Control::Home(shell::HomeHit::Search),
        point,
    );
    actions::finish_compositor_press(&mut state, point);
    assert!(state.shell.launcher_open);
    assert!(!state.overview.open && !state.shell.quick_settings_open);
}
#[test]
fn shortcut_drag_moves_icon_without_launching_on_release() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    let app = config::AppEntry {
        name: "Never spawn this test".into(),
        exec: "/does/not/exist".into(),
        icon: "apps".into(),
        terminal: false,
        actions: Default::default(),
        search_terms: Default::default(),
        desktop_id: None,
        desktop_file: None,
    };
    state.shell.toggle_home_app(app.clone()).unwrap();
    state.shell.set_reduce_motion(false);
    let from = state.shell.home_tile_rect(1920.0, 1080.0, 0);
    let start = (f64::from(from.x + 20.0), f64::from(from.y + 30.0)).into();
    target::press(
        &mut state,
        target::Control::Home(shell::HomeHit::App(0)),
        start,
    );
    let moved = (start.x + 60.0, start.y + 20.0).into();
    assert!(super::shortcut_drag::motion(&mut state, moved));
    assert_eq!(
        state.shell.home_offset(),
        0.0,
        "dragging an existing home icon must not restart the whole home entrance"
    );
    assert!(state.shortcut_drag.as_ref().unwrap().active);
    actions::finish_compositor_press(&mut state, moved);
    assert!(state.shortcut_drag.is_none());
    assert!(state.shell.home.pressed.is_none());
    assert!(state.shell.is_on_home(&app));
}

#[test]
fn closing_shade_animation_does_not_become_a_new_launcher_gesture() {
    let (_display, mut state) = tablet_state();
    state.shell.set_quick_settings_open(true);
    state.shell.tick(0.05);
    swipe_begin(&mut state, "pad".into(), 3);
    state.launcher_swipe.update("pad", 0.0, -100.0);
    swipe_end(&mut state, "pad", false, 100);
    assert!(!state.shell.quick_settings_open && state.shell.quick_settings_progress() > 0.001);
    swipe_begin(&mut state, "pad".into(), 3);
    state.launcher_swipe.update("pad", 0.0, -100.0);
    swipe_end(&mut state, "pad", false, 100);
    assert!(!state.overview.open && !state.shell.launcher_open);
}
#[test]
fn status_strip_taps_open_matching_panels_and_clock_can_toggle_closed() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    let tap = |state: &mut State, action| {
        let r = shell::statusbar_button(1920.0, action);
        let point = (f64::from(r.x + r.w / 2.0), f64::from(r.h / 2.0)).into();
        let target::Target::Shell(control) = target::target(state, point) else {
            panic!("status must own the tap");
        };
        assert!(matches!(control, target::Control::Status(hit) if hit == action));
        target::dismiss_outside(state, point);
        target::press(state, control, point);
        actions::finish_compositor_press(state, point);
    };
    tap(&mut state, shell::StatusAction::Clock);
    assert!(state.shell.calendar.open);
    tap(&mut state, shell::StatusAction::Clock);
    assert!(!state.shell.calendar.open);
    tap(&mut state, shell::StatusAction::Wifi);
    assert!(state.shell.quick_settings_open);
    assert_eq!(state.shell.connection_page, Some(QuickAction::Wifi));
    tap(&mut state, shell::StatusAction::Bluetooth);
    assert_eq!(state.shell.connection_page, Some(QuickAction::Bluetooth));
    tap(&mut state, shell::StatusAction::Notifications);
    assert!(state.shell.notifications_open && state.shell.connection_page.is_none());
    tap(&mut state, shell::StatusAction::Shade);
    assert!(state.shell.quick_settings_open && !state.shell.notifications_open);
    assert!(shell::quick_settings_rect(1920.0, 1080.0).y >= shell::top_inset());
}

#[test]
fn compact_connection_page_routes_rows_above_the_main_shade_grid() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    state.shell.connection_page = Some(QuickAction::Wifi);
    state.shell.set_quick_settings_open(true);
    state.services.status.networks = (0..24)
        .map(|i| crate::system::WifiNetwork {
            ssid: format!("Network {i}"),
            signal: 80,
            secure: true,
            active: false,
        })
        .collect();
    state.shell.set_system_status(state.services.status.clone());
    let rect = shell::quick_settings_rect(1920.0, 1080.0);
    let y = rect.y + shell::connection_content_top() + 48.0 + 28.0;
    assert!(y < rect.y + shell::quick_tiles_top());
    let point = (f64::from(rect.x + 100.0), f64::from(y)).into();
    assert!(matches!(
        target::target(&state, point),
        target::Target::Shell(target::Control::Connection(0))
    ));
    state.shell.shade_scroll = config::design().power.row_height * 2.0;
    assert!(matches!(
        target::target(&state, point),
        target::Target::Shell(target::Control::Connection(2))
    ));
}

#[test]
fn tablet_shade_routes_both_columns_without_dismissing_or_switching_pages() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    state.shell.notifications_open = true;
    state.shell.set_quick_settings_open(true);
    let (w, h) = (1920.0, 1080.0);
    let tile = shell::quick_setting_tile_rect(w, h, shell::QuickAction::Settings).unwrap();
    let pos = (
        f64::from(tile.x + tile.w / 2.0),
        f64::from(tile.y + tile.h / 2.0),
    )
        .into();
    assert!(matches!(
        target::target(&state, pos),
        target::Target::Shell(target::Control::Quick(shell::QuickAction::Settings))
    ));
    let notices = shell::notification_panel(w, h);
    let pos = (f64::from(notices.x + 20.0), f64::from(notices.y + 120.0)).into();
    assert!(shell::shade_contains(w, h, pos));
    assert!(matches!(
        target::target(&state, pos),
        target::Target::Shell(target::Control::Block)
    ));
    test_key(&mut state, 9, true);
    test_key(&mut state, 9, false);
    assert!(state.shell.quick_settings_open && !state.shell.notifications_open);
    test_key(&mut state, 9, true);
    test_key(&mut state, 9, false);
    assert!(!state.shell.quick_settings_open && !state.overview.open);
}

// XKB keycodes (evdev + 8), exercising the real modifier/filter path.
fn test_key(state: &mut State, key: u32, pressed: bool) {
    keyboard_event(
        state,
        key.into(),
        if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        },
        10,
    );
}

#[test]
fn switcher_preserves_plain_tab_and_consumes_only_its_own_chord() {
    let (_display, mut state) = tablet_state();
    for (key, down) in [
        (23, true),
        (23, false),
        (37, true),
        (64, true),
        (23, true),
        (23, false),
        (37, false),
    ] {
        test_key(&mut state, key, down);
        assert!(state.swallowed_keys.is_empty());
    }
    test_key(&mut state, 23, true);
    assert!(state.swallowed_keys.contains(&23u32.into()));
    assert!(state.switcher.is_none(), "no empty picker");
    test_key(&mut state, 64, false);
    test_key(&mut state, 23, false);
    assert!(state.swallowed_keys.is_empty());
    assert!(state.keyboard.pressed_keys().is_empty());
}
#[test]
fn bare_super_returns_home_on_release_but_chords_do_not() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    for key in [133, 134] {
        state.shell.set_quick_settings_open(true);
        test_key(&mut state, key, true);
        assert!(
            state.shell.quick_settings_open,
            "press must wait for a possible chord"
        );
        test_key(&mut state, key, false);
        assert!(!state.shell.quick_settings_open);
    }
    test_key(&mut state, 133, true);
    test_key(&mut state, 33, true); // Super+P.
    test_key(&mut state, 33, false);
    test_key(&mut state, 133, false);
    assert!(
        state.shell.launcher_open,
        "releasing a shortcut must not trigger Home"
    );
    close_launcher(&mut state);
    test_key(&mut state, 133, true);
    test_key(&mut state, 23, true); // Super+Tab.
    test_key(&mut state, 133, false); // Reverse release order also cancels the tap.
    test_key(&mut state, 23, false);
    assert!(state.overview.open);
    assert!(state.swallowed_keys.is_empty());
    test_key(&mut state, 133, true);
    test_key(&mut state, 133, false);
    assert!(!state.overview.open);
}
#[test]
fn modified_super_and_seat_pause_cannot_trigger_home() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    test_key(&mut state, 50, true); // Shift held before Super.
    test_key(&mut state, 133, true);
    test_key(&mut state, 133, false);
    test_key(&mut state, 50, false);
    assert!(state.shell.quick_settings_open);
    test_key(&mut state, 133, true);
    cancel(&mut state);
    test_key(&mut state, 133, false);
    assert!(state.shell.quick_settings_open);
}
#[test]
fn tablet_taskbar_reserves_workspace_but_drawer_can_cover_it() {
    let (_display, state) = tablet_state();
    assert_eq!(
        shell::bottom_inset(),
        config::design().dock.height + config::design().dock.margin
    );
    assert_eq!(
        shell::launcher_card(1920.0, 1080.0).bottom(),
        1080.0 - shell::sheet_inset(1920.0)
    );
    for x in [560.0, 640.0, 720.0] {
        assert!(matches!(
            target::target(&state, (x, 790.0).into()),
            target::Target::Desktop
        ));
    }
}

#[test]
fn style_page_routes_palettes_without_toggling_hidden_quick_controls() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    let center = |r: shell::RectF, scroll: f32| {
        (
            f64::from(r.x + r.w / 2.0),
            f64::from(r.y + r.h / 2.0 - scroll),
        )
            .into()
    };
    for (w, h) in [(320, 640), (640, 480), (1280, 800)] {
        state.display.size = (w, h).into();
        let (w, h) = (w as f32, h as f32);
        navigation::open_shade(&mut state, true);
        let rect = shell::quick_settings_rect(w, h);
        let limit = state.shell.shade_scroll_limit(w, h);
        state.shell.scroll_shade(limit, limit);
        let point = center(shell::shade_style_button(rect), state.shell.shade_scroll);
        assert!(matches!(
            target::target(&state, point),
            target::Target::Shell(target::Control::AppearancePage)
        ));
        target::press(&mut state, target::Control::AppearancePage, point);
        actions::finish_compositor_press(&mut state, point);
        assert!(state.shell.appearance_page && state.shell.quick_settings_open);
        assert_eq!(state.shell.shade_scroll, 0.0);
        for i in 0..VARIANTS.len() {
            let chip = shell::palette_chip_rect_in(rect, i);
            let limit = state.shell.shade_scroll_limit(w, h);
            state.shell.scroll_shade(limit, limit);
            let point = center(chip, state.shell.shade_scroll);
            if point.y >= f64::from(rect.y + shell::quick_tiles_top()) {
                assert!(matches!(target::target(&state, point),
                    target::Target::Shell(target::Control::Chip(index)) if index == i));
            }
        }
        let point = center(shell::shade_page_button(w, h), 0.0);
        assert!(matches!(
            target::target(&state, point),
            target::Target::Shell(target::Control::ShadePage)
        ));
        target::press(&mut state, target::Control::ShadePage, point);
        actions::finish_compositor_press(&mut state, point);
        assert!(!state.shell.appearance_page && !state.shell.notifications_open);
        assert!(state.shell.quick_settings_open);
        assert_eq!(state.shell.shade_scroll, 0.0);
        state.shell.appearance_page = true;
        navigation::status_action(&mut state, shell::StatusAction::Shade);
        assert!(!state.shell.appearance_page && state.shell.quick_settings_open);
    }
}

#[test]
fn rounded_sheet_corners_are_scrim_and_both_columns_remain_interactive() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    for (w, h) in [(320, 640), (1280, 800)] {
        state.display.size = (w, h).into();
        let (w, h) = (w as f32, h as f32);
        for rect in [
            shell::quick_settings_rect(w, h),
            shell::notification_panel(w, h),
        ] {
            let corner = (f64::from(rect.x + 1.0), f64::from(rect.y + 1.0)).into();
            assert!(!shell::shade_contains(w, h, corner));
            assert!(shell::shade_contains(
                w,
                h,
                (
                    f64::from(rect.x + rect.w / 2.0),
                    f64::from(rect.y + rect.h / 2.0)
                )
                    .into()
            ));
            assert!(!matches!(
                target::target(&state, corner),
                target::Target::Shell(target::Control::ShadeHeader(_))
            ));
        }
        let drawer = shell::launcher_card(w, h);
        assert_eq!(
            shell::launcher_hit(
                w,
                h,
                10,
                0.0,
                (f64::from(drawer.x + 1.0), f64::from(drawer.y + 1.0)).into()
            ),
            LauncherHit::Scrim
        );
    }
}

#[test]
fn tablet_taskbar_launches_drawer_and_hidden_controls_cannot_fire() {
    let (_display, mut state) = tablet_state();
    for (w, h) in [(320, 640), (640, 480), (1280, 800), (1920, 1080)] {
        state.display.size = (w, h).into();
        state.shell.set_reduce_motion(true);
        state.shell.launcher_open = false;
        state.shell.set_launcher_open(false);
        state.shell.set_quick_settings_open(false);
        let items = dock_items(&state);
        state.shell.sync_dock(w as f32, &items);
        let rect = state
            .shell
            .dock_item_rect(w as f32, h as f32, items.len(), 0);
        let point = (
            f64::from(rect.x + rect.w / 2.0),
            f64::from(rect.y + rect.h / 2.0),
        )
            .into();
        assert!(matches!(
            target::target(&state, point),
            target::Target::Shell(target::Control::Dock(0))
        ));
        assert!(state.available_area().loc.y + state.available_area().size.h <= rect.y as i32);
        state.shell.press_dock = Some(0);
        finish_compositor_press(&mut state, point);
        assert!(state.shell.launcher_open);
        assert!(state
            .shell
            .dock_hit(w as f32, h as f32, items.len(), point)
            .is_none());
        assert!(!matches!(
            target::target(&state, point),
            target::Target::Shell(target::Control::Dock(_))
        ));
        close_launcher(&mut state);
        state.shell.set_reduce_motion(false);
        state.shell.set_quick_settings_open(true);
        state.shell.drag_shade(0.5);
        let held = state.shell.taskbar_offset();
        assert!(held > 0.0 && held < shell::bottom_inset() + shell::floating_dock_padding());
        state.shell.tick(0.1);
        assert_eq!(held, state.shell.taskbar_offset());
        state.shell.press_dock = Some(0);
        finish_compositor_press(&mut state, point);
        assert!(
            !state.shell.launcher_open,
            "stale taskbar release must not open another layer"
        );
    }
}

#[test]
fn taskbar_works_in_recents_and_pin_menu_has_two_distinct_actions() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    state.open_overview();
    let items = dock_items(&state);
    let r = state.shell.dock_item_rect(1920.0, 1080.0, items.len(), 0);
    let point = (f64::from(r.x + r.w / 2.0), f64::from(r.y + r.h / 2.0)).into();
    assert!(matches!(
        target::target(&state, point),
        target::Target::Shell(target::Control::Dock(0))
    ));
    state.shell.press_dock = Some(0);
    finish_compositor_press(&mut state, point);
    assert!(state.shell.launcher_open && !state.overview.open);
    let app = state.shell.terminal_app.clone();
    let pinned = state.shell.is_pinned(&app);
    state.open_overview();
    state.show_app_menu(app.clone(), point);
    let menu = state
        .shell
        .app_menu
        .as_ref()
        .unwrap()
        .layout(1920.0, 1080.0);
    let pin = menu.button(0);
    let home = menu.button(1);
    assert!(pin.bottom() <= home.y);
    let point = (f64::from(pin.x + 8.0), f64::from(pin.y + 8.0)).into();
    assert!(matches!(
        target::target(&state, point),
        target::Target::Shell(target::Control::AppMenu(0))
    ));
    test_key(&mut state, 116, true); // Down
    test_key(&mut state, 116, false);
    assert_eq!(state.shell.app_menu.as_ref().unwrap().selected, 1);
    test_key(&mut state, 111, true); // Up
    test_key(&mut state, 111, false);
    assert_eq!(state.shell.app_menu.as_ref().unwrap().selected, 0);
    state.shell.app_menu.as_mut().unwrap().pressed = Some(0);
    finish_compositor_press(&mut state, point);
    assert_eq!(state.shell.is_pinned(&app), !pinned);
}

#[test]
fn closing_drawer_and_shade_do_not_click_through_to_the_home_search() {
    let (_display, mut state) = tablet_state();
    let search = shell::home_layout(1920.0, 1080.0).search;
    let point = (f64::from(search.x + 20.0), f64::from(search.y + 20.0)).into();
    for shade in [false, true] {
        state.shell.set_reduce_motion(false);
        if shade {
            state.shell.drag_shade(0.5);
            state.shell.release_shade_drag(false, 0.0);
        } else {
            state.shell.drag_launcher(0.5);
            state.shell.release_launcher_drag(false, 0.0);
        }
        assert!(matches!(
            target::target(&state, point),
            target::Target::Shell(target::Control::Block)
        ));
        state.shell.set_reduce_motion(true);
        assert!(matches!(
            target::target(&state, point),
            target::Target::Shell(target::Control::Home(shell::HomeHit::Search))
        ));
    }
}

#[test]
fn tablet_power_modal_owns_status_home_and_closing_input() {
    let (_display, mut state) = tablet_state();
    state.shell.set_power_open(true);
    for _ in 0..100 {
        state.shell.tick(1.0 / 60.0);
    }
    for point in [(12.0, 12.0), (40.0, 750.0), (1200.0, 400.0)] {
        assert!(matches!(
            target::target(&state, point.into()),
            target::Target::Shell(target::Control::Block)
        ));
    }
    for i in 0..3 {
        let row = shell::power_row_rect(1920.0, 1080.0, i);
        let point = (
            f64::from(row.x + row.w / 2.0),
            f64::from(row.y + row.h / 2.0),
        )
            .into();
        assert!(matches!(target::target(&state, point),
            target::Target::Shell(target::Control::Power(hit)) if hit == i));
    }
    state.shell.set_power_open(false);
    state.shell.tick(0.016);
    assert!(matches!(
        target::target(&state, (12.0, 12.0).into()),
        target::Target::Shell(target::Control::Block)
    ));
    state.shell.set_reduce_motion(true);
    assert_eq!(state.shell.power_progress(), 0.0);
}

#[test]
fn tablet_home_indicator_returns_from_overlays_only_on_matching_release() {
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    let r = shell::navigation_handle_hit(1920.0, 1080.0);
    let point = (f64::from(r.x + r.w / 2.0), f64::from(r.y + r.h / 2.0)).into();
    navigation::perform(&mut state, shell::NavAction::Launcher);
    assert!(matches!(
        target::target(&state, point),
        target::Target::Shell(target::Control::Top(TopAction::Home))
    ));
    target::press(&mut state, target::Control::Top(TopAction::Home), point);
    finish_compositor_press(&mut state, (10.0, 600.0).into());
    assert!(state.shell.launcher_open);
    target::press(&mut state, target::Control::Top(TopAction::Home), point);
    finish_compositor_press(&mut state, point);
    assert!(!state.shell.launcher_open);
    state.open_overview();
    target::press(&mut state, target::Control::Top(TopAction::Home), point);
    finish_compositor_press(&mut state, point);
    assert!(!state.overview.open);
}

#[test]
fn sound_tile_opens_outputs_and_back_unwinds_one_layer_at_a_time() {
    // The global layout is shared with tablet tests. Isolate Smart Dock.
    const FIXTURE: &str = "MATERIALAND_SOUND_TILE_TEST";
    if std::env::var_os(FIXTURE).is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg(std::thread::current().name().unwrap())
            .env(FIXTURE, "1")
            .status()
            .unwrap();
        assert!(result.success());
        return;
    }
    let (_display, mut state) = tablet_state();
    config::install_design(config::Design::smart_dock_fixture());
    state.shell.set_reduce_motion(true);
    for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        state.display.size = (w as i32, h as i32).into();
        let custom = w == 1366.0;
        if custom {
            let mut design = config::Design::smart_dock_fixture();
            design.smart_dock.tiles = vec![QuickAction::Sound, QuickAction::Bluetooth];
            config::install_design(design);
        }
        navigation::open_shade(&mut state, true);
        let center =
            |r: shell::RectF| Point::from((f64::from(r.x + r.w / 2.), f64::from(r.y + r.h / 2.)));
        let sound = shell::quick_setting_tile_rect(w, h, QuickAction::Sound).unwrap();
        if custom {
            assert!(shell::quick_setting_tile_rect(w, h, QuickAction::Wifi).is_none());
            let panel = shell::quick_settings_rect(w, h);
            assert_eq!(sound.y, panel.y + shell::quick_tiles_top());
            assert_eq!(sound.x, panel.x + config::design().quick_settings.padding);
            let arrow = (
                f64::from(sound.right() - 12.),
                f64::from(sound.bottom() - 16.),
            )
                .into();
            assert!(matches!(
                target::target(&state, arrow),
                target::Target::Shell(target::Control::Quick(QuickAction::Sound))
            ));
            let bt = shell::quick_setting_tile_rect(w, h, QuickAction::Bluetooth).unwrap();
            let arrow = (f64::from(bt.right() - 12.), f64::from(bt.bottom() - 16.)).into();
            assert!(matches!(
                target::target(&state, arrow),
                target::Target::Shell(target::Control::ConnectionPage(QuickAction::Bluetooth))
            ));
        }
        let position = center(sound);
        assert!(matches!(
            target::target(&state, position),
            target::Target::Shell(target::Control::Quick(QuickAction::Sound))
        ));
        target::press(
            &mut state,
            target::Control::Quick(QuickAction::Sound),
            position,
        );
        actions::finish_compositor_press(&mut state, position);
        assert_eq!(state.shell.connection_page, Some(QuickAction::Sound));
        state.shell.sound.outputs = vec![crate::system::audio::Output {
            name: "usb".into(),
            description: "Headphones".into(),
        }];
        let rect = shell::quick_settings_rect(w, h);
        let row = |offset: f32| {
            Point::from((
                f64::from(rect.x + 98.),
                f64::from(rect.y + shell::connection_content_top() + offset),
            ))
        };
        assert!(matches!(
            target::target(&state, row(16.)),
            target::Target::Shell(target::Control::ConnectionSettings)
        ));
        assert!(matches!(
            target::target(&state, row(76.)),
            target::Target::Shell(target::Control::Connection(0))
        ));
        assert!(matches!(
            target::target(&state, center(shell::shade_page_button(w, h))),
            target::Target::Shell(target::Control::ShadePage)
        ));
        state.shell.set_power_open(true);
        assert!(navigation::back(&mut state));
        assert_eq!(state.shell.connection_page, Some(QuickAction::Sound));
        assert!(!state.shell.power_open);
        state.shell.shade_scroll = 15.;
        assert!(navigation::back(&mut state));
        assert!(state.shell.connection_page.is_none());
        assert_eq!(state.shell.shade_scroll, 0.);
        assert!(state.shell.quick_settings_open);
        use crate::system::media::{Command, Player};
        state.shell.player = Some(Player {
            enabled: [true; 3],
            ..Default::default()
        });
        let panel = shell::quick_settings_rect(w, h);
        let play = (
            f64::from(panel.right() - config::design().quick_settings.padding - 8. - 1.5 * 48.),
            f64::from(panel.y + shell::quick_tiles_top() + 48.),
        )
            .into();
        assert!(matches!(
            target::target(&state, play),
            target::Target::Shell(target::Control::Media(Command::PlayPause))
        ));
        state.shell.player.as_mut().unwrap().enabled[1] = false;
        assert!(!matches!(
            target::target(&state, play),
            target::Target::Shell(target::Control::Media(_) | target::Control::Quick(_))
        ));
        let shifted = shell::RectF {
            y: sound.y + state.shell.tile_inset(),
            ..sound
        };
        assert!(matches!(
            target::target(&state, center(shifted)),
            target::Target::Shell(target::Control::Quick(QuickAction::Sound))
        ));
        state.shell.player = None;
        assert!(navigation::back(&mut state));
        assert!(!state.shell.quick_settings_open);
        assert!(!navigation::back(&mut state));
    }
}

#[test]
fn app_menu_scroll_and_keyboard_share_bounded_rows_with_pointer_hits() {
    let (_display, mut state) = tablet_state();
    let mut app = state.shell.terminal_app.clone();
    app.actions = (0..20)
        .map(|i| config::DesktopAction {
            name: format!("Open another very long named document {i}"),
            args: vec!["unused".into()],
        })
        .collect();
    state.display.size = (480, 360).into();
    state.show_app_menu(app, (476., 351.).into());
    let layout = state.shell.app_menu.as_ref().unwrap().layout(480., 360.);
    assert!(layout.rect.right() <= 480. && layout.rect.bottom() <= 360.);
    assert!(layout.rows.len() < 22 && layout.rows.start == 0);
    for row in layout.rows.clone() {
        let r = layout.button(row);
        assert!(r.bottom() <= layout.rect.bottom());
        let pt = (f64::from(r.x + 18.), f64::from(r.y + 18.)).into();
        assert!(
            matches!(target::target(&state,pt),target::Target::Shell(target::Control::AppMenu(i)) if i==row)
        );
    }
    let menu = state.shell.app_menu.as_mut().unwrap();
    menu.scroll(84., 480., 360.);
    assert_eq!(menu.layout(480., 360.).rows.start, 1);
    test_key(&mut state, 115, true); // End
    test_key(&mut state, 115, false);
    let menu = state.shell.app_menu.as_ref().unwrap();
    assert_eq!(menu.selected, 21);
    assert_eq!(menu.layout(480., 360.).rows.end, 22);
    assert!(menu.layout(480., 200.).rows.contains(&menu.selected));
    assert!(state
        .shell
        .render_app_menu(&state.theme, &mut state.fonts, 480., 360.)
        .is_some());
    test_key(&mut state, 9, true); // Escape
    test_key(&mut state, 9, false);
    assert!(state.shell.app_menu.is_none());
}

#[test]
fn launch_errors_from_apps_actions_and_terminal_reach_the_private_shade() {
    use std::time::{Duration, Instant};

    let (_display, mut state) = tablet_state();
    let mut app = state.shell.terminal_app.clone();
    app.name = "Maps".into();
    app.exec = "/dev/null/private secret".into();
    app.actions = [config::DesktopAction {
        name: "New map".into(),
        args: vec!["/dev/null/private".into(), "secret".into()],
    }]
    .into();
    state.shell.terminal = vec!["/dev/null/private".into(), "secret".into()];
    state.shell.terminal_app.name = "Terminal".into();
    launch_or_focus(&mut state, &app, None);
    state.show_app_menu(app, (500., 500.).into());
    app_menu::activate(&mut state, 2);
    for (key, pressed) in [(133, true), (36, true), (36, false), (133, false)] {
        test_key(&mut state, key, pressed); // Super+Return
    }

    let until = Instant::now() + Duration::from_secs(5);
    while state.shell.notifications.items.len() < 3 {
        state.poll_notifications();
        assert!(Instant::now() < until, "missing launch failure");
        std::thread::sleep(Duration::from_millis(5));
    }
    let items = &state.shell.notifications.items;
    for label in ["Maps", "Maps · New map", "Terminal"] {
        assert!(items
            .iter()
            .any(|n| n.summary == format!("Could not start {label}")));
    }
    assert!(items
        .iter()
        .all(|n| n.local && n.body == "Invalid program path"));
    assert!(!state.shell.quick_settings_open);
    assert!(state.shell.app_menu.is_none());
    assert!(state.windows.focused.is_none());
}

#[test]
fn launcher_scopes_keyboard_menu_paging_and_back_keep_ownership() {
    let (_display, mut state) = tablet_state();
    let key = |state: &mut State, k| {
        test_key(state, k, true);
        test_key(state, k, false);
    };
    state.shell.apps = vec![state.shell.terminal_app.clone()];
    state.shell.set_reduce_motion(true);
    navigation::perform(&mut state, shell::NavAction::Launcher);
    test_key(&mut state, 50, true);
    key(&mut state, 76); // Shift+F10.
    test_key(&mut state, 50, false);
    assert_eq!(
        state.shell.app_menu.as_ref().unwrap().shortcut(),
        Some(&state.shell.terminal_app)
    );
    key(&mut state, 9); // Escape closes just the context menu.
    assert!(state.shell.app_menu.is_none() && state.shell.launcher_open);
    key(&mut state, 23);
    assert_eq!(state.shell.scope(), shell::Scope::Windows);
    key(&mut state, 23);
    assert_eq!(state.shell.scope(), shell::Scope::Settings);
    key(&mut state, 115); // End
    assert_eq!(
        state.shell.launcher_selection,
        Some(crate::app::settings::TARGETS.len() - 1)
    );
    assert!(state.shell.launcher_scroll() > 0.);
    key(&mut state, 110); // Home
    assert_eq!(state.shell.launcher_scroll(), 0.);
    key(&mut state, 117); // Page down
    assert!(state.shell.launcher_selection.unwrap() > 0);
    key(&mut state, 9);
    assert!(state.shell.launcher_open && state.shell.grid_visible());
    for c in "звук".chars() {
        state.shell.launcher_push(c);
    }
    assert_eq!(state.shell.scope(), shell::Scope::All);
    test_key(&mut state, 50, true);
    key(&mut state, 23);
    test_key(&mut state, 50, false);
    assert_eq!(state.shell.scope(), shell::Scope::Settings);
    assert_eq!(state.shell.launcher_query, "звук");
    test_key(&mut state, 37, true); // Ctrl+U
    key(&mut state, 30);
    test_key(&mut state, 37, false);
    assert!(state.shell.launcher_query.is_empty());
    key(&mut state, 9);
    assert!(!state.shell.launcher_open);
    assert!(state.swallowed_keys.is_empty());
}

#[test]
fn launcher_scope_and_clear_need_matching_releases_even_during_animation() {
    let (_display, mut state) = tablet_state();
    navigation::perform(&mut state, shell::NavAction::Launcher);
    state.shell.launcher_push('s');
    state.shell.drag_launcher(0.85);
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    let placement = state
        .shell
        .launcher_placement(w, h, state.shell.launcher_progress());
    let center = |rect| {
        let r = placement.map_rect(rect);
        (f64::from(r.x + r.w / 2.), f64::from(r.y + r.h / 2.)).into()
    };
    let point = center(
        state
            .shell
            .scope_rects(w, h)
            .find(|(s, _)| *s == shell::Scope::Settings)
            .unwrap()
            .1,
    );
    let clear = center(state.shell.clear_rect(w, h).unwrap());
    let press = |state: &mut State, pos| {
        let target::Target::Shell(control) = target::target(state, pos) else {
            panic!()
        };
        target::press(state, control, pos);
    };
    press(&mut state, point);
    finish_compositor_press(&mut state, clear);
    assert_eq!(state.shell.scope(), shell::Scope::All);
    press(&mut state, point);
    finish_compositor_press(&mut state, point);
    assert_eq!(state.shell.scope(), shell::Scope::Settings);
    assert!(!state.shell.search_results().is_empty());
    press(&mut state, clear);
    finish_compositor_press(&mut state, clear);
    assert!(state.shell.launcher_open && state.shell.grid_visible());
    assert!(state.shell.launcher_query.is_empty());
}

#[path = "android_tests.rs"]
mod android;

#[test]
fn android_power_full_hd() {
    if !config::android_test() {
        return;
    }
    use shell::PowerAction;
    let (_display, mut state) = tablet_state();
    let (w, h) = (1920., 1080.);
    state.display.size = (1920, 1080).into();
    state.shell.set_reduce_motion(true);
    let point = |index| {
        let r = shell::power_row_rect(w, h, index);
        Point::from((f64::from(r.x + r.w / 2.), f64::from(r.y + r.h / 2.)))
    };
    let click = |s: &mut State, index| {
        on_pointer_motion(s, point(index), 110);
        pointer_button(s, BTN_LEFT, true, 111);
        pointer_button(s, BTN_LEFT, false, 112);
        assert!(s.swallowed_buttons.is_empty());
    };
    let key = |s: &mut State, code| {
        test_key(s, code, true);
        test_key(s, code, false);
        assert!(s.swallowed_keys.is_empty());
    };
    // This state never owns a seat. Inspect the direct-session layout without executing a command.
    assert!(!state.session_mode);
    perform_top_action(&mut state, TopAction::Power);
    state.shell.power_direct = true;
    state.shell.set_reduce_motion(false);
    click(&mut state, 1);
    let place = state
        .shell
        .power_placement(w, h, state.shell.power_progress());
    assert!(place.target.w < place.source.w);
    let back = place.map_rect(shell::power_row_rect(w, h, shell::POWER_BACK));
    let p = (
        f64::from(back.x + back.w / 2.),
        f64::from(back.y + back.h / 2.),
    )
        .into();
    assert!(matches!(
        target::target(&state, p),
        target::Target::Shell(target::Control::Power(shell::POWER_BACK))
    ));
    state.shell.set_reduce_motion(true);
    assert_eq!(state.shell.power_placement(w, h, 1.).target, place.source);
    key(&mut state, 9);
    for (index, action) in shell::POWER_ACTIONS.into_iter().enumerate() {
        click(&mut state, index);
        assert_eq!(state.shell.power_confirm, Some(action));
        assert_eq!(state.shell.power_selection, Some(shell::POWER_BACK));
        click(&mut state, index);
        assert_eq!(
            state.shell.power_confirm,
            Some(action),
            "double-click cannot confirm"
        );
        key(&mut state, 9); // Escape returns to the choices.
        assert!(state.shell.power_open && state.shell.power_confirm.is_none());
    }
    key(&mut state, 9);
    assert!(!state.shell.power_open);
    perform_top_action(&mut state, TopAction::Power);
    for index in 0..2 {
        assert_eq!(state.shell.power_hit(w, h, point(index)), None);
        click(&mut state, index);
        assert!(state.shell.power_confirm.is_none());
    }
    key(&mut state, 23); // Tab skips both disabled actions.
    assert_eq!(state.shell.power_selection, Some(2));
    key(&mut state, 36); // Enter
    assert_eq!(state.shell.power_confirm, Some(PowerAction::Logout));
    key(&mut state, 36); // Default is Cancel.
    assert!(state.running && state.shell.power_open && state.shell.power_confirm.is_none());
    click(&mut state, 2);
    on_pointer_motion(&mut state, point(shell::POWER_CONFIRM), 120);
    pointer_button(&mut state, BTN_LEFT, true, 121);
    on_pointer_motion(&mut state, point(shell::POWER_BACK), 122);
    pointer_button(&mut state, BTN_LEFT, false, 123);
    assert!(state.running && state.shell.power_open);
    click(&mut state, shell::POWER_CONFIRM);
    assert!(!state.running && !state.shell.power_open);
}
