use super::*;
use smithay::reexports::wayland_server::Display;

fn fresh() -> (Display<State>, State) {
    let mut display = Display::<State>::new().expect("display");
    let state = State::new(
        &mut display,
        Fonts::load().expect("test system font"),
        vec![],
        vec![],
        ThemeSpec::default(),
    );
    (display, state)
}

#[test]
fn opening_overlay_consumes_old_release_and_seat_reset_clears_the_latch() {
    let (_display, mut state) = fresh();
    // A compositor-owned press is still held when a keyboard shortcut opens
    // the launcher. Its release is neither a launcher click nor a dismissal.
    state.swallowed_buttons.insert(0x110);
    crate::input::prepare_shell_overlay(&mut state);
    state.shell.launcher_open = true;
    state.swallowed_buttons.remove(&0x110);
    crate::input::finish_compositor_press(&mut state, (0.0, 0.0).into());
    assert!(state.shell.launcher_open);
    assert!(!state.shell.consume_menu_release, "consumed exactly once");

    state.swallowed_buttons.insert(0x110);
    crate::input::prepare_shell_overlay(&mut state);
    assert!(state.shell.consume_menu_release);
    crate::input::cancel(&mut state);
    assert!(
        !state.shell.consume_menu_release,
        "VT reset must not swallow the next click"
    );
    assert!(state.swallowed_buttons.is_empty());

    crate::input::prepare_shell_overlay(&mut state);
    assert!(
        !state.shell.consume_menu_release,
        "opening with no held button needs no release"
    );
}

#[test]
fn cascade_stays_within_output() {
    let (_display, mut s) = fresh();
    let (ww, wh) = (
        crate::config::design().window.width as i32,
        crate::config::design().window.height as i32,
    );
    let reserved_bottom = crate::shell::bottom_inset() as i32;
    for _ in 0..30 {
        let p = s.next_location();
        assert!(p.x >= 0 && p.y >= 0);
        assert!(p.x + ww <= s.display.size.w, "window spills right: {p:?}");
        assert!(
            p.y + wh <= s.display.size.h - reserved_bottom,
            "window hits navigation: {p:?}"
        );
    }
}

#[test]
fn dock_item_count_matches_the_built_list() {
    let (_display, s) = fresh();
    assert_eq!(
        crate::input::dock_item_count(&s),
        crate::input::dock_items(&s).len()
    );
}

#[test]
#[ignore = "explicit CPU timing of theme input handling, not a display FPS benchmark"]
fn measure_theme_input_preparation() {
    let (_display, mut state) = fresh();
    state.display.size = (1280, 800).into();
    for shade_open in [false, true] {
        state.shell.set_quick_settings_open(shade_open);
        for sample in 0..3 {
            let start = std::time::Instant::now();
            state.toggle_theme((100.0, 100.0).into());
            println!(
                "theme input: shade={shade_open}, sample={sample}, elapsed={:?}",
                start.elapsed()
            );
        }
    }
}

#[test]
fn theme_toggle_switches_scheme() {
    let (_display, mut s) = fresh();
    let initial = s.theme.is_dark;
    let origin = Point::from((500.0, 16.0));
    s.toggle_theme(origin);
    assert_ne!(s.theme.is_dark, initial);
    s.toggle_theme(origin);
    assert_eq!(s.theme.is_dark, initial);
}

#[test]
fn set_variant_keeps_brightness_and_changes_palette() {
    let (_display, mut s) = fresh();
    let dark = s.theme.is_dark;
    let before = s.theme.primary;
    s.set_variant(ColorVariant::Vibrant);
    assert_eq!(s.theme.is_dark, dark, "brightness must not change");
    assert_eq!(s.theme_spec.variant, ColorVariant::Vibrant);
    assert_ne!(s.theme.primary, before, "palette must change");
}

#[test]
fn appearance_controls_save_in_background_and_restore_before_rendering() {
    let dir = std::env::temp_dir().join(format!(
        "materialand-desktop-appearance-{}",
        std::process::id()
    ));
    let path = dir.join("config.toml");
    let _ = std::fs::remove_dir_all(&dir);
    let (_display, mut state) = fresh();
    state.restore_appearance(config::AppearanceStore::at(Some(path.clone())));
    if !state.theme.is_dark {
        state.toggle_theme((500.0, 16.0).into());
    } else {
        state.toggle_theme((500.0, 16.0).into());
        state.toggle_theme((500.0, 16.0).into());
    }
    state.set_variant(ColorVariant::Vibrant);
    state.appearance_writer.flush();
    let chosen = config::Appearance {
        dark: true,
        variant: ColorVariant::Vibrant,
        reduce_motion: false,
    };
    let defaults = config::Appearance {
        dark: false,
        variant: ColorVariant::Neutral,
        reduce_motion: false,
    };
    assert_eq!(
        config::AppearanceStore::at(Some(path.clone()))
            .load(defaults)
            .unwrap(),
        chosen
    );

    // Read while the first session is still alive: shutdown is not needed to save.
    let (_display, mut restarted) = fresh();
    restarted.restore_appearance(config::AppearanceStore::at(Some(path.clone())));
    assert!(restarted.theme.is_dark);
    assert_eq!(restarted.theme_spec.variant, ColorVariant::Vibrant);
    assert_eq!(restarted.theme, restarted.theme_spec.dark());

    restarted.toggle_theme((500.0, 16.0).into());
    restarted.set_variant(ColorVariant::TonalSpot);
    restarted.appearance_writer.flush();
    let (_display, mut third) = fresh();
    third.restore_appearance(config::AppearanceStore::at(Some(path)));
    assert!(!third.theme.is_dark);
    assert_eq!(third.theme_spec.variant, ColorVariant::TonalSpot);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_appearance_save_preserves_invalid_config_and_retry_clears_error() {
    let dir = std::env::temp_dir().join(format!(
        "materialand-appearance-retry-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    let invalid = "# user edits must survive\n[appearance\n";
    std::fs::write(&path, invalid).unwrap();
    let (_display, mut state) = fresh();
    state.restore_appearance(config::AppearanceStore::at(Some(path.clone())));
    assert_eq!(
        state.shell.appearance_error.as_deref(),
        Some("Config needs repair")
    );
    state.toggle_reduce_motion();
    state.appearance_writer.flush();
    state.poll_appearance();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), invalid);
    assert!(state.shell.appearance_error.is_some());

    std::fs::write(&path, "# repaired by user\n[appearance]\n").unwrap();
    state.save_appearance();
    assert!(
        state.shell.appearance_error.is_some(),
        "a queued retry is not yet a successful save"
    );
    state.appearance_writer.flush();
    assert!(state.poll_appearance());
    assert!(state.shell.appearance_error.is_none());
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("# repaired by user"));
    assert!(saved.contains("reduce_motion = true"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn clicking_the_dock_launcher_keeps_the_launcher_open() {
    let (_display, mut s) = fresh();
    let (w, h) = (s.display.size.w as f32, s.display.size.h as f32);
    let items = crate::input::dock_items(&s);
    let rect = crate::shell::dock_item_rect(w, h, items.len(), 0);
    let pos = Point::from((
        (rect.x + rect.w / 2.0) as f64,
        (rect.y + rect.h / 2.0) as f64,
    ));
    // The press half of the click: the dock button swallows it. The
    // release must open the launcher and leave it open.
    s.shell.press_dock = Some(0);
    crate::input::finish_compositor_press(&mut s, pos);
    assert!(
        s.shell.launcher_open,
        "the launcher must stay open after the click that opened it"
    );
}

#[test]
fn clicking_the_launcher_scrim_dismisses_it() {
    let (_display, mut s) = fresh();
    s.shell.launcher_open = true;
    let (w, h) = (s.display.size.w as f32, s.display.size.h as f32);
    // The bottom now belongs to the full-height drawer; only the area above it is outside.
    let pos = Point::from((12.0, 12.0));
    assert_eq!(
        crate::shell::launcher_hit(w, h, 0, 0.0, pos),
        crate::shell::LauncherHit::Scrim
    );
    crate::input::finish_compositor_press(&mut s, pos);
    assert!(
        !s.shell.launcher_open,
        "a scrim click must dismiss the launcher"
    );
}

#[test]
fn user_button_opens_the_session_menu_without_quitting() {
    let (_display, mut s) = fresh();
    crate::input::perform_top_action(&mut s, crate::shell::TopAction::Power);
    assert!(s.shell.power_open, "the user button opens the session menu");
    assert!(s.running, "opening the menu must not stop the compositor");
    crate::input::perform_top_action(&mut s, crate::shell::TopAction::Power);
    assert!(!s.shell.power_open, "a second press closes the menu");
    assert!(s.running);
}

#[test]
fn session_menu_logout_stops_the_compositor() {
    let (_display, mut s) = fresh();
    s.shell.power_open = true;
    crate::input::perform_power_action(&mut s, crate::shell::PowerAction::Logout);
    assert!(!s.running, "log out must stop the event loop");
    assert!(!s.shell.power_open, "picking an action closes the menu");
}

#[test]
fn serial_advances_monotonically() {
    let (_display, mut s) = fresh();
    let a: u32 = s.next_serial().into();
    let b: u32 = s.next_serial().into();
    assert!(b > a);
}

#[test]
fn output_changes_update_cursor_and_protocol_mode_together() {
    let (_display, mut state) = fresh();
    state.cursor = (1200.0, 700.0).into();
    let mode = Mode {
        size: (640, 480).into(),
        refresh: 59_940,
    };
    state.set_output_mode(mode);
    assert_eq!(state.display.size, (640, 480).into());
    assert_eq!(state.display.handle.current_mode(), Some(mode));
    assert_eq!(state.cursor, (639.0, 479.0).into());
    state.set_output_mode(Mode {
        size: (0, 0).into(),
        refresh: 60_000,
    });
    assert_eq!(state.display.handle.current_mode(), Some(mode));
}

#[test]
fn seat_pause_releases_keys_buttons_and_shell_grabs() {
    let (_display, mut state) = fresh();
    let keyboard = state.keyboard.clone();
    let serial = state.next_serial();
    keyboard.input::<(), _>(
        &mut state,
        38u32.into(),
        smithay::backend::input::KeyState::Pressed,
        serial,
        10,
        |_, _, _| smithay::input::keyboard::FilterResult::Forward,
    );
    state.interaction = Interaction::Brightness;
    state.swallowed_buttons.insert(0x110);
    state.shell.press_top = Some(crate::shell::TopAction::Power);
    crate::input::cancel(&mut state);
    assert!(keyboard.pressed_keys().is_empty());
    assert!(state.swallowed_buttons.is_empty());
    assert!(state.forwarded_buttons.is_empty());
    assert!(matches!(state.interaction, Interaction::None));
    assert!(state.shell.press_top.is_none());
}

#[test]
fn animated_quick_setting_click_follows_the_rendered_tile() {
    let (_display, mut state) = fresh();
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    state.shell.set_quick_settings_open(true);
    let tile = crate::shell::quick_setting_tile_rect(w, h, crate::shell::QuickAction::ReduceMotion)
        .unwrap();
    let point = Point::from((
        f64::from(tile.x + tile.w / 2.0),
        f64::from(tile.y + tile.h / 2.0),
    ));
    let initial = state.shell.reduce_motion;
    state.shell.drag_shade(0.15);
    state.shell.press_tile = Some(crate::shell::QuickAction::ReduceMotion);
    crate::input::finish_compositor_press(&mut state, point);
    assert_eq!(
        state.shell.reduce_motion, initial,
        "unrevealed tiles cannot receive a stale release"
    );
    state.shell.drag_shade(1.0);
    let frame = state.shell.render_quick_settings(
        &state.theme,
        &mut state.fonts,
        w,
        h,
        1.0,
        state.brightness,
        state.theme_spec.variant,
        None,
    );
    assert!(frame.pieces.iter().any(|(layer, alpha)| {
        layer.source.is_some_and(|s| s.h > 1.0)
            && layer
                .rounded
                .is_some_and(|clip| clip.rect.contains_rounded(point, clip.radius))
            && *alpha > 0.1
            && point.y >= layer.loc.y
            && point.y < layer.loc.y + f64::from(layer.size.unwrap().h)
    }));
    state.shell.press_tile = Some(crate::shell::QuickAction::ReduceMotion);
    crate::input::finish_compositor_press(&mut state, point);
    assert_ne!(
        state.shell.reduce_motion, initial,
        "the revealed native-size tile is clickable"
    );
}

#[test]
fn real_output_properties_replace_virtual_size_and_survive_resume() {
    let (_display, mut state) = fresh();
    assert_eq!(
        state.display.handle.physical_properties().size,
        (0, 0).into()
    );
    let virtual_output = state.display.handle.clone();
    let mode = state.display.handle.current_mode();
    let properties = PhysicalProperties {
        size: (344, 194).into(),
        subpixel: Subpixel::HorizontalRgb,
        make: "Unknown".into(),
        model: "eDP-1".into(),
    };
    state.set_output_identity("eDP-1".into(), properties.clone());
    let real_output = state.display.handle.clone();
    assert_ne!(real_output, virtual_output);
    assert_eq!(real_output.physical_properties().size, (344, 194).into());
    assert_eq!(real_output.current_mode(), mode);
    assert_eq!(state.windows.space.outputs().count(), 1);
    assert_eq!(state.windows.space.outputs().next(), Some(&real_output));
    state.set_output_identity("eDP-1".into(), properties);
    assert_eq!(
        state.display.handle, real_output,
        "resuming the same monitor keeps its wl_output"
    );
    assert_eq!(state.retired_output_globals.len(), 1);
    state.set_output_identity(
        "eDP-1".into(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Unknown".into(),
            model: "eDP-1".into(),
        },
    );
    assert_ne!(
        state.display.handle, real_output,
        "changed monitor metadata must not stay stale"
    );
    assert_eq!(
        state.display.handle.physical_properties().size,
        (0, 0).into()
    );
}

#[test]
fn pin_menu_action_toggles_and_dismissal_never_launches_the_underlying_tile() {
    let (_display, mut state) = fresh();
    let app = state.shell.pinned[0].clone();
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    state.shell.launcher_open = true;
    state.show_app_menu(app.clone(), (400.0, 400.0).into());
    let layout = state.shell.app_menu.as_ref().unwrap().layout(w, h);
    let rect = layout.rect;
    // Clicking the menu header must not dismiss the launcher under it.
    crate::input::finish_compositor_press(
        &mut state,
        (f64::from(rect.x + 20.0), f64::from(rect.y + 20.0)).into(),
    );
    assert!(state.shell.app_menu.is_some() && state.shell.launcher_open);
    state.shell.app_menu.as_mut().unwrap().pressed = Some(0);
    let button = layout.button(0);
    crate::input::finish_compositor_press(
        &mut state,
        (f64::from(button.x + 30.0), f64::from(button.y + 24.0)).into(),
    );
    assert!(!state.shell.is_pinned(&app));
    assert!(state.shell.app_menu.is_none() && state.shell.launcher_open);
    state.shell.consume_menu_release = true;
    crate::input::finish_compositor_press(&mut state, (0.0, 0.0).into());
    assert!(
        state.shell.launcher_open,
        "dismissing the context menu only consumes that click"
    );
}

#[test]
fn home_menu_adds_and_removes_a_shortcut_without_touching_the_dock() {
    let (_display, mut state) = fresh();
    let app = state.shell.pinned[0].clone();
    let point = (400.0, 400.0).into();
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    state.show_app_menu(app.clone(), point);
    state.shell.app_menu.as_mut().unwrap().pressed = Some(1);
    let button = state
        .shell
        .app_menu
        .as_ref()
        .unwrap()
        .layout(w, h)
        .button(1);
    crate::input::finish_compositor_press(
        &mut state,
        (f64::from(button.x + 30.0), f64::from(button.y + 24.0)).into(),
    );
    assert!(state.shell.is_on_home(&app) && state.shell.is_pinned(&app));
    assert!(state.shell.app_menu.is_none());
    state.show_app_menu(app.clone(), point);
    state.shell.activate_home_menu();
    assert!(!state.shell.is_on_home(&app) && state.shell.is_pinned(&app));
}

#[test]
fn returning_home_closes_panels_and_ends_compositor_grabs() {
    let (_display, mut state) = fresh();
    state.shell.launcher_open = true;
    state.shell.set_launcher_open(true);
    state.shell.set_brightness_open(true);
    state.shell.set_quick_settings_open(true);
    state.shell.set_calendar_open(true);
    state.shell.set_power_open(true);
    state.shell.home.pressed = Some(crate::shell::HomeHit::Next);
    state.interaction = Interaction::Brightness;
    crate::input::show_home(&mut state);
    assert!(matches!(state.interaction, Interaction::None));
    assert!(!state.shell.launcher_open && !state.shell.calendar.open && !state.shell.power_open);
    assert!(!state.shell.brightness_open && !state.shell.quick_settings_open);
    assert!(state.shell.home.pressed.is_none());
}

#[test]
fn three_finger_swipes_open_and_close_the_launcher_without_stale_toggles() {
    let (_display, mut state) = fresh();
    state.shell.set_reduce_motion(true);
    crate::input::swipe_begin(&mut state, "pad".into(), 3);
    state.launcher_swipe.update("pad", 0.0, -100.0);
    crate::input::swipe_end(&mut state, "pad", false, 100);
    assert!(state.shell.launcher_open);
    crate::input::swipe_begin(&mut state, "pad".into(), 3);
    state.launcher_swipe.update("pad", 0.0, 100.0);
    crate::input::swipe_end(&mut state, "pad", false, 100);
    assert!(!state.shell.launcher_open);
    crate::input::swipe_begin(&mut state, "pad".into(), 3);
    state.launcher_swipe.update("pad", 0.0, -100.0);
    state.shell.launcher_open = true;
    state.shell.set_launcher_open(true);
    crate::input::swipe_end(&mut state, "pad", false, 100);
    assert!(
        state.shell.launcher_open,
        "a concurrent keyboard action is not undone by an old gesture"
    );
}

#[test]
fn android_home_style_full_hd() {
    if !config::android_test() {
        return;
    }
    use crate::input::{on_pointer_motion, pointer_button};
    let dir = std::env::temp_dir().join(format!("materialand-style-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("config.toml");
    std::fs::write(
        &path,
        "[android]\nwallpaper = \"bloom\" # favorite\nlanguage = \"en\"\n",
    )
    .unwrap();
    let (_display, mut state) = fresh();
    state.display.size = (1920, 1080).into();
    state.restore_appearance(config::AppearanceStore::at(Some(path.clone())));
    state.shell.sync_home_context(1920., 1080., true, false);
    state.shell.set_reduce_motion(true);
    let click = |state: &mut State, x, y, button| {
        on_pointer_motion(state, (x, y).into(), 100);
        pointer_button(state, button, true, 101);
        pointer_button(state, button, false, 102);
        assert!(state.swallowed_buttons.is_empty());
    };
    click(&mut state, 970., 440., 0x111);
    assert!(state.shell.quick_settings_open && state.shell.appearance_page);
    on_pointer_motion(&mut state, (588., 252.).into(), 98);
    pointer_button(&mut state, 0x110, true, 99);
    assert!(state.shell.press_style.is_some());
    assert_eq!(config::design().android.wallpaper, "bloom");
    on_pointer_motion(&mut state, (758., 252.).into(), 100);
    pointer_button(&mut state, 0x110, false, 101);
    assert!(state.shell.press_style.is_none());
    assert_eq!(config::design().android.wallpaper, "bloom");
    // Centers of the middle preview and right clock in the Full HD sheet.
    click(&mut state, 588., 252., 0x110);
    click(&mut state, 758., 380., 0x110);
    assert_eq!(config::design().android.wallpaper, "horizon");
    assert_eq!(config::design().android.clock, "analog");
    click(&mut state, 417., 444., 0x110);
    click(&mut state, 758., 444., 0x110);
    assert!(!config::design().android.show_timer);
    assert!(!config::design().android.show_player);
    state.appearance_writer.flush();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(
        saved.contains("wallpaper = \"horizon\" # favorite"),
        "{saved}"
    );
    assert!(saved.contains("clock = \"analog\"") && saved.contains("language = \"en\""));
    assert!(saved.contains("show_timer = false") && saved.contains("show_player = false"));
    assert!(!saved.contains("[appearance]"));
    // An imported scheme can have a different appearance from the local
    // fallback, even when the chosen variant has the same name.
    state.shell.using_system_palette = true;
    let selected = crate::theme::VARIANTS
        .iter()
        .position(|v| *v == state.theme_spec.variant)
        .unwrap();
    let chip = crate::shell::palette_chip_rect_in(
        crate::shell::quick_settings_rect(1920., 1080.),
        selected,
    );
    click(
        &mut state,
        f64::from(chip.x + chip.w / 2.),
        f64::from(chip.y + chip.h / 2.),
        0x110,
    );
    assert!(!state.shell.using_system_palette);
    assert_eq!(config::design().appearance.palette_source, "local");
    state.appearance_writer.flush();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("palette_source = \"local\""), "{saved}");
    assert!(saved.contains("clock = \"analog\""));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn android_widgets_full_hd() {
    if !config::android_test() {
        return;
    }
    use crate::input::{on_pointer_motion, pointer_button};
    use crate::shell::{FocusAction, HomeHit};
    use std::time::{Duration, Instant};
    let (_display, mut state) = fresh();
    let (w, h) = (1920., 1080.);
    state.display.size = (1920, 1080).into();
    state.shell.sync_home_context(w, h, true, false);
    state.shell.set_reduce_motion(true);
    let click = |state: &mut State, x, y| {
        on_pointer_motion(state, (x, y).into(), 110);
        pointer_button(state, 0x110, true, 111);
        pointer_button(state, 0x110, false, 112);
        assert!(state.swallowed_buttons.is_empty());
    };
    // Default Full HD geometry, right of the clock. Dismiss a press outside its target.
    let (play, reset) = (1608., 1699.);
    click(&mut state, 1583., 158.);
    assert_eq!(state.shell.home.timer.minutes(), 15);
    on_pointer_motion(&mut state, (play, 231.).into(), 100);
    pointer_button(&mut state, 0x110, true, 101);
    assert_eq!(
        state.shell.home.pressed,
        Some(HomeHit::Focus(FocusAction::Toggle))
    );
    on_pointer_motion(&mut state, (play, 460.).into(), 102);
    pointer_button(&mut state, 0x110, false, 103);
    assert!(!state.shell.home.timer.running());

    click(&mut state, play, 231.);
    assert!(state.shell.home.timer.running());
    assert!(state.shell.focus_chip(w).is_none());
    click(&mut state, 1703., 158.);
    assert_eq!(
        state.shell.home.timer.minutes(),
        15,
        "don't reset a running session"
    );
    assert!(state.tick_focus(Instant::now() + Duration::from_secs(8)));
    assert_eq!(state.shell.home.timer.remaining(), 892);

    // In a window the status chip replaces the card and only redraws on label changes.
    state.shell.sync_home_context(w, h, false, false);
    let chip = state.shell.focus_chip(w).unwrap();
    assert!(!state.tick_focus(Instant::now() + Duration::from_secs(10)));
    let x = f64::from(chip.x + chip.w / 2.);
    click(&mut state, x, 18.);
    assert!(!state.shell.home.timer.running());
    assert!(state.shell.focus_chip(w).is_some());
    click(&mut state, x, 18.);
    assert!(state.shell.home.timer.running());
    state.shell.sync_home_context(w, h, true, false);
    click(&mut state, reset, 231.);
    assert_eq!(state.shell.home.timer.remaining(), 900);
    assert!(!state.shell.home.timer.running());

    state.notifications.toggle_quiet();
    state.poll_notifications();
    click(&mut state, play, 231.);
    // Hold pause through the deadline. The release must not restart the session.
    pointer_button(&mut state, 0x110, true, 120);
    let end = Instant::now() + Duration::from_secs(901);
    assert!(state.tick_focus(end));
    pointer_button(&mut state, 0x110, false, 121);
    assert!(!state.tick_focus(end));
    state.poll_notifications();
    assert!(state.shell.home.timer.finished());
    assert_eq!(state.shell.notifications.items.len(), 1);
    let notice = &state.shell.notifications.items[0];
    assert!(notice.local && notice.body.contains("15 minutes"));
    assert!(state
        .shell
        .render_banner(&state.theme, &mut state.fonts, w, h, state.cursor)
        .is_none());
    assert!(state.shell.focus_chip(w).is_none());
    click(&mut state, play, 231.);
    assert!(state.shell.home.timer.running());
}
