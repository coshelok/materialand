//! Actions.
use super::*;
pub fn open_launcher(state: &mut State, origin: shell::RectF) {
    super::prepare_shell_overlay(state);
    state.overview.close(state.shell.reduce_motion);
    state.shell.close_app_menu();
    state.shell.set_calendar_open(false);
    state.shell.launcher_open = true;
    state.shell.clear_launcher_query();
    state.shell.brightness_open = false;
    state.shell.set_brightness_open(false);
    state.shell.power_open = false;
    state.shell.set_power_open(false);
    state.shell.set_quick_settings_open(false);
    state.shell.set_launcher_origin(origin);
    state.shell.set_launcher_open(true);
    state.sync_search_windows(&dock_items(state));
    if shell::android_mode() {
        // Typing on Home feeds the first character immediately. Do not
        // synchronously rasterize an unused empty query before that.
        return;
    }
    // Rasterise the overlay's cached layer now, so its open animation runs at
    // full speed instead of stalling on the first frame.
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    let theme = state.theme;
    let _ = state
        .shell
        .render_launcher(&theme, &mut state.fonts, w, h, 1.0, None);
}

pub fn close_launcher(state: &mut State) {
    state.shell.close_app_menu();
    state.shell.launcher_open = false;
    state.shell.set_launcher_open(false);
}

pub(super) fn activate_result(state: &mut State, slot: usize) {
    let Some(&item) = state.shell.search_results().get(slot) else {
        return;
    };
    let origin = launcher_launch_origin(state, slot);
    match item {
        shell::SearchItem::App(i) => {
            let app = state.shell.apps[i].clone();
            launch_or_focus(state, &app, origin);
        }
        shell::SearchItem::Window(i) => {
            if let Some(win) = state.shell.result_window(i) {
                if state.windows.order.contains(&win) && state.window_has_content(&win) {
                    super::home::focus_task(state, win, origin);
                }
            }
        }
        shell::SearchItem::Setting(i) => {
            super::home::open_settings_page(state, crate::app::settings::TARGETS[i].0, origin)
        }
    }
    close_launcher(state);
}

pub(crate) fn finish_compositor_press(state: &mut State, pos: Point<f64, Logical>) {
    if super::decorations::release(state, pos) {
        return;
    }
    if std::mem::take(&mut state.shell.consume_menu_release) {
        return;
    }
    if super::shortcut_drag::release(state, pos) {
        return;
    }
    if state.overview.open
        && state.shell.press_dock.is_none()
        && state.shell.press_top.is_none()
        && state.shell.app_menu.is_none()
    {
        if state.overview.finish_pan(
            state.display.size.w as f32,
            state.display.size.h as f32,
            pos,
            state.shell.reduce_motion,
        ) {
            return;
        }
        if let Some(mut hit) = state.overview.pressed.take() {
            if state.overview.drag_y < -config::design().overview.dismiss_threshold {
                hit.action = crate::desktop::overview::OverviewAction::Close;
                state.overview_action(hit);
            } else if state.overview.drag_y.abs() < config::design().drag.threshold
                && state.overview_hit(
                    state.display.size.w as f32,
                    state.display.size.h as f32,
                    pos,
                ) == Some(hit)
            {
                state.overview_action(hit);
            } else {
                state
                    .overview
                    .cancel_drag(hit.index, state.shell.reduce_motion);
            }
        } else if std::mem::take(&mut state.overview.background_pressed) {
            state.overview.close(state.shell.reduce_motion);
        }
        state.overview.drag_y = 0.0;
        return;
    }
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    let menu_point = state.shell.app_menu_point(w, h, pos);
    if let Some(menu) = &mut state.shell.app_menu {
        if let Some(row) = menu.pressed.take() {
            if menu.layout(w, h).hit(menu_point) == Some(row) {
                super::app_menu::activate(state, row);
            }
        }
        return;
    }
    if let Some(action) = state.shell.calendar.pressed.take() {
        if state.shell.calendar.open
            && shell::calendar_hit(w, h, state.shell.calendar_placement(w, h).unmap(pos))
                == Some(action)
        {
            state.shell.calendar.navigate(action);
        }
        return;
    }
    if let Some(hit) = state.shell.home.pressed.take() {
        if let Some(key) = hit.widget_key() {
            state.shell.press_end(key);
        }
        if let shell::HomeHit::App(i) = hit {
            state.shell.press_end(PressKey::Home(i));
        }
        if matches!(super::target::target(state,pos), super::target::Target::Shell(super::target::Control::Home(released)) if released == hit)
        {
            match hit {
                shell::HomeHit::App(i) => {
                    if let Some(app) = state.shell.home.apps.get(i).cloned() {
                        let tile = state.shell.home_tile_rect(w, h, i);
                        let icon = shell::app_icon_rect(tile);
                        launch_or_focus(state, &app, Some(icon));
                    }
                }
                shell::HomeHit::Focus(action) => state.focus_action(action),
                shell::HomeHit::Player(cmd, _) => {
                    if let Some(player) = &state.shell.player {
                        state.services.media.command(player, cmd);
                    }
                }
                shell::HomeHit::Previous => state.shell.turn_home_page(w, h, -1),
                shell::HomeHit::Next => state.shell.turn_home_page(w, h, 1),
                shell::HomeHit::Search => {
                    open_launcher(state, state.shell.home_search_rect(w, h));
                }
                shell::HomeHit::Calendar => {
                    super::prepare_shell_overlay(state);
                    state.shell.set_calendar_open(true);
                }
            }
        }
        return;
    }
    let mut consumed = false;
    let mut qs_pos = state.shell.shade_content_point(w, h, pos).unwrap_or(pos);
    let launcher_pos = state
        .shell
        .launcher_placement(w, h, state.shell.launcher_progress())
        .unmap(pos);
    let qs_body_contains = qs_pos.y
        >= f64::from(
            shell::quick_settings_rect(w, h).y
                + shell::controls_header(
                    shell::quick_settings_rect(w, h),
                    state.shell.appearance_page,
                ),
        )
        && shell::quick_settings_rect(w, h).contains(qs_pos);
    qs_pos.y += f64::from(state.shell.shade_scroll - state.shell.tile_inset());
    let power_pos = state
        .shell
        .power_placement(w, h, state.shell.power_progress())
        .unmap(pos);

    if let Some(action) = state.shell.press_top.take() {
        consumed = true;
        state.shell.press_end(PressKey::Top(action));
        if matches!(super::target::target(state, pos), super::target::Target::Shell(super::target::Control::Top(released)) if released == action)
        {
            perform_top_action(state, action);
        }
    }

    if let Some(i) = state.shell.press_dock.take() {
        consumed = true;
        state.shell.press_end(PressKey::Dock(i));
        let items = dock_items(state);
        if state.shell.dock_hit(w, h, items.len(), pos) == Some(i) {
            state.overview.close(state.shell.reduce_motion);
            match items.get(i).cloned() {
                Some(DockItem::Launcher) => {
                    let origin = state.shell.dock_item_rect(w, h, items.len(), i);
                    open_launcher(state, origin);
                }
                Some(DockItem::Launch(app)) => {
                    let icon = state.shell.dock_item_rect(w, h, items.len(), i);
                    launch_or_focus(state, &app, Some(icon));
                }
                Some(DockItem::Focus { window, .. }) => {
                    let icon = state.shell.dock_item_rect(w, h, items.len(), i);
                    super::home::focus_task(state, window, Some(icon));
                }
                None => {}
            }
        }
    }

    if let Some(action) = state.shell.press_tile.take() {
        consumed = true;
        let i = shell::quick_action_index(action);
        state.shell.press_end(PressKey::Tile(i));
        // The small details button and the radio switch have different
        // owners. Sliding onto a chevron must never toggle the device.
        if matches!(super::target::target(state, pos), super::target::Target::Shell(super::target::Control::Quick(released)) if released == action)
        {
            perform_quick_action(state, action);
        }
    }

    if let Some(hit) = state.shell.press_style.take() {
        use super::target::{target, Control, Target};
        state.shell.press_end(PressKey::Style(hit.slot));
        if matches!(target(state, pos), Target::Shell(Control::Style(released)) if released == hit)
        {
            if hit.choice == shell::StyleChoice::Widgets {
                if state.windows.space.elements().next().is_some() {
                    show_home(state);
                }
                state.shell.set_quick_settings_open(false);
                state.shell.open_widget_editor(w, h);
            } else {
                state.edit_style(hit.choice);
            }
        }
        return;
    }

    if let Some(i) = state.shell.press_chip.take() {
        consumed = true;
        state.shell.press_end(PressKey::Chip(i));
        if state.shell.quick_settings_open
            && qs_body_contains
            && state.shell.shade_content_visible(w, h, pos)
            && state.shell.appearance_page
            && shell::palette_chip_rect_in(shell::quick_settings_rect(w, h), i).contains(qs_pos)
        {
            state.set_variant(VARIANTS[i]);
        }
    }

    if let Some(hit) = state.shell.press_search.take() {
        consumed = true;
        if state.shell.launcher_open && state.shell.launcher_hit(w, h, launcher_pos) == hit {
            match hit {
                LauncherHit::Scope(scope) => state.shell.set_scope(scope),
                LauncherHit::Clear => state.shell.clear_launcher_query(),
                LauncherHit::Dismiss => close_launcher(state),
                LauncherHit::Settings => {
                    if let Some((_, button)) =
                        shell::drawer_buttons(w, h).find(|(action, _)| *action == hit)
                    {
                        let origin = state
                            .shell
                            .launcher_placement(w, h, state.shell.launcher_progress())
                            .map_rect(button);
                        launch_settings(state, origin);
                    }
                    close_launcher(state);
                }
                _ => {}
            }
        }
    }

    if let Some(slot) = state.shell.press_launch.take() {
        consumed = true;
        state.shell.press_end(PressKey::Launcher(slot));
        if state.shell.launcher_open
            && state.shell.launcher_hit(w, h, launcher_pos) == LauncherHit::Tile(slot)
        {
            activate_result(state, slot);
        }
    }

    if let Some(i) = state.shell.press_power.take() {
        consumed = true;
        state.shell.press_end(PressKey::Power(i));
        if state.shell.power_open && state.shell.power_hit(w, h, power_pos) == Some(i) {
            activate_power_button(state, i);
        }
    }

    if !consumed
        && state.shell.launcher_open
        && state.shell.launcher_hit(w, h, launcher_pos) == LauncherHit::Scrim
    {
        close_launcher(state);
    }
}

pub(crate) fn perform_top_action(state: &mut State, action: TopAction) {
    let w = state.display.size.w as f32;
    if action != TopAction::Clock {
        state.shell.set_calendar_open(false);
    }
    match action {
        TopAction::Home => show_home(state),
        TopAction::Clock => {
            let open = !state.shell.calendar.open;
            state.shell.set_brightness_open(false);
            state.shell.set_power_open(false);
            state.shell.set_quick_settings_open(false);
            state.shell.set_calendar_open(open);
        }
        TopAction::Launcher => {
            open_launcher(state, shell::topbar_button_rect(w, TopAction::Launcher));
        }
        TopAction::Brightness => {
            state.shell.power_open = false;
            state.shell.set_power_open(false);
            state.shell.brightness_open = !state.shell.brightness_open;
            let open = state.shell.brightness_open;
            state.shell.set_brightness_open(open);
        }
        TopAction::Theme => {
            // Radial reveal grows out of the button the user pressed.
            let rect = shell::topbar_button_rect(w, TopAction::Theme);
            state.toggle_theme(Point::from((
                rect.x as f64 + rect.w as f64 / 2.0,
                rect.y as f64 + rect.h as f64 / 2.0,
            )));
        }
        TopAction::QuickSettings => {
            let open = !state.shell.quick_settings_open;
            state.shell.brightness_open = false;
            state.shell.set_brightness_open(false);
            state.shell.power_open = false;
            state.shell.set_power_open(false);
            state
                .shell
                .set_qs_origin(shell::topbar_button_rect(w, TopAction::QuickSettings));
            state.shell.set_quick_settings_open(open);
        }
        TopAction::Power => {
            // The user button opens the session menu; quitting the compositor
            // is now a deliberate choice inside that menu.
            let open = !state.shell.power_open;
            state.shell.brightness_open = false;
            state.shell.set_brightness_open(false);
            state.shell.set_quick_settings_open(false);
            state.shell.power_direct = state.session_mode;
            state.shell.set_power_open(open);
        }
    }
}

pub(super) fn activate_power_button(state: &mut State, index: usize) {
    if !state.shell.power_open {
        return;
    }
    if !shell::android_mode() {
        if let Some(&action) = shell::POWER_ACTIONS.get(index) {
            perform_power_action(state, action);
        }
        return;
    }
    if !state.shell.power_buttons().contains(&index) {
        return;
    }
    match index {
        shell::POWER_SETTINGS => {
            state.shell.set_power_open(false);
            super::home::open_settings_page(state, "power", None);
        }
        shell::POWER_CANCEL => state.shell.set_power_open(false),
        shell::POWER_BACK => state.shell.set_power_confirmation(None),
        shell::POWER_CONFIRM => {
            if let Some(action) = state.shell.power_confirm {
                perform_power_action(state, action);
            }
        }
        _ => state
            .shell
            .set_power_confirmation(Some(shell::POWER_ACTIONS[index])),
    }
}

pub(crate) fn perform_power_action(state: &mut State, action: shell::PowerAction) {
    if !state.session_mode && !matches!(action, shell::PowerAction::Logout) {
        return;
    }
    state.shell.power_open = false;
    state.shell.set_power_open(false);
    match action {
        shell::PowerAction::PowerOff => state
            .launches
            .spawn_system(&["systemctl", "poweroff"], "Power off"),
        shell::PowerAction::Restart => state
            .launches
            .spawn_system(&["systemctl", "reboot"], "Restart"),
        shell::PowerAction::Logout => state.running = false,
    }
}

fn launch_settings(state: &mut State, origin: shell::RectF) {
    if let Some(app) = shell::Shell::builtin_settings() {
        launch_or_focus(state, &app, Some(origin));
    } else {
        crate::app::settings::open(state);
    }
}

pub(super) fn perform_quick_action(state: &mut State, action: QuickAction) {
    match action {
        QuickAction::Wifi => {
            if state.services.status.wifi.available && !state.services.status.wifi.busy {
                state.services.request(crate::system::Action::Wifi(
                    !state.services.status.wifi.enabled,
                ));
                state.shell.set_system_status(state.services.status.clone());
            }
        }
        QuickAction::Bluetooth => {
            if state.services.status.bluetooth.available && !state.services.status.bluetooth.busy {
                state.services.request(crate::system::Action::Bluetooth(
                    !state.services.status.bluetooth.enabled,
                ));
                state.shell.set_system_status(state.services.status.clone());
            }
        }
        QuickAction::Quiet => {
            state.notifications.toggle_quiet();
            if let Some(snapshot) = state.notifications.poll() {
                state.shell.set_notifications(snapshot);
            }
        }
        QuickAction::DarkMode => {
            if state.shell.using_system_palette {
                state.edit_style(shell::StyleChoice::Dark(!state.theme.is_dark));
            } else {
                state.toggle_theme(state.cursor);
            }
        }
        QuickAction::Sound => {
            state.shell.connection_page = Some(QuickAction::Sound);
            state.shell.reset_shade_scroll();
        }
        QuickAction::Settings => {
            if shell::android_mode() {
                let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
                let button = shell::shade_header_button(shell::quick_settings_rect(w, h), 1);
                let origin = state
                    .shell
                    .quick_settings_placement(w, h, state.shell.quick_settings_progress())
                    .map_rect(button);
                launch_settings(state, origin);
            } else {
                crate::app::settings::open(state);
            }
            state.shell.set_quick_settings_open(false);
        }
        QuickAction::NightLight => {
            if state.shell.night_light_available {
                state.shell.toggle_night_light();
            }
        }
        QuickAction::ReduceMotion => {
            state.toggle_reduce_motion();
        }
        QuickAction::Brightness => {
            state.shell.set_quick_settings_open(false);
            state.shell.brightness_open = true;
            state.shell.set_brightness_open(true);
        }
    }
}
