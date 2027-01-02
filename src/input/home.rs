//! Returning home suspends windows; opening an existing app restores its slot.
use super::*;
pub fn show_home(state: &mut State) {
    state.shell.cancel_starting();
    super::prepare_shell_overlay(state);
    let from_recents = state.capture_recents_home();
    state.overview.close(state.shell.reduce_motion);
    state.shell.cancel_presses();
    if let Some(button) = state.interaction.button() {
        state.finish_interaction(button);
    }
    close_launcher(state);
    state.shell.set_calendar_open(false);
    state.shell.set_brightness_open(false);
    state.shell.set_quick_settings_open(false);
    state.shell.set_power_open(false);
    let windows: Vec<_> = state.windows.space.elements().cloned().collect();
    // Clearing focus once avoids activating other windows as we hide them.
    let serial = state.next_serial();
    state.focus_window(None, serial);
    let had_windows = !windows.is_empty();
    for window in windows {
        state.minimize_window(&window);
    }
    if from_recents {
        // The live card owns the exit. A second spring to the dock would
        // pull it toward the desktop, then flash back as Recents settles.
        state.shell.clear_departures();
    }
    if shell::android_mode() {
        state.shell.turn_home_page(
            state.display.size.w as f32,
            state.display.size.h as f32,
            i32::MIN,
        );
    }
    if !shell::android_mode() || (had_windows && !from_recents) {
        state.shell.reveal_home();
    }
}
fn running_task(state: &State, app: &config::AppEntry) -> Option<smithay::desktop::Window> {
    let identity = app.identity();
    dock_items(state)
        .iter()
        .filter_map(|item| match item {
            DockItem::Focus {
                window,
                app: Some(known),
                ..
            } if known.identity() == identity => Some(window),
            _ => None,
        })
        .max_by_key(|window| state.windows.recent.iter().rposition(|w| w == *window))
        .cloned()
}

pub(super) fn launch_or_focus(
    state: &mut State,
    app: &config::AppEntry,
    origin: Option<shell::RectF>,
) {
    if let Some(window) = running_task(state, app) {
        focus_task(state, window, origin);
    } else {
        let launch = state
            .launches
            .spawn_program(&app.command_in_terminal(&state.shell.terminal), &app.name);
        if let (Some(id), Some(origin)) = (launch, origin) {
            state.shell.remember_app_launch(id, app, origin);
        }
    }
}

/// A deep link must both tell the single-instance client which page to
/// display and bring its task back if Home previously suspended it.
pub(super) fn open_settings_page(state: &mut State, page: &str, origin: Option<shell::RectF>) {
    let launch = crate::app::settings::open_target(state, page);
    if let Some(app) = shell::Shell::builtin_settings() {
        if let Some(window) = running_task(state, &app) {
            focus_task(state, window, origin);
        } else if let (Some(id), Some(origin)) = (launch, origin) {
            state.shell.remember_app_launch(id, &app, origin);
        }
    }
}

pub(super) fn focus_task(
    state: &mut State,
    window: smithay::desktop::Window,
    origin: Option<shell::RectF>,
) {
    let serial = state.next_serial();
    if state.window_props(&window).minimized {
        state.restore_window(&window, serial);
        if let Some(origin) = origin {
            state.shell.set_window_launch_origin(&window, origin);
        }
    } else {
        state.windows.space.raise_element(&window, false);
        state.focus_window(Some(window), serial);
    }
}

pub(super) fn previous_task(state: &mut State) {
    let previous = state
        .windows
        .recent
        .iter()
        .rev()
        .find(|window| {
            Some(*window) != state.windows.focused.as_ref() && state.window_has_content(window)
        })
        .cloned();
    if let Some(window) = previous {
        focus_task(state, window, None);
    }
}

pub(super) fn launcher_launch_origin(state: &State, slot: usize) -> Option<shell::RectF> {
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    let layout = state.shell.result_layout(w, h);
    let icon = layout.icon(layout.rect(slot, state.shell.launcher_scroll()));
    let viewport = layout.viewport;
    if icon.bottom() <= viewport.y || icon.y >= viewport.bottom() {
        return None;
    }
    Some(
        state
            .shell
            .launcher_placement(w, h, state.shell.launcher_progress())
            .map_rect(icon),
    )
}
