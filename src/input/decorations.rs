//! Use scene ordering for hover/release, so overlays cannot click through.
use super::{
    target::{target, Target},
    *,
};
use crate::{desktop::hit_test::WindowHit, shell::DecorButton};
use smithay::desktop::Window;

fn hit(state: &State, pos: Point<f64, Logical>) -> Option<(Window, DecorButton)> {
    if !matches!(state.interaction, Interaction::None) || state.pointer.is_grabbed() {
        return None;
    }
    match target(state, pos) {
        Target::Window(WindowHit::Decoration { window, hit, .. }) => {
            DecorButton::from_hit(hit).map(|button| (window, button))
        }
        _ => None,
    }
}
pub(crate) fn update_hover(state: &mut State) -> bool {
    let next = hit(state, state.cursor);
    state.shell.decoration_controls.hover(next)
}
pub(super) fn release(state: &mut State, pos: Point<f64, Logical>) -> bool {
    if !state.shell.decoration_controls.has_press() {
        return false;
    }
    let hit = hit(state, pos);
    if let Some((window, button)) = state.shell.decoration_controls.release(hit) {
        match button {
            DecorButton::Close => state.request_close_window(&window),
            DecorButton::Minimize => state.minimize_window(&window),
            DecorButton::Maximize => state.toggle_maximize(&window),
        }
    }
    true
}

use smithay::input::pointer::{CursorIcon, CursorImageStatus};

fn edge_cursor(edges: ResizeEdges) -> CursorIcon {
    if (edges.left && edges.top) || (edges.right && edges.bottom) {
        CursorIcon::NwseResize
    } else if (edges.left && edges.bottom) || (edges.right && edges.top) {
        CursorIcon::NeswResize
    } else if edges.left || edges.right {
        CursorIcon::EwResize
    } else {
        CursorIcon::NsResize
    }
}

/// A client may have hidden its cursor for video playback or installed a text
/// caret. Keep that choice inside the client and during its implicit grabs.
pub(crate) fn cursor(state: &State) -> CursorImageStatus {
    let icon = match &state.interaction {
        Interaction::Resize { edges, .. } => edge_cursor(*edges),
        Interaction::SplitDivider => CursorIcon::EwResize,
        Interaction::Move { .. } => CursorIcon::Move,
        Interaction::Brightness
        | Interaction::ShadeBrightness
        | Interaction::ShadeVolume { .. } => CursorIcon::Default,
        Interaction::None if state.pointer.is_grabbed() => return state.cursor_status.clone(),
        Interaction::None => match target(state, state.cursor) {
            Target::Window(WindowHit::Client { .. }) => return state.cursor_status.clone(),
            Target::Window(WindowHit::Decoration {
                hit: DecorHit::Resize(edges),
                ..
            }) => edge_cursor(edges),
            Target::Shell(target::Control::SplitDivider) => CursorIcon::EwResize,
            _ => CursorIcon::Default,
        },
    };
    CursorImageStatus::Named(icon)
}
