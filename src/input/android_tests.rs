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

    let mut design = config::Design::default();
    design.android.navigation = "gestures".into();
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
    assert!(state.shell.launcher_progress() < 1.);
    cancel(&mut state);
    assert!(!state.shell.launcher_open);
    assert!(state.swallowed_buttons.is_empty());
    pointer_button(&mut state, BTN_LEFT, false, 115);
    assert!(!gestures::direct::active(&state));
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
