//! Gesture, keyboard and mouse entry points share the same shell transitions.
use super::*;
/// Return false on the workspace so applications still receive Back and Escape.
pub(super) fn back(state: &mut State) -> bool {
    if state.shell.cancel_starting() {
        return true;
    }
    if matches!(state.interaction, Interaction::ShadeVolume { .. }) {
        state.finish_interaction(BTN_LEFT);
        state.shell.consume_menu_release = true;
    } else if state.shell.app_menu.is_some() {
        state.shell.close_app_menu();
    } else if state.shell.power_open {
        if state.shell.power_confirm.is_some() {
            state.shell.set_power_confirmation(None);
        } else {
            state.shell.set_power_open(false);
        }
    } else if state.shell.calendar.open {
        state.shell.set_calendar_open(false);
    } else if state.shell.brightness_open {
        state.finish_interaction(BTN_LEFT);
        state.shell.set_brightness_open(false);
    } else if state.overview.open {
        if !state.overview.cancel_split_choice() {
            state.overview.close(state.shell.reduce_motion);
        }
    } else if state.shell.launcher_open {
        if state.shell.launcher_query.is_empty() && state.shell.grid_visible() {
            close_launcher(state);
        } else {
            state.shell.clear_launcher_query();
        }
    } else if state.shell.editing_tiles() {
        state.shell.tile_editor_key(Keysym::Escape, false, false);
    } else if state.shell.quick_settings_open {
        if state.shell.notifications_open
            || state.shell.connection_page.is_some()
            || state.shell.appearance_page
        {
            shade_root(state);
        } else {
            state.shell.set_quick_settings_open(false);
        }
    } else {
        return false;
    }
    state.shell.cancel_presses();
    true
}

pub(super) fn shade_root(state: &mut State) {
    state.shell.connection_page = None;
    state.shell.notifications_open = false;
    state
        .shell
        .set_style_page(false, state.shell.quick_settings_open);
}

pub(super) fn perform(state: &mut State, action: shell::NavAction) {
    match action {
        shell::NavAction::Home => show_home(state),
        shell::NavAction::Launcher => {
            state.overview.close(state.shell.reduce_motion);
            state.shell.set_quick_settings_open(false);
            let origin =
                shell::navigation_rect(state.display.size.w as f32, state.display.size.h as f32);
            open_launcher(state, origin);
        }
        shell::NavAction::Overview => {
            if state.overview.open {
                state.overview.close(state.shell.reduce_motion);
            } else {
                state.open_overview();
            }
        }
        shell::NavAction::Shade => open_shade(state, !state.shell.quick_settings_open),
    }
}
pub(crate) fn open_shade(state: &mut State, open: bool) {
    state.overview.close(state.shell.reduce_motion);
    close_launcher(state);
    state.shell.close_app_menu();
    state.shell.set_calendar_open(false);
    state.shell.set_power_open(false);
    state.shell.set_brightness_open(false);
    if open {
        super::prepare_shell_overlay(state);
        shade_root(state);
    }
    state.shell.set_quick_settings_open(open);
}

pub(super) fn connect(state: &mut State, index: usize) {
    if state.shell.connection_page == Some(QuickAction::Sound) {
        if state.services.audio.select(index, &mut state.shell.sound) {
            state.shell.invalidate_sound_page();
        }
        return;
    }
    if state.shell.connection_page == Some(QuickAction::Wifi) {
        if let Some(network) = state.services.status.networks.get(index) {
            state
                .services
                .request(crate::system::Action::Connect(network.ssid.clone()));
        }
    } else if let Some(device) = state.services.status.devices.get(index) {
        state
            .services
            .request(crate::system::Action::BluetoothDevice(
                device.path.clone(),
                !device.connected,
            ));
    }
    state.shell.set_system_status(state.services.status.clone());
}
pub(super) fn connection_settings(state: &mut State) {
    if state.shell.connection_page == Some(QuickAction::Sound) {
        state.shell.set_quick_settings_open(false);
        super::home::open_settings_page(state, "sound", None);
        return;
    }
    let wifi = state.shell.connection_page == Some(QuickAction::Wifi);
    let program = if wifi {
        "nm-connection-editor"
    } else {
        "blueman-manager"
    };
    let available = program_available(program);
    state.shell.set_quick_settings_open(false);
    if available {
        state.launches.spawn_program(
            &[program.into()],
            if wifi {
                "Wi-Fi settings"
            } else {
                "Bluetooth settings"
            },
        );
    } else if wifi && program_available("nmtui") {
        let entry = config::AppEntry {
            name: "Network connections".into(),
            exec: "nmtui connect".into(),
            icon: "wifi".into(),
            terminal: true,
            actions: Default::default(),
            search_terms: Default::default(),
            desktop_id: None,
            desktop_file: None,
        };
        state.launches.spawn_program(
            &entry.command_in_terminal(&state.shell.terminal),
            &entry.name,
        );
    } else {
        state.services.status.error = Some(
            if wifi {
                "Install nm-connection-editor or nmtui to manage Wi-Fi connections"
            } else {
                "Bluetooth pairing needs blueman-manager"
            }
            .into(),
        );
        state.shell.set_system_status(state.services.status.clone());
        state.shell.set_quick_settings_open(true);
    }
}

fn program_available(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

pub(super) fn status_action(state: &mut State, action: shell::StatusAction) {
    match action {
        shell::StatusAction::Focus => {
            if state.shell.home.timer.engaged() {
                state.focus_action(shell::FocusAction::Toggle);
            }
        }
        shell::StatusAction::Clock => {
            super::prepare_shell_overlay(state);
            state.overview.close(state.shell.reduce_motion);
            close_launcher(state);
            super::actions::perform_top_action(state, TopAction::Clock);
        }
        shell::StatusAction::Notifications => {
            let open = !(state.shell.quick_settings_open && state.shell.notifications_open);
            open_shade(state, open);
            state.shell.notifications_open = open;
        }
        shell::StatusAction::Wifi | shell::StatusAction::Bluetooth => {
            open_shade(state, true);
            state.shell.connection_page = Some(if action == shell::StatusAction::Wifi {
                QuickAction::Wifi
            } else {
                QuickAction::Bluetooth
            });
        }
        shell::StatusAction::Shade => {
            let open = !state.shell.quick_settings_open
                || state.shell.notifications_open
                || state.shell.connection_page.is_some()
                || state.shell.appearance_page;
            open_shade(state, open);
        }
    }
}

/// A Back button has no physical key release. Dispatch a paired Escape to
/// the focused client only after the shell has declined the action.
pub(super) fn system(state: &mut State, key: shell::SystemKey, time: u32) {
    match key {
        shell::SystemKey::Home => perform(state, shell::NavAction::Home),
        shell::SystemKey::Recents => perform(state, shell::NavAction::Overview),
        shell::SystemKey::Back => {
            if back(state) {
                return;
            }
            let keyboard = state.keyboard.clone();
            let escape = smithay::input::keyboard::Keycode::from(9u32);
            let mods = keyboard.modifier_state();
            if keyboard.current_focus().is_none()
                || keyboard.pressed_keys().contains(&escape)
                || mods.ctrl
                || mods.alt
                || mods.logo
                || mods.shift
            {
                return;
            }
            for event in [KeyState::Pressed, KeyState::Released] {
                let serial = state.next_serial();
                keyboard.input::<(), _>(state, escape, event, serial, time, |_, _, _| {
                    FilterResult::Forward
                });
            }
        }
    }
}
