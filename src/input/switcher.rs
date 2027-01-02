//! Alt+Tab uses a stable, most-recent-first order for one chord. Only
//! committing a selection changes keyboard focus or restores a minimized app.
use super::*;
use smithay::{
    desktop::Window, reexports::wayland_server::Resource, utils::Size, wayland::seat::WaylandFocus,
};

pub(crate) struct Switcher {
    pub windows: Vec<Window>,
    pub selected: usize,
    pub hover: Option<usize>,
    pressed: Option<Window>,
    scroll: f64,
    pub cache: Option<(
        u64,
        smithay::backend::renderer::element::memory::MemoryRenderBuffer,
    )>,
}

fn next(len: usize, current: Option<usize>, reverse: bool) -> usize {
    match (current, reverse) {
        (None, false) => 0,
        (None | Some(0), true) => len - 1,
        (Some(i), true) => i - 1,
        (Some(i), false) => (i + 1) % len,
    }
}

impl Switcher {
    pub fn layout(&self, size: Size<i32, Logical>) -> shell::SwitchLayout {
        shell::SwitchLayout::new(size, self.windows.len(), self.selected)
    }

    fn step(&mut self, reverse: bool) {
        self.selected = next(self.windows.len(), Some(self.selected), reverse);
        self.hover = None;
        self.pressed = None;
    }

    pub fn scroll(&mut self, delta: f64) {
        if !delta.is_finite() || self.pressed.is_some() {
            return;
        }
        if self.scroll.signum() != delta.signum() {
            self.scroll = 0.;
        }
        self.scroll += delta;
        if self.scroll.abs() >= 64. {
            self.step(self.scroll < 0.);
            self.scroll = 0.;
        }
    }

    pub fn hit(&self, size: Size<i32, Logical>, point: Point<f64, Logical>) -> Option<usize> {
        self.layout(size).hit(point)
    }
}

fn begin(state: &mut State, reverse: bool) -> bool {
    if state.keyboard.is_grabbed()
        || state.pointer.is_grabbed()
        || !state.forwarded_buttons.is_empty()
        || !state.swallowed_buttons.is_empty()
        || !matches!(state.interaction, Interaction::None)
        || state.shell.power_open
        || state.shortcut_drag.is_some()
    {
        return false;
    }
    let mut windows = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for window in state
        .windows
        .recent
        .iter()
        .rev()
        .chain(state.windows.order.iter().rev())
    {
        if window.wl_surface().is_some_and(|s| seen.insert(s.id()))
            && state.window_has_content(window)
        {
            windows.push(window.clone());
        }
    }
    let current = windows
        .iter()
        .position(|w| state.windows.focused.as_ref() == Some(w));
    if windows.is_empty() || (windows.len() == 1 && current.is_some()) {
        return true;
    }
    let selected = next(windows.len(), current, reverse);
    super::prepare_shell_overlay(state);
    state.overview.close(state.shell.reduce_motion);
    close_launcher(state);
    state.shell.set_quick_settings_open(false);
    state.shell.set_brightness_open(false);
    state.shell.set_calendar_open(false);
    state.switcher = Some(Switcher {
        windows,
        selected,
        hover: None,
        pressed: None,
        scroll: 0.,
        cache: None,
    });
    true
}

pub(super) fn commit(state: &mut State) {
    let Some(switcher) = state.switcher.take() else {
        return;
    };
    let window = switcher.windows[switcher.selected].clone();
    if state.windows.order.contains(&window) && state.window_has_content(&window) {
        super::home::focus_task(state, window, None);
    }
}

pub(super) fn key(
    state: &mut State,
    mods: &ModifiersState,
    sym: Keysym,
    raw: Keysym,
    code: smithay::input::keyboard::Keycode,
) -> bool {
    use smithay::input::keyboard::Keycode;
    // XKB's Alt+Shift group toggle may consume Shift and report a group
    // switching keysym instead of Shift_L/R. The physical Shift keys still
    // determine the direction of the compositor's Alt+Tab chord.
    let shift_key = |key| key == Keycode::from(50u32) || key == Keycode::from(62u32);
    let reverse = mods.shift || state.keyboard.pressed_keys().iter().copied().any(shift_key);
    let tab = matches!(raw, Keysym::Tab | Keysym::ISO_Left_Tab);
    if state.switcher.is_none() {
        return tab && mods.alt && !mods.ctrl && !mods.logo && begin(state, reverse);
    }
    if shift_key(code)
        || matches!(
            sym,
            Keysym::Shift_L | Keysym::Shift_R | Keysym::Alt_L | Keysym::Alt_R
        )
    {
        // Preserve the modifier stream already delivered to the active client.
        return false;
    }
    let switcher = state.switcher.as_mut().unwrap();
    match sym {
        Keysym::Escape | Keysym::XF86_Back => state.switcher = None,
        Keysym::Return | Keysym::KP_Enter => commit(state),
        Keysym::Left | Keysym::Up => switcher.step(true),
        Keysym::Right | Keysym::Down => switcher.step(false),
        _ if tab => switcher.step(reverse),
        _ => {}
    }
    true
}

/// Do not replace a vanished selection with an unrelated target on Alt release.
pub(crate) fn remove(state: &mut State, window: &Window) {
    let Some(switcher) = state.switcher.as_mut() else {
        return;
    };
    let Some(index) = switcher.windows.iter().position(|w| w == window) else {
        return;
    };
    if index == switcher.selected {
        state.switcher = None;
        return;
    }
    switcher.windows.remove(index);
    if index < switcher.selected {
        switcher.selected -= 1;
    }
    switcher.hover = None;
    switcher.pressed = None;
}

pub(super) fn button(state: &mut State, button: u32, pressed: bool) -> bool {
    let Some(switcher) = &mut state.switcher else {
        return false;
    };
    let hit = switcher.hit(state.display.size, state.cursor);
    if pressed {
        state.swallowed_buttons.insert(button);
        // Alt, Escape, a new dialog or a destroyed client may dismiss the
        // picker before this button is released. Keep the release owned.
        state.shell.consume_menu_release |= button == BTN_LEFT;
        if button == BTN_LEFT && hit.is_some() {
            switcher.pressed = hit.map(|index| switcher.windows[index].clone());
        } else {
            state.switcher = None;
        }
    } else {
        state.swallowed_buttons.remove(&button);
        if button == BTN_LEFT {
            state.shell.consume_menu_release = false;
            let press = switcher.pressed.take();
            if let Some(index) = hit.filter(|&i| press.as_ref() == Some(&switcher.windows[i])) {
                switcher.selected = index;
                commit(state);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switch_cycle_wraps_in_either_direction_and_starts_at_the_front_from_home() {
        assert_eq!(next(3, None, false), 0);
        assert_eq!(next(3, None, true), 2);
        assert_eq!(next(3, Some(0), false), 1);
        assert_eq!(next(3, Some(2), false), 0);
        assert_eq!(next(3, Some(0), true), 2);
        assert_eq!(next(3, Some(2), true), 1);
        assert_eq!(next(1, Some(0), false), 0);
    }
}
