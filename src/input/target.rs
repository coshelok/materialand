//! The same ordered target selection is used for motion, wheel and buttons.
use super::*;
use crate::desktop::hit_test::WindowHit;
pub(super) enum Target {
    Shell(Control),
    Window(WindowHit),
    Desktop,
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Control {
    AppearanceRetry,
    AppearancePage,
    Style(shell::StyleHit),
    Status(shell::StatusAction),
    System(shell::SystemKey),
    Notification(shell::NotificationHit),
    Media(crate::system::media::Command),
    Overview(crate::desktop::overview::OverviewHit),
    SplitDivider,
    ShadeHeader(TopAction),
    ShadePage,
    ShadeSettings,
    EditTiles,
    Volume(shell::LevelHit),
    ConnectionPage(QuickAction),
    Connection(usize),
    ConnectionSettings,
    AppMenu(usize),
    Home(shell::HomeHit),
    Calendar(shell::CalendarAction),
    Top(TopAction),
    Dock(usize),
    Quick(QuickAction),
    Chip(usize),
    Power(usize),
    Brightness(f32),
    ShadeBrightness(f32),
    Launcher(LauncherHit),
    Block,
}
pub(super) fn target(state: &State, pos: Point<f64, Logical>) -> Target {
    if state.shell.editing_widgets() || state.shell.editing_tiles() || state.switcher.is_some() {
        return Target::Shell(Control::Block);
    }
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    if let Some(menu) = &state.shell.app_menu {
        return Target::Shell(
            menu.layout(w, h)
                .hit(state.shell.app_menu_point(w, h, pos))
                .map(Control::AppMenu)
                .unwrap_or(Control::Block),
        );
    }
    if shell::tablet_mode() && (state.shell.power_open || state.shell.power_progress() > 0.001) {
        let point = state
            .shell
            .power_placement(w, h, state.shell.power_progress())
            .unmap(pos);
        return Target::Shell(if state.shell.power_open {
            state
                .shell
                .power_hit(w, h, point)
                .map(Control::Power)
                .unwrap_or(Control::Block)
        } else {
            Control::Block
        });
    }
    let fullscreen = state.has_fullscreen_window();
    if smart_tray_visible(state, fullscreen)
        || state
            .shell
            .statusbar_visible(fullscreen, state.overview.visible())
    {
        if state.shell.focus_chip(w).is_some_and(|r| r.contains(pos)) {
            return Target::Shell(Control::Status(shell::StatusAction::Focus));
        }
        if let Some(action) = shell::system_area_hit(w, h, pos) {
            return Target::Shell(Control::Status(action));
        }
        if shell::android_mode() {
            if let Some(key) = state.shell.system_key(w, h, pos) {
                return Target::Shell(Control::System(key));
            }
        } else if shell::tablet_mode() && shell::navigation_handle_hit(w, h).contains(pos) {
            return Target::Shell(Control::Top(TopAction::Home));
        }
    }
    if state.overview.open {
        if state
            .shell
            .dock_rect(w, h, dock_item_count(state))
            .contains(pos)
        {
            return Target::Shell(
                state
                    .shell
                    .dock_hit(w, h, dock_item_count(state), pos)
                    .map(Control::Dock)
                    .unwrap_or(Control::Block),
            );
        }
        return Target::Shell(
            state
                .overview_hit(w, h, pos)
                .map(Control::Overview)
                .unwrap_or(Control::Block),
        );
    }
    if state.overview.visible() {
        return Target::Shell(Control::Block);
    }
    if state.shell.calendar.open {
        let local = state.shell.calendar_placement(w, h).unmap(pos);
        if shell::calendar_rect(w, h).contains(local) {
            return Target::Shell(
                shell::calendar_hit(w, h, local)
                    .map(Control::Calendar)
                    .unwrap_or(Control::Block),
            );
        }
    }
    let power_pos = state
        .shell
        .power_placement(w, h, state.shell.power_progress())
        .unmap(pos);
    let brightness_pos = state
        .shell
        .brightness_placement(w, state.shell.brightness_progress())
        .unmap(pos);
    let mut qs_pos = state
        .shell
        .quick_settings_placement(w, h, state.shell.quick_settings_progress())
        .unmap(pos);
    if state.shell.power_open && shell::power_menu_rect(w, h).contains(power_pos) {
        return Target::Shell(
            state
                .shell
                .power_hit(w, h, power_pos)
                .map(Control::Power)
                .unwrap_or(Control::Block),
        );
    }
    if state.shell.brightness_open && shell::brightness_popup(w).contains(brightness_pos) {
        return Target::Shell(
            shell::brightness_hit(w, brightness_pos)
                .filter(|_| state.shell.brightness_available)
                .map(Control::Brightness)
                .unwrap_or(Control::Block),
        );
    }
    if state.shell.launcher_open {
        return Target::Shell(Control::Launcher(
            state.shell.launcher_hit(
                w,
                h,
                state
                    .shell
                    .launcher_placement(w, h, state.shell.launcher_progress())
                    .unmap(pos),
            ),
        ));
    }
    if state.shell.quick_settings_open {
        let Some(point) = state.shell.shade_content_point(w, h, pos) else {
            return Target::Shell(Control::Block);
        };
        qs_pos = point;
        if let Some(cmd) = state.shell.media_hit(w, h, point) {
            return Target::Shell(Control::Media(cmd));
        }
    }
    if state.shell.quick_settings_open
        && shell::shade_split(w)
        && shell::notification_panel(w, h).contains_rounded(qs_pos, shell::shade_radius())
    {
        return Target::Shell(
            state
                .shell
                .notification_hit(w, h, qs_pos)
                .map(Control::Notification)
                .unwrap_or(Control::Block),
        );
    }
    if state.shell.quick_settings_open
        && shell::quick_settings_rect(w, h).contains_rounded(qs_pos, shell::shade_radius())
    {
        if state.shell.appearance_error.is_some()
            && state
                .shell
                .appearance_status_rect(shell::quick_settings_rect(w, h), shell::shade_split(w))
                .contains(qs_pos)
        {
            return Target::Shell(Control::AppearanceRetry);
        }
        if shell::tablet_mode()
            && (!state.shell.notifications_open || shell::shade_split(w))
            && state.shell.connection_page.is_none()
            && !state.shell.appearance_page
        {
            let mut level_pos = qs_pos;
            let r = shell::quick_settings_rect(w, h);
            if shell::android_mode() {
                let pinned = shell::controls_header(r, false);
                if pinned < shell::quick_tiles_top() && level_pos.y >= f64::from(r.y + pinned) {
                    level_pos.y += f64::from(state.shell.shade_scroll);
                }
                if let Some(hit) = shell::shade_volume_hit(w, h, level_pos) {
                    return Target::Shell(
                        if state.shell.sound.volume.is_some() && state.shell.sound.pending.is_none()
                        {
                            Control::Volume(hit)
                        } else {
                            Control::Block
                        },
                    );
                }
            }
            if let Some(value) = shell::shade_brightness_hit(w, h, level_pos) {
                return Target::Shell(if state.shell.brightness_available {
                    Control::ShadeBrightness(value)
                } else {
                    Control::Block
                });
            }
        }
        if shell::android_mode() {
            let r = shell::quick_settings_rect(w, h);
            if shell::shade_header_button(r, 0).contains(qs_pos) {
                return Target::Shell(Control::ShadeHeader(TopAction::Power));
            }
            if shell::shade_header_button(r, 1).contains(qs_pos) {
                return Target::Shell(Control::ShadeSettings);
            }
            let root = (!state.shell.notifications_open || shell::shade_split(w))
                && state.shell.connection_page.is_none()
                && !state.shell.appearance_page;
            if root
                && shell::edit_tiles_button(r, shell::shade_split(w))
                    .is_some_and(|b| b.contains(qs_pos))
            {
                return Target::Shell(Control::EditTiles);
            }
            if shell::shade_page_button(w, h).contains(qs_pos) {
                if !root {
                    return Target::Shell(Control::ShadePage);
                }
                if !shell::shade_split(w) {
                    return Target::Shell(Control::Status(shell::StatusAction::Notifications));
                }
            }
            if root
                && (qs_pos.x as f32) < shell::shade_header_button(r, 2).x
                && (qs_pos.y as f32) < r.y + 94.
            {
                return Target::Shell(Control::ShadeHeader(TopAction::Clock));
            }
        } else if (state.shell.notifications_open
            || state.shell.connection_page.is_some()
            || state.shell.appearance_page)
            && shell::shade_page_button(w, h).contains(qs_pos)
        {
            return Target::Shell(Control::ShadePage);
        } else if let Some(action) = shell::shade_header_hit(w, h, qs_pos) {
            return Target::Shell(Control::ShadeHeader(action));
        }
        let content_top = if state.shell.notifications_open && !shell::shade_split(w) {
            shell::notification_top(w)
        } else if state.shell.connection_page.is_some() {
            shell::connection_content_top()
        } else {
            shell::controls_header(
                shell::quick_settings_rect(w, h),
                state.shell.appearance_page,
            )
        };
        if qs_pos.y < f64::from(shell::quick_settings_rect(w, h).y + content_top) {
            return Target::Shell(Control::Block);
        }
        if state.shell.notifications_open && !shell::shade_split(w) {
            return Target::Shell(
                state
                    .shell
                    .notification_hit(w, h, qs_pos)
                    .map(Control::Notification)
                    .unwrap_or(Control::Block),
            );
        }
        if let Some(page) = state.shell.connection_page {
            if (qs_pos.y as f32) < shell::quick_settings_rect(w, h).y + content_top + 40.0 {
                return Target::Shell(Control::ConnectionSettings);
            }
            let row = ((qs_pos.y as f32 - shell::quick_settings_rect(w, h).y - content_top - 48.0
                + state.shell.shade_scroll)
                / config::design().power.row_height)
                .floor();
            let len = state.shell.connection_count(page);
            return Target::Shell(if row >= 0.0 && (row as usize) < len {
                Control::Connection(row as usize)
            } else {
                Control::Block
            });
        }
        qs_pos.y += f64::from(state.shell.shade_scroll - state.shell.tile_inset());
        if state.shell.appearance_page {
            if let Some(hit) = state
                .shell
                .style_hit(shell::quick_settings_rect(w, h), qs_pos)
            {
                return Target::Shell(Control::Style(hit));
            }
            let chip = if state.shell.shade_scroll == 0.0 {
                shell::palette_chip_hit(w, h, qs_pos)
            } else {
                (0..VARIANTS.len()).find(|&i| {
                    shell::palette_chip_rect_in(shell::quick_settings_rect(w, h), i)
                        .contains(qs_pos)
                })
            };
            return Target::Shell(chip.map(Control::Chip).unwrap_or(Control::Block));
        }
        if !shell::smart_dock()
            && shell::shade_style_button(shell::quick_settings_rect(w, h)).contains(qs_pos)
        {
            return Target::Shell(Control::AppearancePage);
        }
        for action in [QuickAction::Wifi, QuickAction::Bluetooth] {
            let Some(r) = shell::quick_setting_tile_rect(w, h, action) else {
                continue;
            };
            if r.contains(qs_pos)
                && qs_pos.x as f32 > r.right() - 48.0
                && (shell::tablet_mode() || qs_pos.y as f32 > r.y + r.h / 2.0)
            {
                return Target::Shell(Control::ConnectionPage(action));
            }
        }

        let control = shell::quick_settings_hit(w, h, qs_pos)
            .map(Control::Quick)
            .unwrap_or(Control::Block);
        return Target::Shell(control);
    }
    if !state.shell.launcher_open
        && !state.shell.quick_settings_open
        && (state.shell.launcher_progress() > 0.001
            || state.shell.quick_settings_progress() > 0.001)
    {
        return Target::Shell(Control::Block);
    }
    if !fullscreen {
        if !shell::tablet_mode() && !shell::smart_dock() && shell::topbar_rect(w).contains(pos) {
            return Target::Shell(
                shell::topbar_hit(w, pos)
                    .map(Control::Top)
                    .unwrap_or(Control::Block),
            );
        }
        if state
            .shell
            .dock_rect(w, h, dock_item_count(state))
            .contains(pos)
        {
            return Target::Shell(
                state
                    .shell
                    .dock_hit(w, h, dock_item_count(state), pos)
                    .map(Control::Dock)
                    .unwrap_or(Control::Block),
            );
        }
    }
    if state.split_divider_hit(pos) {
        return Target::Shell(Control::SplitDivider);
    }
    if let Some(window) = state.window_under(pos) {
        return Target::Window(window);
    }
    if !fullscreen {
        if let Some(hit) = state.shell.home_hit(w, h, pos) {
            return Target::Shell(Control::Home(hit));
        }
    }
    Target::Desktop
}
fn smart_tray_visible(state: &State, fullscreen: bool) -> bool {
    shell::smart_dock() && (!fullscreen || state.overview.visible())
}
pub(super) fn dismiss_outside(state: &mut State, pos: Point<f64, Logical>) {
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    let top = if shell::tablet_mode() || shell::smart_dock() {
        shell::system_area_hit(w, h, pos).map(|a| {
            if a == shell::StatusAction::Clock {
                TopAction::Clock
            } else {
                TopAction::QuickSettings
            }
        })
    } else {
        shell::topbar_hit(w, pos)
    };
    if state.shell.calendar.open
        && !shell::calendar_rect(w, h).contains(state.shell.calendar_placement(w, h).unmap(pos))
        && top != Some(TopAction::Clock)
    {
        state.shell.set_calendar_open(false);
    }
    let power_pos = state
        .shell
        .power_placement(w, h, state.shell.power_progress())
        .unmap(pos);
    let brightness_pos = state
        .shell
        .brightness_placement(w, state.shell.brightness_progress())
        .unmap(pos);
    if state.shell.power_open
        && !shell::power_menu_rect(w, h).contains(power_pos)
        && top != Some(TopAction::Power)
    {
        state.shell.set_power_open(false);
    }
    if state.shell.brightness_open
        && !shell::brightness_popup(w).contains(brightness_pos)
        && top != Some(TopAction::Brightness)
    {
        state.shell.set_brightness_open(false);
    }
    if state.shell.quick_settings_open
        && !state.shell.shade_visible_contains(w, h, pos)
        && top != Some(TopAction::QuickSettings)
    {
        state.shell.set_quick_settings_open(false);
    }
}
pub(super) fn press(state: &mut State, control: Control, pos: Point<f64, Logical>) {
    let design = crate::config::design();
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    super::shortcut_drag::candidate(state, control, pos);
    let (key, rect) = match control {
        Control::Style(hit) => {
            state.shell.press_style = Some(hit);
            let mut rect = hit.rect;
            rect.y -= state.shell.shade_scroll;
            (PressKey::Style(hit.slot), rect)
        }
        Control::AppearancePage => {
            state.shell.set_style_page(true, true);
            state.shell.consume_menu_release = true;
            return;
        }
        Control::AppearanceRetry => {
            state.save_appearance();
            state.shell.consume_menu_release = true;
            return;
        }
        Control::Block if state.overview.open => {
            state.overview.begin_background_drag(pos);
            return;
        }
        Control::Overview(hit) => {
            state.overview.start_drag(hit, pos);
            return;
        }
        Control::SplitDivider => {
            state.begin_split_drag();
            return;
        }
        Control::ConnectionPage(page) => {
            state.shell.connection_page = Some(page);
            state.shell.reset_shade_scroll();
            return;
        }
        Control::Connection(index) => {
            super::navigation::connect(state, index);
            return;
        }
        Control::ConnectionSettings => {
            super::navigation::connection_settings(state);
            return;
        }
        Control::EditTiles => {
            state.shell.open_tile_editor(w, h);
            state.shell.consume_menu_release = true;
            return;
        }
        Control::ShadeSettings => {
            super::actions::perform_quick_action(state, QuickAction::Settings);
            state.shell.consume_menu_release = true;
            return;
        }
        Control::ShadePage => {
            super::navigation::shade_root(state);
            state.shell.consume_menu_release = true;
            return;
        }
        Control::ShadeHeader(action) => {
            super::actions::perform_top_action(state, action);
            state.shell.consume_menu_release = true;
            return;
        }
        Control::Status(action) => {
            super::navigation::status_action(state, action);
            state.shell.consume_menu_release = true;
            return;
        }
        Control::Media(cmd) => {
            if let Some(player) = &state.shell.player {
                state.services.media.command(player, cmd);
            }
            state.shell.consume_menu_release = true;
            return;
        }
        Control::Notification(hit) => {
            use shell::NotificationHit::*;
            match hit {
                Body(_) => {}
                Clear => state
                    .notifications
                    .dismiss(None, &state.shell.notifications),
                Dismiss(id) => state
                    .notifications
                    .dismiss(Some(id), &state.shell.notifications),
                Preferences => {
                    state.shell.set_quick_settings_open(false);
                    super::home::open_settings_page(state, "notifications", None);
                }
                Quiet => state.notifications.toggle_quiet(),
                Group(id) => state.notifications.toggle_group(id),
                More(id) => state.notifications.more(id),
                Invoke(id, generation, index) => {
                    if state.notifications.invoke(id, generation, index) && index.is_none() {
                        state.shell.set_quick_settings_open(false);
                    }
                }
            }
            if let Some(snapshot) = state.notifications.poll() {
                state.shell.apply_notice_action(w, h, hit, snapshot);
            }
            state.shell.consume_menu_release = true;
            return;
        }
        Control::AppMenu(row) => {
            if let Some(menu) = &mut state.shell.app_menu {
                menu.pressed = Some(row);
                menu.selected = row;
                menu.highlight = true;
            }
            return;
        }
        Control::Home(hit) => {
            state.shell.home.pressed = Some(hit);
            if let Some(key) = hit.widget_key() {
                state.shell.press_begin(key, (0., 0.), 0., 0.966);
                return;
            }
            if let shell::HomeHit::App(i) = hit {
                (PressKey::Home(i), state.shell.home_tile_rect(w, h, i))
            } else {
                return;
            }
        }
        Control::Calendar(action) => {
            state.shell.calendar.pressed = Some(action);
            return;
        }
        Control::Top(action) => {
            state.shell.press_top = Some(action);
            if shell::tablet_mode() && action == TopAction::Home {
                return;
            }
            (PressKey::Top(action), shell::topbar_button_rect(w, action))
        }
        Control::Dock(i) => {
            state.shell.press_dock = Some(i);
            (
                PressKey::Dock(i),
                state.shell.dock_item_rect(w, h, dock_item_count(state), i),
            )
        }
        Control::Quick(action) => {
            let Some(mut rect) = shell::quick_setting_tile_rect(w, h, action) else {
                return;
            };
            state.shell.focus_tile = None;
            state.shell.press_tile = Some(action);
            let i = shell::quick_action_index(action);
            rect.y += state.shell.tile_inset() - state.shell.shade_scroll;
            (PressKey::Tile(i), rect)
        }
        Control::Chip(i) => {
            state.shell.press_chip = Some(i);
            let mut rect = shell::palette_chip_rect_in(shell::quick_settings_rect(w, h), i);
            rect.y -= state.shell.shade_scroll;
            (PressKey::Chip(i), rect)
        }
        Control::Power(i) => {
            state.shell.press_power = Some(i);
            (PressKey::Power(i), shell::power_row_rect(w, h, i))
        }
        Control::Launcher(LauncherHit::Alphabet) => {
            let local = state
                .shell
                .launcher_placement(w, h, state.shell.launcher_progress())
                .unmap(pos);
            state.shell.follow_alphabet(w, h, local);
            return;
        }
        Control::Launcher(
            hit @ (LauncherHit::Scope(_)
            | LauncherHit::Clear
            | LauncherHit::Dismiss
            | LauncherHit::Settings),
        ) => {
            state.shell.press_search = Some(hit);
            return;
        }
        Control::Launcher(LauncherHit::Tile(i)) => {
            state.shell.press_launch = Some(i);
            let r = state
                .shell
                .result_layout(w, h)
                .rect(i, state.shell.launcher_scroll());
            (PressKey::Launcher(i), r)
        }
        Control::Volume(hit) => {
            let mute = match hit {
                shell::LevelHit::Mute => state.shell.sound.volume.map(|v| !v.muted),
                shell::LevelHit::Volume(value) => {
                    state.shell.volume_preview = Some(value);
                    None
                }
            };
            state.interaction = Interaction::ShadeVolume {
                sink: state.shell.sound.current.clone(),
                mute,
            };
            state.shell.consume_menu_release = true;
            return;
        }
        Control::ShadeBrightness(value) => {
            if state.shell.brightness_available {
                state.brightness = value;
                state.interaction = Interaction::ShadeBrightness;
                state.shell.set_slider_active(true);
            }
            return;
        }
        Control::Brightness(value) => {
            if !state.shell.brightness_available {
                return;
            }
            state.brightness = value;
            state.interaction = Interaction::Brightness;
            state.shell.set_slider_active(true);
            return;
        }
        _ => return,
    };
    let center = match control {
        Control::Style(_) | Control::Chip(_) if shell::android_mode() => (
            (pos.x as f32 - rect.x).clamp(0., rect.w),
            (pos.y as f32 - rect.y).clamp(0., rect.h),
        ),
        Control::Home(_) | Control::Launcher(_) => (rect.w / 2.0, rect.h / 2.0),
        Control::Quick(_) if shell::android_mode() => (rect.w / 2.0, rect.h / 2.0),
        Control::Top(_) => (
            rect.x - shell::topbar_rect(w).x + rect.w / 2.0,
            rect.y - shell::topbar_rect(w).y + rect.h / 2.0,
        ),
        Control::Dock(_) => (
            rect.x - state.shell.dock_rect(w, h, dock_item_count(state)).x
                + rect.w / 2.0
                + shell::floating_dock_padding(),
            rect.y - state.shell.dock_rect(w, h, dock_item_count(state)).y
                + rect.h / 2.0
                + shell::floating_dock_padding(),
        ),
        Control::Power(_) => (
            rect.x - shell::power_menu_rect(w, h).x + design.shadow.padding + rect.w / 2.0,
            rect.y - shell::power_menu_rect(w, h).y + design.shadow.padding + rect.h / 2.0,
        ),
        _ => (
            rect.x - shell::quick_settings_rect(w, h).x + design.shadow.padding + rect.w / 2.0,
            rect.y - shell::quick_settings_rect(w, h).y + design.shadow.padding + rect.h / 2.0,
        ),
    };
    state.shell.press_begin(
        key,
        center,
        rect.w.max(rect.h) * design.motion.ripple_radius_ratio,
        design.motion.press_scale,
    );
}
