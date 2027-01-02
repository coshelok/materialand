//! Keyboard.
use super::*;
use smithay::input::keyboard::Keycode;
pub fn on_keyboard<B: InputBackend, E: KeyboardKeyEvent<B>>(state: &mut State, event: &E) {
    keyboard_event(state, event.key_code(), event.state(), event.time_msec());
}

pub(crate) fn keyboard_event(state: &mut State, code: Keycode, key_state: KeyState, time: u32) {
    let serial = state.next_serial();
    let keyboard = state.keyboard.clone();
    let pressed = key_state == KeyState::Pressed;
    // Pausing the seat or losing host focus already released held keys.
    // Late physical releases must not reach a newly focused client.
    if !pressed && !keyboard.pressed_keys().contains(&code) {
        return;
    }
    let was_switching = state.switcher.is_some();
    let interrupted = pressed && super::gestures::direct::active(state);
    if pressed {
        super::stop_touchpad_scroll(state);
        super::cancel_swipe(state);
    }
    let mut forwarded = false;
    keyboard.input::<(), _>(
        state,
        code,
        key_state,
        serial,
        time,
        |state, mods, handle| {
            if interrupted && matches!(handle.modified_sym(), Keysym::Escape | Keysym::XF86_Back) {
                state.swallowed_keys.insert(code);
                return FilterResult::Intercept(());
            }
            let result = on_key(state, mods, handle, pressed, code);
            forwarded = matches!(result, FilterResult::Forward);
            result
        },
    );
    if forwarded {
        if let Some(surface) = keyboard.current_focus() {
            state.record_activation_input(serial, &surface);
        }
    }
    // The old client must see the release of the Alt it received. Changing
    // focus inside the filter would forward that release to the next client.
    if !pressed && state.switcher.is_some() && !keyboard.modifier_state().alt {
        super::switcher::commit(state);
    }
    if was_switching && state.switcher.is_none() {
        super::pointer::refresh_focus(state, time);
    }
}

pub(super) fn on_key(
    state: &mut State,
    mods: &ModifiersState,
    handle: smithay::input::keyboard::KeysymHandle<'_>,
    pressed: bool,
    code: Keycode,
) -> FilterResult<()> {
    let sym = handle.modified_sym();
    let is_super = matches!(sym, Keysym::Super_L | Keysym::Super_R);
    let alone = is_super
        && !mods.ctrl
        && !mods.alt
        && !mods.shift
        && state
            .keyboard
            .pressed_keys()
            .iter()
            .all(|held| *held == code)
        && state.forwarded_buttons.is_empty()
        && state.swallowed_buttons.is_empty()
        && matches!(state.interaction, Interaction::None);
    if state.super_tap.key(code, pressed, is_super, alone) && !state.shell.editing_widgets() {
        super::navigation::perform(state, shell::NavAction::Home);
    }
    // Keep modifier delivery intact for client shortcuts and either Super key.
    if is_super {
        if state.switcher.take().is_some() {
            state.super_tap.cancel();
        }
        return FilterResult::Forward;
    }

    // Pair consumed presses with consumed releases even if the shell closes
    // between them (for example, Escape closing a popup or Super+P opening it).
    if !pressed {
        if state.swallowed_keys.remove(&code) {
            return FilterResult::Intercept(());
        }
        return FilterResult::Forward;
    }

    if sym == Keysym::Escape && state.shortcut_drag.as_ref().is_some_and(|drag| drag.active) {
        super::shortcut_drag::cancel(state);
        state.shell.cancel_presses();
        state.shell.consume_menu_release = true;
        state.swallowed_keys.insert(code);
        return FilterResult::Intercept(());
    }
    if state.shell.editing_tiles() {
        if state.swallowed_keys.insert(code) {
            if let Some(edits) = state.shell.tile_editor_key(sym, mods.shift, mods.ctrl) {
                state.apply_tile_edits(edits);
            }
            state.shell.consume_menu_release |= state.swallowed_buttons.contains(&BTN_LEFT);
        }
        return FilterResult::Intercept(());
    }
    if state.shell.editing_widgets() {
        state.shell.widget_key(sym, mods.shift);
        state.swallowed_keys.insert(code);
        return FilterResult::Intercept(());
    }
    if sym == Keysym::F2
        && shell::android_mode()
        && !mods.logo
        && !mods.alt
        && !mods.ctrl
        && !state.overview.visible()
        && state.windows.space.elements().next().is_none()
        && !state.shell.launcher_open
        && !state.shell.quick_settings_open
        && !state.shell.calendar.open
        && state.shell.app_menu.is_none()
        && !state.shell.power_open
        && !state.shell.brightness_open
        && state.swallowed_buttons.is_empty()
        && state.forwarded_buttons.is_empty()
    {
        super::prepare_shell_overlay(state);
        state
            .shell
            .open_widget_editor(state.display.size.w as f32, state.display.size.h as f32);
        state.swallowed_keys.insert(code);
        return FilterResult::Intercept(());
    }
    let raw = handle.raw_latin_sym_or_raw_current_sym().unwrap_or(sym);
    if super::switcher::key(state, mods, sym, raw, code) {
        state.swallowed_keys.insert(code);
        return FilterResult::Intercept(());
    }
    if super::window_keys::handle(state, mods, raw) {
        state.swallowed_keys.insert(code);
        return FilterResult::Intercept(());
    }
    if mods.logo && raw == Keysym::BackSpace {
        state.swallowed_keys.insert(code);
        state.end_split();
        return FilterResult::Intercept(());
    }
    let chord = match raw {
        Keysym::Tab => Some(config::BindingKey::Tab),
        Keysym::Return => Some(config::BindingKey::Return),
        sym => char::from_u32(smithay::input::keyboard::xkb::keysym_to_utf32(sym))
            .map(config::BindingKey::Char),
    };
    let action = chord.and_then(|key| config::binding_for(mods.logo, key));
    let navigation = match action {
        Some(config::BindingAction::Overview) => Some(shell::NavAction::Overview),
        Some(config::BindingAction::Shade) => Some(shell::NavAction::Shade),
        Some(config::BindingAction::Launcher) => Some(shell::NavAction::Launcher),
        Some(config::BindingAction::Home) => Some(shell::NavAction::Home),
        _ => None,
    };
    if let Some(nav) = navigation {
        state.swallowed_keys.insert(code);
        super::navigation::perform(state, nav);
        return FilterResult::Intercept(());
    }
    if matches!(sym, Keysym::Escape | Keysym::XF86_Back) && super::navigation::back(state) {
        state.swallowed_keys.insert(code);
        return FilterResult::Intercept(());
    }
    state.shell.dismiss_starting();
    if state.shell.power_open && shell::android_mode() {
        let fresh = state.swallowed_keys.insert(code);
        if state.shell.press_power.is_none() && !mods.ctrl && !mods.logo && !mods.alt {
            match sym {
                Keysym::Left | Keysym::Up | Keysym::ISO_Left_Tab => {
                    state.shell.move_power_selection(true)
                }
                Keysym::Tab => state.shell.move_power_selection(mods.shift),
                Keysym::Right | Keysym::Down => state.shell.move_power_selection(false),
                Keysym::Return | Keysym::KP_Enter | Keysym::space if fresh => {
                    if let Some(i) = state.shell.power_selection {
                        super::actions::activate_power_button(state, i);
                    }
                }
                _ => {}
            }
        }
        return FilterResult::Intercept(());
    }
    if state.overview.open && state.shell.app_menu.is_none() {
        state.swallowed_keys.insert(code);
        match sym {
            Keysym::Menu | Keysym::F10
                if shell::android_mode() && (sym == Keysym::Menu || mods.shift) =>
            {
                state.overview_action(crate::desktop::overview::OverviewHit {
                    index: state.overview.selected,
                    action: crate::desktop::overview::OverviewAction::Options,
                });
                if let Some(menu) = &mut state.shell.app_menu {
                    menu.highlight = true;
                }
            }
            Keysym::Left | Keysym::Right | Keysym::Up | Keysym::Down => {
                let grid = crate::desktop::overview::Overview::grid_layout(
                    state.display.size.w as f32,
                    state.display.size.h as f32,
                );
                let step = if grid && matches!(sym, Keysym::Left | Keysym::Right) {
                    config::design().overview.grid_rows as i32
                } else if matches!(sym, Keysym::Up | Keysym::Down) {
                    state
                        .overview
                        .vertical_step(state.display.size.w as f32, state.display.size.h as f32)
                } else {
                    1
                };
                let sign = if matches!(sym, Keysym::Left | Keysym::Up) {
                    -1
                } else {
                    1
                };
                state
                    .overview
                    .navigate(sign * step, state.shell.reduce_motion);
            }
            Keysym::Home => state.overview.navigate(i32::MIN, state.shell.reduce_motion),
            Keysym::End => state.overview.navigate(i32::MAX, state.shell.reduce_motion),
            Keysym::Return | Keysym::KP_Enter => {
                state.overview_action(crate::desktop::overview::OverviewHit {
                    index: state.overview.selected,
                    action: if shell::android_mode() && state.overview.recent_count().1 == 0 {
                        crate::desktop::overview::OverviewAction::AllApps
                    } else {
                        crate::desktop::overview::OverviewAction::Select
                    },
                })
            }
            Keysym::Delete => state.overview_action(crate::desktop::overview::OverviewHit {
                index: state.overview.selected,
                action: crate::desktop::overview::OverviewAction::Close,
            }),
            _ => {}
        }
        return FilterResult::Intercept(());
    }
    if let Some(menu) = &mut state.shell.app_menu {
        state.swallowed_keys.insert(code);
        let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
        let selected = menu.selected;
        match sym {
            Keysym::Return | Keysym::KP_Enter if menu.highlight => {
                super::app_menu::activate(state, selected);
            }
            Keysym::Return | Keysym::KP_Enter => menu.highlight = true,
            Keysym::Up => menu.navigate(-1, w, h),
            Keysym::Down => menu.navigate(1, w, h),
            Keysym::Left => menu.cycle_wallpapers(-1, w, h),
            Keysym::Right => menu.cycle_wallpapers(1, w, h),
            Keysym::Home => menu.navigate(isize::MIN, w, h),
            Keysym::End => menu.navigate(isize::MAX, w, h),
            _ => {}
        }
        return FilterResult::Intercept(());
    }
    if state.shell.launcher_open {
        state.swallowed_keys.insert(code);
        let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
        let layout = state.shell.result_layout(w, h);
        let cols = layout.columns as isize;
        let page = ((layout.viewport.h / layout.pitch).floor() as isize).max(1) * cols;
        match sym {
            Keysym::Return | Keysym::KP_Enter => {
                activate_result(state, state.shell.selected_result(w, h))
            }
            Keysym::Tab | Keysym::ISO_Left_Tab => state.shell.cycle_scope(mods.shift),
            Keysym::Menu | Keysym::F10 if sym == Keysym::Menu || mods.shift => {
                let slot = state.shell.selected_result(w, h);
                if state.shell.result_app(slot).is_some() {
                    state.shell.select_result(w, h, 0);
                    let rect = layout.rect(slot, state.shell.launcher_scroll());
                    let x = rect.x + rect.w / 2.;
                    let y = rect.y.clamp(layout.viewport.y, layout.viewport.bottom());
                    super::app_menu::open(
                        state,
                        super::target::Control::Launcher(LauncherHit::Tile(slot)),
                        (f64::from(x), f64::from(y)).into(),
                    );
                    if let Some(menu) = &mut state.shell.app_menu {
                        menu.highlight = true;
                    }
                }
            }
            Keysym::BackSpace => state.shell.launcher_backspace(mods.ctrl),
            Keysym::Up => state.shell.select_result(w, h, -cols),
            Keysym::Down => state.shell.select_result(w, h, cols),
            Keysym::Left => state.shell.select_result(w, h, -1),
            Keysym::Right => state.shell.select_result(w, h, 1),
            Keysym::Home => state.shell.select_result(w, h, isize::MIN),
            Keysym::End => state.shell.select_result(w, h, isize::MAX),
            Keysym::Page_Up => state.shell.select_result(w, h, -page),
            Keysym::Page_Down => state.shell.select_result(w, h, page),
            _ if mods.ctrl && raw == Keysym::u => state.shell.clear_launcher_query(),
            _ if !mods.ctrl && !mods.alt && !mods.logo => {
                if let Some(c) = char::from_u32(smithay::input::keyboard::xkb::keysym_to_utf32(sym))
                {
                    state.shell.launcher_push(c);
                }
            }
            _ => {}
        }
        return FilterResult::Intercept(());
    }

    if state.shell.calendar.open {
        state.swallowed_keys.insert(code);
        match sym {
            Keysym::Left if shell::android_mode() => state.shell.calendar.step_day(-1),
            Keysym::Right if shell::android_mode() => state.shell.calendar.step_day(1),
            Keysym::Up if shell::android_mode() => state.shell.calendar.step_day(-7),
            Keysym::Down if shell::android_mode() => state.shell.calendar.step_day(7),
            Keysym::Left | Keysym::Page_Up => state
                .shell
                .calendar
                .navigate(shell::CalendarAction::Previous),
            Keysym::Right | Keysym::Page_Down => {
                state.shell.calendar.navigate(shell::CalendarAction::Next)
            }
            Keysym::Home => state.shell.calendar.navigate(shell::CalendarAction::Today),
            _ => {}
        }
        return FilterResult::Intercept(());
    }
    if let Some(action) = action {
        state.swallowed_keys.insert(code);
        match action {
            config::BindingAction::Home
            | config::BindingAction::Shade
            | config::BindingAction::Launcher
            | config::BindingAction::Overview => unreachable!("navigation handled above"),
            config::BindingAction::Terminal => {
                state
                    .launches
                    .spawn_program(&state.shell.terminal, &state.shell.terminal_app.name);
            }
            config::BindingAction::ToggleTheme => {
                let w = state.display.size.w as f32;
                let rect = shell::topbar_button_rect(w, TopAction::Theme);
                state.toggle_theme(Point::from((
                    rect.x as f64 + rect.w as f64 / 2.0,
                    rect.y as f64 + rect.h as f64 / 2.0,
                )));
            }
            config::BindingAction::CloseWindow => {
                if let Some(w) = state.windows.focused.clone() {
                    state.request_close_window(&w);
                }
            }
        }
        return FilterResult::Intercept(());
    }

    if state.shell.quick_settings_open || state.shell.power_open || state.shell.brightness_open {
        let fresh = state.swallowed_keys.insert(code);
        if state.shell.quick_settings_open
            && shell::android_mode()
            && !mods.ctrl
            && !mods.alt
            && !mods.logo
            && state.swallowed_buttons.is_empty()
            && matches!(state.interaction, Interaction::None)
        {
            shade_key(state, sym, mods.shift, fresh);
        }
        return FilterResult::Intercept(());
    }
    if shell::android_mode()
        && !mods.ctrl
        && !mods.alt
        && !mods.logo
        && matches!(state.interaction, Interaction::None)
        && state.windows.space.elements().next().is_none()
        && state.swallowed_buttons.is_empty()
        && state.forwarded_buttons.is_empty()
        && state.shell.launcher_progress() < 0.001
        && state.shell.quick_settings_progress() < 0.001
        && !state.overview.visible()
    {
        if sym == Keysym::Menu || sym == Keysym::F10 && mods.shift {
            if let super::target::Target::Shell(
                control @ super::target::Control::Home(shell::HomeHit::App(_)),
            ) = super::target::target(state, state.cursor)
            {
                super::app_menu::open(state, control, state.cursor);
            } else {
                state.shell.open_home_menu(state.cursor);
            }
            if let Some(menu) = &mut state.shell.app_menu {
                menu.highlight = true;
            }
            state.swallowed_keys.insert(code);
            return FilterResult::Intercept(());
        }
        if let Some(c) = char::from_u32(smithay::input::keyboard::xkb::keysym_to_utf32(sym))
            .filter(|c| !c.is_control() && !c.is_whitespace())
        {
            let origin = state
                .shell
                .home_search_rect(state.display.size.w as f32, state.display.size.h as f32);
            open_launcher(state, origin);
            state.shell.launcher_push(c);
            state.swallowed_keys.insert(code);
            return FilterResult::Intercept(());
        }
    }
    FilterResult::Forward
}

/// Resolve keyboard focus by action identity. A live reorder keeps its owner.
/// Recheck visibility with pointer picking before dispatching a key press.
fn shade_key(state: &mut State, sym: Keysym, shift: bool, fresh: bool) {
    use super::target::{target, Control, Target};
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    if state.shell.appearance_page
        || state.shell.connection_page.is_some()
        || (state.shell.notifications_open && !shell::shade_split(w))
    {
        return;
    }
    use shell::ShadeTile;
    if sym == Keysym::F2 && fresh {
        state.shell.open_tile_editor(w, h);
        return;
    }
    let d = config::design();
    let actions = &d.android.tiles;
    let count = actions.len() + 1;
    let panel = shell::quick_settings_rect(w, h);
    let at = |i| {
        actions
            .get(i)
            .copied()
            .map_or(ShadeTile::Style, ShadeTile::Control)
    };
    let tile = |i| match at(i) {
        ShadeTile::Control(a) => shell::quick_setting_tile(panel, a).expect("configured tile"),
        ShadeTile::Style => shell::shade_style_button(panel),
    };
    let current = (0..count).find(|&i| Some(at(i)) == state.shell.focus_tile);
    let next = match sym {
        Keysym::Return | Keysym::KP_Enter | Keysym::space if fresh => {
            if let Some(i) = current {
                let r = tile(i);
                let p = (
                    f64::from(r.x + r.w / 2.),
                    f64::from(r.y + r.h / 2. - state.shell.shade_scroll),
                )
                    .into();
                match (at(i), target(state, p)) {
                    (ShadeTile::Control(a), Target::Shell(Control::Quick(hit))) if hit == a => {
                        super::actions::perform_quick_action(state, a)
                    }
                    (ShadeTile::Style, Target::Shell(Control::AppearancePage)) => {
                        state.shell.set_style_page(true, true)
                    }
                    _ => {}
                }
            }
            return;
        }
        _ => {
            let Some(i) = shell::shade_focus(sym, shift, current, count, tile) else {
                return;
            };
            i
        }
    };
    state.shell.focus_tile = Some(at(next));
    let r = tile(next);
    let top = panel.y + shell::controls_header(panel, false);
    let y = r.y - state.shell.shade_scroll;
    // Wrapping to the first switch also reveals the two sliders on short
    // displays. Keep enough scroll to show the switch if they cannot all fit.
    let delta = if next == 0 {
        (r.bottom() - panel.bottom()).max(0.) - state.shell.shade_scroll
    } else if y < top {
        y - top
    } else {
        (y + r.h - panel.bottom()).max(0.)
    };
    state.shell.drag_shade_list(w, h, delta, false);
}
