//! Returning home suspends windows; opening an existing app restores its slot.
use super::*;
pub fn show_home(state: &mut State) {
    super::prepare_shell_overlay(state);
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
    for window in windows {
        state.minimize_window(&window);
    }
    state.shell.reveal_home();
}
pub(super) fn launch_or_focus(
    state: &mut State,
    app: &config::AppEntry,
    origin: Option<shell::RectF>,
) {
    let identity = app.identity();
    let items = dock_items(state);
    let existing = items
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
        .cloned();
    if let Some(window) = existing {
        focus_task(state, window, origin);
    } else {
        if let Some(origin) = origin {
            state.shell.remember_app_launch(app, origin);
        }
        spawn_program(&app.command_in_terminal(&state.shell.terminal));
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
    let design = crate::config::design();
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    let mut origin = shell::launcher_grid_origin(w, h);
    origin.1 -= state.shell.launcher_scroll();
    let (x, y) = shell::launcher_tile_pos(
        origin,
        slot,
        shell::launcher_columns(shell::launcher_card(w, h).w),
    );
    let icon = shell::app_icon_rect(shell::RectF {
        x,
        y,
        w: design.launcher.tile_size,
        h: design.launcher.tile_size,
    });
    let viewport = shell::launcher_viewport(w, h);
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
