//! Coarse window management never takes over arrows in a text box or panel.
//! Choosing a partner uses the same recents flow as the Split button.
use super::*;
use crate::desktop::split::Side;

pub(super) fn handle(state: &mut State, mods: &ModifiersState, key: Keysym) -> bool {
    if !mods.logo
        || mods.alt
        || mods.ctrl
        || !matches!(
            key,
            Keysym::Up | Keysym::Down | Keysym::Left | Keysym::Right
        )
        || state.shell.app_menu.is_some()
        || state.shell.launcher_open
        || state.shell.quick_settings_open
        || state.shell.brightness_open
        || state.shell.power_open
        || state.shell.calendar.open
        || state.keyboard.is_grabbed()
        || state.pointer.is_grabbed()
        || !state.forwarded_buttons.is_empty()
        || !state.swallowed_buttons.is_empty()
        || !matches!(state.interaction, Interaction::None)
        || state.shortcut_drag.is_some()
    {
        return false;
    }

    let side = match key {
        Keysym::Left => Some(Side::Left),
        Keysym::Right => Some(Side::Right),
        _ => None,
    };
    if state.overview.open {
        let Some(side) = side.filter(|_| !mods.shift) else {
            return false;
        };
        if let Some(choice) = &mut state.overview.pending_split {
            choice.side = side;
            state.overview.notice = None;
        } else if let Some(item) = state.overview.items.get(state.overview.selected) {
            state
                .overview
                .choose_side(item.window.clone(), side, state.shell.reduce_motion);
        }
        return true;
    }
    let Some(window) = state.windows.focused.clone() else {
        return false;
    };
    if !state.window_has_content(&window) || state.window_props(&window).minimized {
        return false;
    }
    match side {
        Some(side) if state.split_member(&window) => {
            if mods.shift {
                state.nudge_split(side);
            } else if let Some(split) = &state.split {
                let target = match side {
                    Side::Left => split.left.clone(),
                    Side::Right => split.right.clone(),
                };
                super::home::focus_task(state, target, None);
            }
        }
        _ if mods.shift => return false,
        Some(side) => {
            state.open_overview();
            state
                .overview
                .choose_side(window, side, state.shell.reduce_motion);
        }
        None if key == Keysym::Up => state.expand_window(&window),
        None => state.restore_or_minimize(&window),
    }
    true
}
