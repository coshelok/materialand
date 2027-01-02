//! Exercise the real key filter and matching button ownership on the new shell.
use super::*;

fn tap(state: &mut State, x: f64, y: f64) {
    on_pointer_motion(state, (x, y).into(), 100);
    pointer_button(state, BTN_LEFT, true, 101);
    pointer_button(state, BTN_LEFT, false, 102);
    assert!(state.swallowed_buttons.is_empty());
    assert!(state.forwarded_buttons.is_empty());
}

fn drag(state: &mut State, from: (f64, f64), to: (f64, f64)) {
    on_pointer_motion(state, from.into(), 100);
    pointer_button(state, BTN_LEFT, true, 101);
    on_pointer_motion(state, to.into(), 120);
    pointer_button(state, BTN_LEFT, false, 135);
    assert!(state.swallowed_buttons.is_empty());
    assert!(state.forwarded_buttons.is_empty());
}

#[test]
fn android_buttons_back_stack_typing_and_quiet_pointer_gestures() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    state.display.size = (1920, 1080).into();
    state.shell.set_reduce_motion(true);
    let bar = state.shell.navigation_area(1920., 1080.);
    let y = (bar.y + bar.h / 2.) as f64;
    let (back, home, recent) = (840., 960., 1080.);
    test_key(&mut state, 38, true);
    assert!(state.shell.launcher_open);
    assert_eq!(state.shell.launcher_query, "a");
    test_key(&mut state, 38, false);
    assert!(state.swallowed_keys.is_empty());
    tap(&mut state, back, y);
    assert!(state.shell.launcher_open && state.shell.launcher_query.is_empty());
    drag(&mut state, (back, y), (home, y));
    assert!(
        state.shell.launcher_open,
        "sliding across buttons must not activate either"
    );
    tap(&mut state, back, y);
    assert!(!state.shell.launcher_open);
    tap(&mut state, recent, y);
    assert!(state.overview.open);
    tap(&mut state, home, y);
    assert!(!state.overview.open);
    drag(&mut state, (730., 402.), (732., 228.));
    assert_eq!(state.shell.launcher_progress(), 1.);
    drag(&mut state, (3., 406.), (130., 404.));
    assert_eq!(state.shell.launcher_progress(), 0.);
    drag(&mut state, (600., 14.), (610., 206.));
    assert!(state.shell.quick_settings_open);
    assert_eq!(state.shell.quick_settings_progress(), 1.);
    state.shell.connection_page = Some(QuickAction::Wifi);
    tap(&mut state, back, y);
    assert!(state.shell.connection_page.is_none() && state.shell.quick_settings_open);
    tap(&mut state, back, y);
    assert!(!state.shell.quick_settings_open);
    tap(&mut state, 56., 15.);
    assert!(state.shell.calendar.open);
    tap(&mut state, back, y);
    assert!(!state.shell.calendar.open);
    drag(&mut state, (home, y), (home, y - 202.));
    assert!(state.overview.open);
    tap(&mut state, home, y);
    assert!(!state.overview.open);

    let design = config::Design::android_fixture("gestures");
    config::install_design(design);
    drag(&mut state, (960., 1075.), (960., 902.));
    assert!(state.overview.open);
    tap(&mut state, 960., 1074.);
    assert!(!state.overview.open);
}

#[test]
fn android_held_panel_follows_pointer_and_cancels_without_fallthrough() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    state.display.size = (1920, 1080).into();
    let start = (960., 18.);
    on_pointer_motion(&mut state, start.into(), 1);
    pointer_button(&mut state, BTN_LEFT, true, 2);
    on_pointer_motion(&mut state, (960., 80.).into(), 10);
    let p = state.shell.quick_settings_progress();
    assert!(p > 0. && p < 1., "held {p}");
    let panel = shell::quick_settings_rect(1920., 1080.);
    assert!((panel.h * p - 62.).abs() < 0.1);
    on_pointer_motion(&mut state, (960., 40.).into(), 14);
    assert!(state.shell.quick_settings_progress() < p);
    test_key(&mut state, 9, true);
    test_key(&mut state, 9, false);
    pointer_button(&mut state, BTN_LEFT, false, 21);
    assert!(!state.shell.quick_settings_open);
    assert!(state.swallowed_keys.is_empty());
    assert!(state.swallowed_buttons.is_empty());
    assert!(!state.shell.consume_menu_release);
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(false);
    state.shell.set_reduce_motion(false);
    on_pointer_motion(&mut state, (780., 505.).into(), 100);
    pointer_button(&mut state, BTN_LEFT, true, 101);
    on_pointer_motion(&mut state, (780., 445.).into(), 110);
    assert!(state.shell.launcher_open);
    let edge_y = |s: &State| {
        s.shell
            .launcher_placement(1920., 1080., s.shell.launcher_progress())
            .target
            .y
    };
    assert!((edge_y(&state) - 1020.).abs() < 0.1);
    state.shell.tick(0.5);
    assert!((edge_y(&state) - 1020.).abs() < 0.1);
    on_pointer_motion(&mut state, (780., 488.).into(), 640);
    assert!((edge_y(&state) - 1063.).abs() < 0.1);
    cancel(&mut state);
    assert!(!state.shell.launcher_open);
    assert!(state.swallowed_buttons.is_empty());
    pointer_button(&mut state, BTN_LEFT, false, 115);
    assert!(!gestures::direct::active(&state));
}

#[test]
fn android_panel_release_distinguishes_a_flick_from_a_held_pull() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    state.display.size = (1920, 1080).into();
    for (time, open) in [(300, false), (66, true)] {
        on_pointer_motion(&mut state, (960., 14.).into(), 1);
        pointer_button(&mut state, BTN_LEFT, true, 2);
        on_pointer_motion(&mut state, (960., 121.).into(), 60);
        let progress = state.shell.quick_settings_progress();
        assert!(progress > 0. && progress < 0.25);
        on_pointer_motion(&mut state, (960., 121.).into(), time);
        pointer_button(&mut state, BTN_LEFT, false, time);
        assert_eq!(state.shell.quick_settings_open, open);
        assert_eq!(state.shell.quick_settings_progress(), progress);
        for _ in 0..120 {
            state.shell.tick(1. / 90.);
        }
        assert_eq!(
            state.shell.quick_settings_progress(),
            if open { 1. } else { 0. }
        );
    }
}

#[test]
fn android_compact_system_bar_leaves_room_for_real_controls_at_each_width() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    let items = vec![DockItem::Launcher];
    for w in [360., 640., 800., 959., 960., 1024., 1366., 1920., 3440.] {
        let h = 720.;
        state.display.size = (w as i32, h as i32).into();
        for home in [true, false] {
            state.shell.reflow_dock(w, h, home, false, &items);
            let area = state.shell.navigation_area(w, h);
            let dock = state.shell.dock_rect(w, h, 1);
            assert!(dock.right() <= area.x || dock.bottom() <= area.y);
            assert!(area.right() <= w && area.bottom() <= h);
            for (i, key) in [
                shell::SystemKey::Back,
                shell::SystemKey::Home,
                shell::SystemKey::Recents,
            ]
            .into_iter()
            .enumerate()
            {
                let p = (
                    (area.x + (i as f32 + 0.5) * area.w / 3.) as f64,
                    (area.y + area.h / 2.) as f64,
                )
                    .into();
                assert_eq!(state.shell.system_key(w, h, p), Some(key));
                assert!(
                    matches!(target::target(&state,p),target::Target::Shell(target::Control::System(action)) if action==key)
                );
            }
            if !home {
                let safe = state.available_area();
                assert!(safe.loc.y + safe.size.h <= dock.y as i32);
            }
        }
    }
}

#[test]
fn android_drawer_drag_survives_home_transition_and_pins_without_launch() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    let (w, h) = (1920., 1080.);
    state.display.size = (1920, 1080).into();
    state.shell.set_reduce_motion(true);
    let app = config::AppEntry {
        name: "Drafts".into(),
        exec: "/invalid/test-app".into(),
        icon: "description".into(),
        terminal: false,
        actions: Default::default(),
        search_terms: Default::default(),
        desktop_id: Some("drafts.desktop".into()),
        desktop_file: None,
    };
    state
        .shell
        .replace_apps(vec![app.clone()], state.shell.terminal_app.clone());
    if state.shell.is_pinned(&app) {
        state.shell.toggle_pin(app.clone()).unwrap();
    }
    let center = |r: shell::RectF| ((r.x + r.w / 2.) as f64, (r.y + r.h / 2.) as f64);
    navigation::perform(&mut state, shell::NavAction::Launcher);
    let start = center(state.shell.result_layout(w, h).rect(0, 0.));
    let end = center(shell::home_layout(w, h).grid);
    drag(&mut state, start, end);
    assert!(state.shell.is_on_home(&app));
    assert!(!state.shell.launcher_open);
    assert!(!state.shell.consume_menu_release && state.shortcut_drag.is_none());
    let icon = center(state.shell.home_tile_rect(w, h, 0));
    let dock = center(state.shell.dock_rect(w, h, dock_item_count(&state)));
    drag(&mut state, icon, dock);
    assert!(state.shell.is_pinned(&app));
    assert!(state.shell.is_on_home(&app));
    let item = center(state.shell.dock_item_rect(w, h, dock_item_count(&state), 1));
    on_pointer_motion(&mut state, item.into(), 120);
    pointer_button(&mut state, BTN_LEFT, true, 121);
    on_pointer_motion(&mut state, (320., 360.).into(), 122);
    assert!(state.shell.dragged_identity.is_some());
    test_key(&mut state, 9, true);
    test_key(&mut state, 9, false);
    pointer_button(&mut state, BTN_LEFT, false, 145);
    assert!(state.shell.dragged_identity.is_none());
    assert_eq!(center(state.shell.home_tile_rect(w, h, 0)), icon);
}

#[test]
fn android_hold_opens_a_menu_or_continues_into_remove_without_unpinning() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    state.display.size = (1920, 1080).into();
    state.shell.set_reduce_motion(true);
    let app = state.shell.terminal_app.clone();
    state.shell.toggle_pin(app.clone()).unwrap();
    state.shell.toggle_home_app(app.clone()).unwrap();
    let center = |r: shell::RectF| ((r.x + r.w / 2.) as f64, (r.y + r.h / 2.) as f64).into();
    let icon = center(state.shell.home_tile_rect(1920., 1080., 0));
    let hold = |state: &mut State| {
        on_pointer_motion(state, icon, 100);
        pointer_button(state, BTN_LEFT, true, 101);
        assert!(tick_shortcut_drag(state, 0.2));
        assert!(state.shell.app_menu.is_none());
        assert!(tick_shortcut_drag(state, 0.3));
        assert!(state.shell.app_menu.is_some());
        assert!(!tick_shortcut_drag(state, 0.1));
    };
    hold(&mut state);
    pointer_button(&mut state, BTN_LEFT, false, 700);
    assert!(state.shell.app_menu.is_some());
    assert!(state.shortcut_drag.is_none());
    test_key(&mut state, 9, true);
    test_key(&mut state, 9, false);
    assert!(state.shell.app_menu.is_none());
    hold(&mut state);
    let remove = center(shell::home_layout(1920., 1080.).remove_button().unwrap());
    on_pointer_motion(&mut state, remove, 701);
    assert!(state.shell.app_menu.is_none());
    assert!(state.shell.home.remove_target);
    pointer_button(&mut state, BTN_LEFT, false, 710);
    assert!(!state.shell.home.remove_target);
    assert!(!state.shell.is_on_home(&app));
    assert!(state.shell.is_pinned(&app));
    assert!(state.swallowed_buttons.is_empty());
}

#[test]
fn android_home_hold_keeps_drags_and_menu_releases_distinct() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    state.display.size = (1920, 1080).into();
    state.shell.set_reduce_motion(true);
    let p = (1440., 604.).into();
    let down = |s: &mut State| {
        on_pointer_motion(s, p, 100);
        pointer_button(s, BTN_LEFT, true, 110);
        assert!(tick_shortcut_drag(s, 0.21));
        assert!(!s.shell.home_menu_open());
    };
    down(&mut state);
    on_pointer_motion(&mut state, (1320., 605.).into(), 330);
    assert!(!tick_shortcut_drag(&mut state, 0.3));
    pointer_button(&mut state, BTN_LEFT, false, 690);
    assert!(!state.shell.home_menu_open());

    down(&mut state);
    assert!(tick_shortcut_drag(&mut state, 0.31));
    assert!(state.shell.home_menu_open());
    let layout = state.shell.app_menu.as_ref().unwrap().layout(1920., 1080.);
    let button = layout.button(1);
    let (x, y) = (
        f64::from(button.x + button.w * 0.5),
        f64::from(button.y + button.h * 0.5),
    );
    on_pointer_motion(&mut state, (x, y).into(), 700);
    pointer_button(&mut state, BTN_LEFT, false, 701);
    assert!(state.shell.home_menu_open());
    assert!(!state.shell.editing_widgets());
    assert!(!state.shell.consume_menu_release);
    assert!(state.swallowed_buttons.is_empty());
    let key = |s: &mut State, k| {
        test_key(s, k, true);
        test_key(s, k, false);
    };
    key(&mut state, 114); // Right
    key(&mut state, 36); // Enter
    assert_eq!(config::design().android.wallpaper, "horizon");
    assert!(state.shell.home_menu_open());
    tap(&mut state, x, y);
    assert!(state.shell.editing_widgets());
    assert!(state.shell.app_menu.is_none());
    key(&mut state, 9); // Close the picker first, then its placement page.
    assert!(state.shell.placing_widgets());
    key(&mut state, 9);
    assert!(!state.shell.editing_widgets());
    test_key(&mut state, 50, true);
    key(&mut state, 76); // Shift+F10
    test_key(&mut state, 50, false);
    assert!(state.shell.home_menu_open());
    key(&mut state, 36);
    assert!(state.shell.appearance_page && state.shell.quick_settings_open);
    assert!(state.swallowed_keys.is_empty());
}

#[test]
fn android_shade_defers_volume_and_cancels_without_touching_a_device() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    let (w, h) = (1920., 1080.);
    state.display.size = (w as i32, h as i32).into();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    let r = shell::android_shade::shade_brightness_rect(w, h);
    let y = f64::from(r.bottom() + 14. + r.h / 2.);
    let x = f64::from(r.x + r.w / 2.);
    let end = f64::from(r.right() - 8.);
    let volume = crate::system::audio::Volume {
        percent: 31,
        muted: false,
    };
    state.shell.sound.current = "test-only".into();
    on_pointer_motion(&mut state, (x, y).into(), 100);
    pointer_button(&mut state, BTN_LEFT, true, 101);
    assert!(matches!(state.interaction, Interaction::None));
    pointer_button(&mut state, BTN_LEFT, false, 102);
    state.shell.sound.volume = Some(volume);
    for pass in 0..2 {
        on_pointer_motion(&mut state, (x, y).into(), 110);
        pointer_button(&mut state, BTN_LEFT, true, 111);
        assert!(matches!(
            state.interaction,
            Interaction::ShadeVolume { mute: None, .. }
        ));
        on_pointer_motion(&mut state, (end, y).into(), 112);
        assert_eq!(state.shell.volume_preview, Some(100));
        assert!(state.shell.sound.pending.is_none());
        if pass == 0 {
            test_key(&mut state, 9, true);
            test_key(&mut state, 9, false);
            assert!(state.shell.quick_settings_open);
            assert!(state.shell.volume_preview.is_none());
        } else {
            // The server changed its default during a drag.
            state.shell.sound.current = "other-test-device".into();
        }
        pointer_button(&mut state, BTN_LEFT, false, 140);
        assert_eq!(state.shell.sound.volume, Some(volume));
        assert!(state.shell.sound.pending.is_none());
        assert!(state.shell.volume_preview.is_none());
        assert!(state.swallowed_buttons.is_empty());
    }
    let mute = f64::from(r.x + r.h / 2.);
    drag(&mut state, (mute, y), (end, y));
    assert!(state.shell.sound.pending.is_none());
    assert_eq!(state.shell.sound.volume, Some(volume));
}

#[test]
fn android_shade_resizes_and_scrolls_with_matching_targets() {
    if !config::android_test() {
        return;
    }
    use crate::input::target::{target, Control, Target};
    let (_display, mut state) = tablet_state();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    for (width, height) in [
        (320, 640),
        (720, 420),
        (880, 520),
        (1024, 600),
        (1280, 720),
        (1366, 768),
        (1920, 1080),
    ] {
        let (w, h) = (width as f32, height as f32);
        state.display.size = (width, height).into();
        state.shell.reset_shade_scroll();
        let card = shell::quick_settings_rect(w, h);
        let header = shell::controls_header(card, false);
        let max = state.shell.shade_scroll_limit(w, h);
        if w >= 1280. {
            assert!(max < 0.01, "{width}×{height} {max}");
        }
        let mut positions = vec![];
        for action in [
            QuickAction::Wifi,
            QuickAction::Bluetooth,
            QuickAction::Sound,
            QuickAction::NightLight,
            QuickAction::DarkMode,
            QuickAction::Quiet,
            QuickAction::ReduceMotion,
        ] {
            let r = shell::quick_setting_tile_rect(w, h, action).unwrap();
            assert!(r.right() <= card.right() && r.x >= card.x);
            let cy = r.y + r.h / 2.;
            let center = ((cy - card.y) - (card.h + header) / 2.).clamp(0., max);
            state.shell.reset_shade_scroll();
            state.shell.scroll_shade(center, max);
            let p = (f64::from(r.x + r.w / 2.), f64::from(cy - center)).into();
            assert!(
                matches!(target(&state,p),Target::Shell(Control::Quick(a)) if a==action),
                "{action:?} {width}×{height} {p:?}"
            );
            assert!(!positions.contains(&(r.x, r.y)));
            positions.push((r.x, r.y));
        }
        let r = shell::shade_style_button(card);
        state.shell.reset_shade_scroll();
        state.shell.scroll_shade(max, max);
        let p = (f64::from(r.x + r.w / 2.), f64::from(r.y + r.h / 2. - max)).into();
        assert!(
            matches!(target(&state, p), Target::Shell(Control::AppearancePage)),
            "{width}×{height}"
        );
        let power = shell::shade_header_button(card, 0);
        let settings = shell::shade_header_button(card, 1);
        let center =
            |r: shell::RectF| (f64::from(r.x + r.w / 2.), f64::from(r.y + r.h / 2.)).into();
        assert!(matches!(
            target(&state, center(power)),
            Target::Shell(Control::ShadeHeader(TopAction::Power))
        ));
        assert!(matches!(
            target(&state, center(settings)),
            Target::Shell(Control::ShadeSettings)
        ));
        if max > 0. && h <= 480. {
            state.shell.reset_shade_scroll();
            let x = f64::from(card.x + 12.);
            let y = f64::from(card.bottom() - 38.);
            drag(&mut state, (x, y), (x, y - 95.));
            assert_eq!(state.shell.shade_scroll, 95f32.min(max));
            assert!(state.shell.quick_settings_open);
        }
        if !shell::shade_split(w) {
            let bell = shell::shade_header_button(card, 2);
            let (x, y) = (
                f64::from(bell.x + bell.w / 2.),
                f64::from(bell.y + bell.h / 2.),
            );
            tap(&mut state, x, y);
            assert!(state.shell.notifications_open);
            tap(&mut state, x, y);
            assert!(!state.shell.notifications_open && state.shell.quick_settings_open);
        }
    }
}

#[test]
fn android_notice_swipes_are_local_to_the_card_and_generation() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    state.display.size = (1280, 720).into();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    let sample = |n| crate::notifications::Notice {
        app: format!("Demo {n}"),
        summary: format!("Item {n}"),
        ..Default::default()
    };
    state.shell.notifications = state.notifications.poll_with((0..8).map(sample)).unwrap();
    let r = shell::notification_panel(1280., 720.);
    let (x, y) = (
        f64::from(r.x + 160.),
        f64::from(r.y + shell::notification_top(1280.) + 78.),
    );
    let id = state.shell.notifications.items.last().unwrap().id;
    let hit = |s: &State| {
        s.shell
            .notification_hit(1280., 720., (x, y).into())
            .and_then(|hit| hit.card())
    };
    assert_eq!(hit(&state), Some(id));
    drag(&mut state, (x, y), (x + 40., y));
    assert_eq!(hit(&state), Some(id));
    on_pointer_motion(&mut state, (x, y).into(), 200);
    pointer_button(&mut state, BTN_LEFT, true, 201);
    on_pointer_motion(&mut state, (x + 100., y).into(), 202);
    assert_eq!(
        state.shell.notice_drag,
        Some((id, state.shell.notifications.revision, 100.))
    );
    state.shell.notifications = state
        .notifications
        .poll_with(std::iter::once(sample(9)))
        .unwrap();
    pointer_button(&mut state, BTN_LEFT, false, 220);
    assert_eq!(state.shell.notifications.items.len(), 9);
    assert!(state.shell.notice_drag.is_none());
    drag(&mut state, (x, y), (x - 120., y));
    assert_eq!(hit(&state), Some(id));
    assert_eq!(state.shell.notifications.items.len(), 8);
    drag(&mut state, (x, y + 165.), (x, y + 15.));
    assert!(state.shell.quick_settings_open);
    assert_ne!(hit(&state), Some(id));
    assert_eq!(state.shell.notifications.items.len(), 8);
    assert_eq!(state.shell.shade_scroll, 0.);
}

#[test]
fn android_notice_flicks_require_recent_outward_motion_and_keep_the_original_owner() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    let (w, h) = (1920., 1080.);
    state.display.size = (1920, 1080).into();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    state.shell.set_reduce_motion(false);
    let sample = |n| crate::notifications::Notice {
        summary: format!("Item {n}"),
        ..Default::default()
    };
    state.shell.notifications = state.notifications.poll_with((0..3).map(sample)).unwrap();
    let r = shell::notification_panel(w, h);
    let (x, y) = (
        f64::from(r.x + 212.),
        f64::from(r.y + shell::notification_top(w) + 52.),
    );
    let swipe = |s: &mut State, first, last, pause: u32| {
        on_pointer_motion(s, (x, y).into(), 100);
        pointer_button(s, BTN_LEFT, true, 101);
        on_pointer_motion(s, (x + first, y).into(), 104);
        on_pointer_motion(s, (x + last, y).into(), 128);
        pointer_button(s, BTN_LEFT, false, 128 + pause);
        assert!(s.swallowed_buttons.is_empty());
        s.shell.tick(1.);
    };
    swipe(&mut state, 160., 96., 1); // Returning fast despite sufficient distance.
    swipe(&mut state, 15., 60., 120); // Paused beyond the sampling window.
    assert_eq!(state.shell.notifications.items.len(), 3);
    swipe(&mut state, -15., -60., 1);
    assert_eq!(state.shell.notifications.items.len(), 2);

    let held = state.shell.notifications.items.last().unwrap().id;
    on_pointer_motion(&mut state, (x, y).into(), 400);
    pointer_button(&mut state, BTN_LEFT, true, 401);
    on_pointer_motion(&mut state, (x + 128., y).into(), 418);
    for incoming in [4, 5] {
        let next = state
            .notifications
            .poll_with(std::iter::once(sample(incoming)))
            .unwrap();
        state.shell.set_notifications(next);
        assert_eq!(state.shell.notifications.items.last().unwrap().id, held);
        assert_eq!(state.shell.notice_drag.unwrap().2, 128.);
    }
    pointer_button(&mut state, BTN_LEFT, false, 442);
    assert!(state.shell.notice_drag.is_none());
    assert_eq!(state.shell.notifications.items.len(), 3);
    assert!(state.shell.notifications.items.iter().all(|n| n.id != held));
    assert_eq!(
        state.shell.notifications.items.last().unwrap().summary,
        "Item 5"
    );
}

#[test]
fn android_shade_tap_outside_and_short_drag_have_distinct_results() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    state.display.size = (1920, 1080).into();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    drag(&mut state, (485., 880.), (585., 880.));
    assert!(state.shell.quick_settings_open);
    tap(&mut state, 485., 880.);
    assert!(!state.shell.quick_settings_open);
}

#[test]
fn android_shade_user_tiles_share_order_visibility_scroll_and_keyboard() {
    if !config::android_test() {
        return;
    }
    use crate::input::target::{target, Control, Target};
    use QuickAction::*;
    let (_display, mut state) = tablet_state();
    let mut design = (*config::design()).clone();
    design.android.tiles = vec![Sound, Quiet, DarkMode, Wifi, ReduceMotion];
    design.android.compact_tiles = vec![Quiet, DarkMode];
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    let press = |s: &mut State, code| {
        test_key(s, code, true);
        test_key(s, code, false);
        assert!(s.swallowed_keys.is_empty());
    };
    for (width, height, fullscreen, columns) in [
        (1920, 1080, true, 3),
        (1920, 1080, false, 2),
        (720, 480, true, 1),
        (720, 420, true, 1),
        (320, 640, false, 3),
    ] {
        design.shade.fullscreen = fullscreen;
        design.android.tile_columns = columns;
        config::install_design(design.clone());
        state.display.size = (width, height).into();
        let (w, h) = (width as f32, height as f32);
        let card = shell::quick_settings_rect(w, h);
        let slots = |a| shell::quick_setting_tile(card, a).unwrap();
        assert_eq!(shell::shade_split(w), fullscreen && width >= 900);
        assert!(shell::quick_setting_tile(card, Bluetooth).is_none());
        assert!(slots(Quiet).w < slots(Sound).w);
        assert_eq!(slots(Sound).y, card.y + shell::quick_tiles_top());
        state.shell.focus_tile = None;
        state.shell.reset_shade_scroll();
        for action in &design.android.tiles {
            press(&mut state, 23); // Tab
            assert_eq!(
                state.shell.focus_tile,
                Some(shell::ShadeTile::Control(*action))
            );
            let r = slots(*action);
            let p = (
                f64::from(r.x + r.w / 2.),
                f64::from(r.y + r.h / 2. - state.shell.shade_scroll),
            )
                .into();
            assert!(
                matches!(target(&state,p),Target::Shell(Control::Quick(a)) if a==*action),
                "{width}×{height} {action:?} {p:?}"
            );
        }
        // The Style tool is last, after all user-ordered switches.
        press(&mut state, 23);
        assert_eq!(state.shell.focus_tile, Some(shell::ShadeTile::Style));
        press(&mut state, 23);
        assert_eq!(
            state.shell.focus_tile,
            Some(shell::ShadeTile::Control(Sound))
        );
        // At 420 px even the first tile would cross the bottom edge at
        // scroll zero. Restore the sliders as far as the viewport allows.
        let overflow = (slots(Sound).bottom() - card.bottom()).max(0.);
        assert_eq!(overflow > 0., height == 420);
        assert_eq!(state.shell.shade_scroll, overflow);
        assert!(slots(Sound).y - overflow >= card.y + shell::controls_header(card, false));
        press(&mut state, 36); // Enter
        assert_eq!(state.shell.connection_page, Some(Sound));
        press(&mut state, 9); // Escape
        assert_eq!(state.shell.connection_page, None);
        press(&mut state, 115); // End
        assert_eq!(state.shell.focus_tile, Some(shell::ShadeTile::Style));
        press(&mut state, 36);
        assert!(state.shell.appearance_page);
        press(&mut state, 9);
        assert!(!state.shell.appearance_page);
        assert!(state.shell.quick_settings_open);
    }
}

#[test]
fn android_tile_editor_commits_only_on_done_and_keeps_navigation_available() {
    if !config::android_test() {
        return;
    }
    use QuickAction::*;
    let (_display, mut state) = tablet_state();
    state.display.size = (1920, 1080).into();
    state.shell.set_reduce_motion(true);
    state.shell.set_quick_settings_open(true);
    let original = config::design();
    let key = |s: &mut State, k| {
        test_key(s, k, true);
        test_key(s, k, false);
    };
    let panel = shell::quick_settings_rect(1920., 1080.);
    let pencil = shell::edit_tiles_button(panel, true).unwrap();
    let edit = |s: &mut State| {
        tap(
            s,
            f64::from(pencil.x + pencil.w / 2.),
            f64::from(pencil.y + pencil.h / 2.),
        );
        assert!(s.shell.editing_tiles());
    };
    edit(&mut state);
    drag(&mut state, (410., 226.), (741., 380.));
    assert_eq!(config::design().android.tiles, original.android.tiles);
    key(&mut state, 9);
    assert!(!state.shell.editing_tiles() && state.shell.quick_settings_open);
    assert_eq!(config::design().android.tiles, original.android.tiles);
    key(&mut state, 68); // F2
    assert!(state.shell.editing_tiles());
    tap(&mut state, 742., 380.);
    drag(&mut state, (903., 390.), (829., 390.));
    assert_eq!(
        config::design().android.compact_tiles,
        original.android.compact_tiles
    );
    tap(&mut state, 862., 116.);
    assert!(!state.shell.editing_tiles());
    assert!(config::design().android.compact_tiles.contains(&DarkMode));
    edit(&mut state);
    drag(&mut state, (410., 226.), (741., 226.));
    tap(&mut state, 862., 116.);
    assert_eq!(config::design().android.tiles[..2], [Bluetooth, Wifi]);
    edit(&mut state);
    key(&mut state, 23); // Tab
    key(&mut state, 119); // Delete
    let nav = state.shell.navigation_area(1920., 1080.);
    tap(
        &mut state,
        f64::from(nav.x + nav.w / 6.),
        f64::from(nav.y + nav.h / 2.),
    );
    assert!(!state.shell.editing_tiles() && state.shell.quick_settings_open);
    assert_eq!(config::design().android.tiles[0], Bluetooth);
    edit(&mut state);
    key(&mut state, 23);
    key(&mut state, 119);
    test_key(&mut state, 37, true);
    key(&mut state, 36); // Ctrl+Enter
    test_key(&mut state, 37, false);
    assert_eq!(config::design().android.tiles[0], Wifi);
    assert!(!config::design().android.tiles.contains(&Bluetooth));
    edit(&mut state);
    tap(
        &mut state,
        f64::from(nav.x + nav.w / 2.),
        f64::from(nav.y + nav.h / 2.),
    );
    assert!(!state.shell.editing_tiles() && !state.shell.quick_settings_open);
    assert!(state.swallowed_keys.is_empty());
}

#[test]
fn android_widget_editor_owns_pointer_and_key_releases() {
    if !config::android_test() {
        return;
    }
    let (_display, mut state) = tablet_state();
    let press = |s: &mut State, k| {
        test_key(s, k, true);
        test_key(s, k, false);
        assert!(s.swallowed_keys.is_empty());
    };
    state.shell.set_reduce_motion(true);
    state.display.size = (1920, 1080).into();
    press(&mut state, 68); // F2
    assert!(state.shell.editing_widgets());
    tap(&mut state, 690., 422.);
    assert!(state.shell.manual_widgets());
    press(&mut state, 117); // Page Down moves the selection
    assert_eq!(state.shell.home_page(), 1);
    press(&mut state, 9); // Escape cancels the draft
    assert_eq!(state.shell.home_page(), 0);
    assert!(!state.shell.manual_widgets());
    assert!(!state.shell.editing_widgets());
    assert!(!state.shell.launcher_open);
    assert!(!state.shell.quick_settings_open);
    assert!(state.swallowed_buttons.is_empty());
}
