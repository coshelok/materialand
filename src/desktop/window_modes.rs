//! Window modes.
use super::*;

impl State {
    pub fn expand_window(&mut self, window: &Window) {
        if !self.window_props(window).fullscreen {
            self.set_maximized(window, true);
        }
    }

    pub fn restore_or_minimize(&mut self, window: &Window) {
        let props = self.window_props(window);
        if props.fullscreen {
            self.set_fullscreen(window, false);
        } else if self.split_member(window) {
            self.end_split();
        } else if props.maximized {
            self.set_maximized(window, false);
        } else {
            self.minimize_window(window);
        }
    }

    pub(super) fn set_maximized(&mut self, window: &Window, maximized: bool) {
        self.props_mut(window).tablet_managed = false;
        let design = crate::config::design();
        use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State as XdgState;

        let from = self.mode_transition_origin(window);
        self.end_split_if_contains(window);
        let props = self.window_props(window);
        if props.maximized == maximized && (!maximized || !props.fullscreen) {
            return;
        }
        let area = self.window_available_area(window);

        if maximized {
            let normal = props
                .saved
                .unwrap_or_else(|| self.normal_restore_geometry(window));
            {
                let p = self.props_mut(window);
                p.maximized = true;
                p.fullscreen = false;
                p.saved = Some(normal);
                p.restore_maximized = false;
            }
            if let Some(t) = window.toplevel() {
                t.with_pending_state(|s| {
                    s.states.set(XdgState::Maximized);
                    s.states.unset(XdgState::Fullscreen);
                    s.size = Some((area.size.w, area.size.h).into());
                });
                let serial = t.send_configure();
                self.queue_mode_placement(window, serial, area.loc, from);
            }
            self.place_mapped_window(window, area.loc);
        } else {
            if props.fullscreen {
                return;
            }
            let restore = props.saved.unwrap_or_else(|| {
                Rectangle::new(
                    (0, 0).into(),
                    (design.window.width as i32, design.window.height as i32).into(),
                )
            });
            {
                let p = self.props_mut(window);
                p.maximized = false;
                p.saved = None;
                p.restore_maximized = false;
            }
            if let Some(t) = window.toplevel() {
                t.with_pending_state(|s| {
                    s.states.unset(XdgState::Maximized);
                    s.states.unset(XdgState::Fullscreen);
                    s.size = Some((restore.size.w, restore.size.h).into());
                });
                let serial = t.send_configure();
                self.queue_mode_placement(window, serial, restore.loc, from);
            }
            self.place_mapped_window(window, restore.loc);
        }
        self.reconcile_window_placement(window);
        self.windows.space.refresh();
    }

    pub(super) fn set_fullscreen(&mut self, window: &Window, fullscreen: bool) {
        self.props_mut(window).tablet_managed = false;
        let design = crate::config::design();
        use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State as XdgState;

        let from = self.mode_transition_origin(window);
        self.end_split_if_contains(window);
        let props = self.window_props(window);
        if props.fullscreen == fullscreen {
            return;
        }
        let output = self.output_rect();

        if fullscreen {
            self.shell.set_calendar_open(false);
            self.shell.close_app_menu();
            self.shell.brightness_open = false;
            self.shell.set_brightness_open(false);
            self.shell.set_quick_settings_open(false);
            self.shell.launcher_open = false;
            self.shell.set_launcher_open(false);
            let normal = props
                .saved
                .unwrap_or_else(|| self.normal_restore_geometry(window));
            {
                let p = self.props_mut(window);
                p.restore_maximized = props.maximized || props.restore_maximized;
                p.saved = Some(normal);
                p.fullscreen = true;
                p.maximized = false;
            }
            if let Some(t) = window.toplevel() {
                t.with_pending_state(|s| {
                    s.states.set(XdgState::Fullscreen);
                    s.states.unset(XdgState::Maximized);
                    s.size = Some((output.size.w, output.size.h).into());
                });
                let serial = t.send_configure();
                self.queue_mode_placement(window, serial, output.loc, from);
            }
            self.place_mapped_window(window, output.loc);
        } else if props.restore_maximized {
            let normal = props.saved.unwrap_or_else(|| {
                Rectangle::new(
                    (0, 0).into(),
                    (design.window.width as i32, design.window.height as i32).into(),
                )
            });
            let area = self.window_available_area(window);
            {
                let p = self.props_mut(window);
                p.fullscreen = false;
                p.maximized = true;
                p.restore_maximized = false;
                p.saved = Some(normal);
            }
            if let Some(t) = window.toplevel() {
                t.with_pending_state(|s| {
                    s.states.unset(XdgState::Fullscreen);
                    s.states.set(XdgState::Maximized);
                    s.size = Some((area.size.w, area.size.h).into());
                });
                let serial = t.send_configure();
                self.queue_mode_placement(window, serial, area.loc, from);
            }
            self.place_mapped_window(window, area.loc);
        } else {
            let restore = props.saved.unwrap_or_else(|| {
                Rectangle::new(
                    (0, 0).into(),
                    (design.window.width as i32, design.window.height as i32).into(),
                )
            });
            {
                let p = self.props_mut(window);
                p.fullscreen = false;
                p.maximized = false;
                p.restore_maximized = false;
                p.saved = None;
            }
            if let Some(t) = window.toplevel() {
                t.with_pending_state(|s| {
                    s.states.unset(XdgState::Fullscreen);
                    s.states.unset(XdgState::Maximized);
                    s.size = Some((restore.size.w, restore.size.h).into());
                });
                let serial = t.send_configure();
                self.queue_mode_placement(window, serial, restore.loc, from);
            }
            self.place_mapped_window(window, restore.loc);
        }
        self.reconcile_window_placement(window);
        self.windows.space.refresh();
    }

    pub(super) fn set_minimized(&mut self, window: &Window, minimized: bool) {
        self.shell.dock_items.take();
        use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State as XdgState;

        self.end_split_if_contains(window);
        let props = self.window_props(window);
        if props.minimized == minimized {
            return;
        }
        if minimized {
            if self.interaction.window() == Some(window) {
                if let Some(button) = self.interaction.button() {
                    self.finish_interaction(button);
                }
            }
            self.windows.pending_resize.remove(window);
            self.shell.decoration_controls.remove(window);
        }
        let from_card = !minimized && self.capture_restored_card(window);
        let loc = if minimized {
            self.windows
                .space
                .element_location(window)
                .or(props.minimized_location)
                .unwrap_or_else(|| self.next_location())
        } else {
            props
                .minimized_location
                .or_else(|| self.windows.space.element_location(window))
                .unwrap_or_else(|| self.next_location())
        };

        if let Some(t) = window.toplevel() {
            t.with_pending_state(|s| {
                if minimized {
                    s.states.set(XdgState::Suspended);
                } else {
                    s.states.unset(XdgState::Suspended);
                }
            });
            t.send_configure();
        }
        {
            let p = self.props_mut(window);
            p.minimized = minimized;
            p.minimized_location = if minimized { Some(loc) } else { None };
        }

        if minimized {
            if let (Some(geometry), Some(frame)) = (
                self.windows.space.element_geometry(window),
                self.window_frame_rect(window),
            ) {
                let items = crate::input::dock_items(self);
                let index = items
                    .iter()
                    .position(|item| {
                        matches!(item,
                    crate::shell::DockItem::Focus { window: candidate, .. } if candidate == window)
                    })
                    .unwrap_or(0);
                let icon = self.shell.return_destination(
                    self.display.size.w as f32,
                    self.display.size.h as f32,
                    &items,
                    index,
                    self.windows.space.elements().nth(1).is_none() && !self.overview.open,
                );
                self.shell
                    .minimize_presentation(window, geometry, frame, icon);
            }
            self.windows.space.unmap_elem(window);
            if self.windows.focused.as_ref() == Some(window) {
                // Keep `focused` intact until `focus_window` deactivates the old
                // live surface; clearing it first skips the XDG configure.
                let next = self.windows.space.elements().last().cloned();
                let serial = self.next_serial();
                self.focus_window(next, serial);
            }
        } else {
            self.windows.space.map_element(window.clone(), loc, false);
            let app_id = self.window_meta(window).app_id;
            self.shell.on_window_mapped(window, &app_id);
            if from_card {
                // Recents is already transforming this live surface.
                self.shell.cancel_window_open(window);
            }
            let serial = self.next_serial();
            self.windows.space.raise_element(window, false);
            self.focus_window(Some(window.clone()), serial);
        }
        self.reconcile_window_placement(window);
        self.windows.space.refresh();
    }

    pub fn restore_window(&mut self, window: &Window, _serial: Serial) {
        self.set_minimized(window, false);
    }

    pub fn toggle_maximize(&mut self, window: &Window) {
        let maximized = self.window_props(window).maximized;
        self.set_maximized(window, !maximized);
    }

    pub fn minimize_window(&mut self, window: &Window) {
        self.set_minimized(window, true);
    }
}
