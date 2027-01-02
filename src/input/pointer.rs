//! Pointer delivery: global origins, implicit grabs, matched presses/releases.
use super::target::{target, Target};
use super::*;
use crate::desktop::{hit_test::WindowHit, resize::ResizePlacement};

pub fn on_pointer_motion_relative(state: &mut State, dx: f64, dy: f64, time: u32) {
    on_pointer_motion(
        state,
        (state.cursor.x + dx, state.cursor.y + dy).into(),
        time,
    );
}
pub fn on_pointer_motion(state: &mut State, location: Point<f64, Logical>, time: u32) {
    let location = Point::from((
        location
            .x
            .clamp(0.0, f64::from((state.display.size.w - 1).max(0))),
        location
            .y
            .clamp(0.0, f64::from((state.display.size.h - 1).max(0))),
    ));
    state.cursor = location;
    if state.shell.editing_tiles() {
        state.shell.tile_editor_motion(location);
        return;
    }
    if state.shell.editing_widgets() {
        state.shell.widget_motion(location);
        return;
    }
    if let Some(switcher) = &mut state.switcher {
        switcher.hover = switcher.hit(state.display.size, location);
        return;
    }
    if state.shell.launcher_open && state.shell.press_search == Some(LauncherHit::Alphabet) {
        let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
        let local = state
            .shell
            .launcher_placement(w, h, state.shell.launcher_progress())
            .unmap(location);
        state.shell.follow_alphabet(w, h, local);
        return;
    }
    if super::gestures::direct::motion(state, time) {
        return;
    }
    super::decorations::update_hover(state);
    if super::shortcut_drag::motion(state, location) {
        return;
    }
    if state.overview.open
        && (state.overview.pressed.is_some() || state.overview.background_pressed)
    {
        state.overview.drag_pointer(
            state.display.size.w as f32,
            state.display.size.h as f32,
            location,
            time,
        );
        return;
    }
    let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
    state
        .shell
        .set_hover_top(if state.shell.launcher_open || shell::tablet_mode() {
            None
        } else {
            shell::topbar_hit(w, location)
        });
    state.shell.set_hover_dock(
        if state.shell.launcher_open || (state.has_fullscreen_window() && !state.overview.open) {
            None
        } else {
            state.shell.dock_hit(w, h, dock_item_count(state), location)
        },
    );
    state.shell.set_hover_power(if state.shell.power_open {
        state.shell.power_hit(
            w,
            h,
            state
                .shell
                .power_placement(w, h, state.shell.power_progress())
                .unmap(location),
        )
    } else {
        None
    });
    match state.interaction.clone() {
        Interaction::Move { .. } => {
            state.drag_window(location);
            return;
        }
        Interaction::Resize {
            button: _,
            window,
            edges,
            start_pointer,
            start_geometry,
        } => {
            let delta = (location - start_pointer).to_i32_round();
            let (_, size) = compute_resize(start_geometry, edges, delta.x, delta.y);
            let requested = state.constrained_size(&window, size.into());
            if state
                .windows
                .pending_resize
                .get(&window)
                .is_none_or(|p| p.requested != requested)
            {
                if let Some(toplevel) = window.toplevel() {
                    toplevel.with_pending_state(|pending| pending.size = Some(requested));
                    toplevel.send_configure();
                    state.windows.pending_resize.insert(
                        window,
                        ResizePlacement {
                            requested,
                            original: start_geometry,
                            edges,
                        },
                    );
                }
            }
            return;
        }
        Interaction::ShadeVolume { mute, .. } => {
            if mute.is_none() && state.shell.volume_preview.is_some() {
                state.shell.volume_preview =
                    Some(shell::shade_volume_value(w, h, location.x as f32));
            }
            return;
        }
        Interaction::ShadeBrightness => {
            let local = state
                .shell
                .quick_settings_placement(w, h, state.shell.quick_settings_progress())
                .unmap(location);
            state.brightness = shell::shade_brightness_value(w, h, local.x as f32);
            return;
        }
        Interaction::Brightness => {
            if let Some(value) = shell::brightness_hit(
                w,
                state
                    .shell
                    .brightness_placement(w, state.shell.brightness_progress())
                    .unmap(location),
            ) {
                state.brightness = value;
            }
            return;
        }
        Interaction::SplitDivider => {
            state.move_split_divider(location.x as f32);
            return;
        }
        Interaction::None => {}
    }
    refresh_focus(state, time);
}
pub(super) fn refresh_focus(state: &mut State, time: u32) {
    let selected = target(state, state.cursor);
    if shell::android_mode() {
        let home = matches!(
            selected,
            Target::Desktop | Target::Shell(super::target::Control::Home(_))
        );
        state
            .shell
            .hover_page_indicator(home.then_some(state.cursor));
    }
    if let Some(menu) = &mut state.shell.app_menu {
        if shell::android_mode() {
            if let Target::Shell(super::target::Control::AppMenu(row)) = selected {
                menu.selected = row;
                menu.highlight = true;
            } else {
                menu.highlight = false;
            }
        }
    }
    state.shell.hover_tile = match selected {
        Target::Shell(
            super::target::Control::Quick(a) | super::target::Control::ConnectionPage(a),
        ) => Some(shell::ShadeTile::Control(a)),
        Target::Shell(super::target::Control::AppearancePage) => Some(shell::ShadeTile::Style),
        _ => None,
    };
    let focus = match selected {
        Target::Window(WindowHit::Client {
            surface, origin, ..
        }) => Some((surface, origin)),
        _ => None,
    };
    let event = MotionEvent {
        location: state.cursor,
        serial: state.next_serial(),
        time,
    };
    let pointer = state.pointer.clone();
    pointer.motion(state, focus, &event);
    pointer.frame(state);
}
pub fn on_pointer_button<B: InputBackend, E: PointerButtonEvent<B>>(state: &mut State, event: &E) {
    pointer_button(
        state,
        event.button_code(),
        event.state() == ButtonState::Pressed,
        event.time_msec(),
    );
}

fn release_volume(state: &mut State) {
    use crate::system::audio::Adjustment;
    let Interaction::ShadeVolume { sink, mute } = &state.interaction else {
        return;
    };
    if !shell::android_mode()
        || !state.shell.quick_settings_open
        || state.shell.connection_page.is_some()
        || state.shell.appearance_page
        || (state.shell.notifications_open && !shell::shade_split(state.display.size.w as f32))
        || state.shell.power_open
        || state.shell.calendar.open
    {
        return;
    }
    let change = if let Some(value) = *mute {
        if !matches!(
            target(state, state.cursor),
            Target::Shell(super::target::Control::Volume(shell::LevelHit::Mute))
        ) {
            return;
        }
        Adjustment::Mute(value)
    } else if let Some(value) = state.shell.volume_preview {
        Adjustment::Level(value)
    } else {
        return;
    };
    if state
        .services
        .audio
        .adjust(sink, change, &mut state.shell.sound)
    {
        state.shell.invalidate_sound_page();
    }
}

pub(crate) fn pointer_button(state: &mut State, button: u32, pressed: bool, time: u32) {
    if pressed && state.shell.starting_app() && !state.pointer.is_grabbed() {
        if state.available_area().to_f64().contains(state.cursor) && state.shell.cancel_starting() {
            // Dismiss on tap without launching an obscured shortcut underneath.
            state.super_tap.cancel();
            state.swallowed_buttons.insert(button);
            state.shell.consume_menu_release |= button == BTN_LEFT;
            return;
        }
        // Keep the system keys in the app row until the release.
        let size = state.display.size;
        if state
            .shell
            .system_key(size.w as f32, size.h as f32, state.cursor)
            .is_none()
        {
            state.shell.dismiss_starting();
        }
    }
    if (state.shell.editing_widgets() || state.shell.editing_tiles())
        && !state.forwarded_buttons.contains(&button)
    {
        if pressed {
            state.swallowed_buttons.insert(button);
            state.super_tap.cancel();
        } else if !state.swallowed_buttons.remove(&button) {
            return;
        }
        if button == BTN_LEFT {
            state.shell.consume_menu_release = false;
            if state.shell.editing_tiles() {
                let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
                let key = state.shell.system_key(w, h, state.cursor);
                if pressed {
                    if let Some(key) = key {
                        state.shell.press_system_key(w, h, key);
                        return;
                    }
                } else if let Some(start) = state.shell.navigation_pressed {
                    state.shell.release_system_key();
                    if key == Some(start) {
                        super::navigation::system(state, start, time);
                    }
                    return;
                }
                if let Some(edits) = state.shell.tile_editor_button(state.cursor, pressed) {
                    state.apply_tile_edits(edits);
                }
            } else {
                state.shell.widget_button(state.cursor, pressed);
                state.shell.consume_menu_release = pressed && !state.shell.editing_widgets();
            }
        }
        return;
    }
    if super::switcher::button(state, button, pressed) {
        if state.switcher.is_none() && !pressed {
            refresh_focus(state, time);
        }
        return;
    }
    if pressed {
        state.super_tap.cancel();
        super::stop_touchpad_scroll(state);
        super::cancel_swipe(state);
    }
    if !pressed {
        if button == BTN_LEFT {
            release_volume(state);
        }
        state.finish_interaction(button);
        state.last_interactive_press = None;
        if state.swallowed_buttons.remove(&button) {
            if button == BTN_LEFT {
                if !super::gestures::direct::end(state, time) {
                    state.overview.release_timestamp(time);
                    finish_compositor_press(state, state.cursor);
                }
                refresh_focus(state, time);
            }
            return;
        }
        if !state.forwarded_buttons.remove(&button) {
            return;
        }
        let event = ButtonEvent {
            serial: state.next_serial(),
            time,
            button,
            state: ButtonState::Released,
        };
        let pointer = state.pointer.clone();
        pointer.button(state, &event);
        pointer.frame(state);
        if let Some(surface) = pointer.current_focus() {
            state.record_activation_input(event.serial, &surface);
        }
        refresh_focus(state, time);
        return;
    }
    if !matches!(state.interaction, Interaction::None) {
        state.shell.decoration_controls.cancel_title();
        state.swallowed_buttons.insert(button);
        return;
    }
    // An active client grab owns additional button presses as well as motion.
    if state.pointer.is_grabbed() {
        state.shell.decoration_controls.cancel_title();
        state.forwarded_buttons.insert(button);
        let event = ButtonEvent {
            serial: state.next_serial(),
            time,
            button,
            state: ButtonState::Pressed,
        };
        let pointer = state.pointer.clone();
        pointer.button(state, &event);
        pointer.frame(state);
        if let Some(surface) = pointer.current_focus() {
            state.record_activation_input(event.serial, &surface);
        }
        return;
    }
    if super::gestures::direct::begin(state, button, time) {
        return;
    }
    const BTN_SIDE: u32 = 0x113;
    const BTN_BACK: u32 = 0x116;
    if matches!(button, BTN_SIDE | BTN_BACK) && super::navigation::back(state) {
        state.swallowed_buttons.insert(button);
        refresh_focus(state, time);
        return;
    }
    if let Some(menu) = &state.shell.app_menu {
        let rect = menu
            .layout(state.display.size.w as f32, state.display.size.h as f32)
            .rect;
        if !rect.contains(state.shell.app_menu_point(
            state.display.size.w as f32,
            state.display.size.h as f32,
            state.cursor,
        )) {
            state.shell.close_app_menu();
            state.shell.consume_menu_release = button == BTN_LEFT;
            state.swallowed_buttons.insert(button);
            return;
        }
    }
    if state.shell.quick_settings_open
        && !state.shell.calendar.open
        && !state.shell.power_open
        && !state.shell.brightness_open
    {
        let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
        if !(state.shell.shade_visible_contains(w, h, state.cursor)
            || state
                .shell
                .statusbar_visible(state.has_fullscreen_window(), state.overview.visible())
                && shell::statusbar_hit(w, state.cursor).is_some())
        {
            state.shell.set_quick_settings_open(false);
            state.shell.consume_menu_release = button == BTN_LEFT;
            state.swallowed_buttons.insert(button);
            return;
        }
    }
    if shell::tablet_mode() && state.shell.power_open {
        let (w, h) = (state.display.size.w as f32, state.display.size.h as f32);
        let local = state
            .shell
            .power_placement(w, h, state.shell.power_progress())
            .unmap(state.cursor);
        if !shell::power_menu_rect(w, h).contains(local) {
            state.shell.set_power_open(false);
            state.shell.consume_menu_release = button == BTN_LEFT;
            state.swallowed_buttons.insert(button);
            return;
        }
    }
    super::target::dismiss_outside(state, state.cursor);
    let serial = state.next_serial();
    state.last_interactive_press = None;
    let target = target(state, state.cursor);
    let title = match &target {
        Target::Window(WindowHit::Decoration {
            window,
            hit: DecorHit::Move,
            ..
        }) if button == BTN_LEFT => Some(window),
        _ => None,
    };
    let double =
        state
            .shell
            .decoration_controls
            .title_press(title, time, (state.cursor.x, state.cursor.y));
    match target {
        Target::Window(WindowHit::Client {
            window,
            surface,
            origin,
        }) => {
            state.windows.space.raise_element(&window, false);
            state.focus_window(Some(window.clone()), serial);
            state.last_interactive_press = Some((serial, window));
            state.record_activation_input(serial, &surface);
            state.forwarded_buttons.insert(button);
            let pointer = state.pointer.clone();
            pointer.motion(
                state,
                Some((surface, origin)),
                &MotionEvent {
                    location: state.cursor,
                    serial,
                    time,
                },
            );
            pointer.button(
                state,
                &ButtonEvent {
                    serial,
                    time,
                    button,
                    state: ButtonState::Pressed,
                },
            );
            pointer.frame(state);
        }
        Target::Window(WindowHit::Opening(window)) => {
            // Consume this click while finishing the transform; it must not
            // activate a control at the window's not-yet-visible final position.
            state.swallowed_buttons.insert(button);
            state.shell.cancel_window_open(&window);
        }
        Target::Window(WindowHit::Decoration {
            window,
            geometry,
            hit,
        }) => {
            state.swallowed_buttons.insert(button);
            if button != BTN_LEFT {
                return;
            }
            state.windows.space.raise_element(&window, false);
            state.focus_window(Some(window.clone()), serial);
            if let Some(control) = shell::DecorButton::from_hit(hit) {
                state.shell.decoration_controls.begin(window, control);
                return;
            }
            match hit {
                DecorHit::Move if double => state.toggle_maximize(&window),
                DecorHit::Move => state.begin_move(window, BTN_LEFT),
                DecorHit::Resize(edges) => {
                    state.begin_resize(window, edges, geometry, BTN_LEFT);
                }
                DecorHit::None | DecorHit::Close | DecorHit::Minimize | DecorHit::Maximize => {}
            }
        }
        Target::Shell(control) => {
            state.swallowed_buttons.insert(button);
            if button == BTN_LEFT {
                super::target::press(state, control, state.cursor);
                if state.overview.open {
                    state.overview.press_timestamp(time);
                }
            } else if button == 0x111 {
                if matches!(control, super::target::Control::SplitDivider) {
                    state.end_split();
                    return;
                }
                super::app_menu::open(state, control, state.cursor);
            }
        }
        Target::Desktop => {
            state.swallowed_buttons.insert(button);
            if button == BTN_LEFT {
                state.focus_window(None, serial);
            } else if button == 0x111
                && shell::android_mode()
                && state.windows.space.elements().next().is_none()
                && !state.overview.open
            {
                super::navigation::open_shade(state, true);
                state.shell.set_style_page(true, false);
            }
        }
    }
}
