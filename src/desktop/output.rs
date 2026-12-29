//! A single entry point applies display changes and reflows window policy.
use super::*;
impl State {
    pub fn output_identity_matches(&self, name: &str, properties: &PhysicalProperties) -> bool {
        let current = self.display.handle.physical_properties();
        self.display.handle.name() == name
            && current.size == properties.size
            && current.subpixel == properties.subpixel
            && current.make == properties.make
            && current.model == properties.model
    }

    /// Physical properties are immutable in Smithay: a changed monitor gets a
    /// new wl_output, while returning to the same monitor retains its identity.
    pub fn set_output_identity(&mut self, name: String, properties: PhysicalProperties) {
        if self.output_identity_matches(&name, &properties) {
            return;
        }
        let previous = self.display.handle.clone();
        let next = Output::new(name, properties);
        next.change_current_state(
            previous.current_mode(),
            Some(previous.current_transform()),
            Some(previous.current_scale()),
            Some(previous.current_location()),
        );
        if let Some(mode) = previous.preferred_mode() {
            next.set_preferred(mode);
        }
        let global = next.create_global::<Self>(&self.display_handle);
        self.windows.space.unmap_output(&previous);
        self.windows.space.map_output(&next, (0, 0));
        self.display.handle = next;
        let old_global = std::mem::replace(&mut self._output_global, global);
        self.display_handle
            .disable_global::<Self>(old_global.clone());
        self.retired_output_globals.push(old_global);
        self.windows.space.refresh();
    }

    pub fn set_output_mode(&mut self, mode: Mode) {
        if mode.size.w <= 0 || mode.size.h <= 0 || self.display.handle.current_mode() == Some(mode)
        {
            return;
        }
        crate::input::cancel_swipe(self);
        self.overview.cancel_press(self.shell.reduce_motion);
        if matches!(self.interaction, Interaction::ShadeVolume { .. }) {
            self.finish_interaction(0x110);
        }
        self.shell.clear_departures();
        self.display.size = mode.size.to_logical(1);
        self.display.handle.change_current_state(
            Some(mode),
            Some(Transform::Normal),
            Some(Scale::Integer(1)),
            Some((0, 0).into()),
        );
        self.display.handle.set_preferred(mode);
        self.cursor.x = self
            .cursor
            .x
            .clamp(0.0, f64::from((self.display.size.w - 1).max(0)));
        self.cursor.y = self
            .cursor
            .y
            .clamp(0.0, f64::from((self.display.size.h - 1).max(0)));
        self.reflow_work_area();
    }
    pub fn reflow_work_area(&mut self) {
        if self.interaction.window().is_some() {
            if let Some(button) = self.interaction.button() {
                self.finish_interaction(button);
            }
        }
        self.shell.decoration_controls.clear();
        self.reflow_split();
        self.windows.pending_resize.clear();
        self.windows.pending_mode.clear();
        self.shell.clear_geometry_transitions();
        let windows: Vec<_> = self.windows.props.keys().cloned().collect();
        for window in windows {
            let props = self.window_props(&window);
            let area = if props.fullscreen {
                Some(self.output_rect())
            } else if props.maximized {
                Some(self.window_available_area(&window))
            } else {
                None
            };
            if let Some(area) = area {
                if let Some(top) = window.toplevel() {
                    let from = self.mode_transition_origin(&window);
                    top.with_pending_state(|s| {
                        s.size = Some(area.size);
                        s.bounds = Some(area.size);
                    });
                    let serial = top.send_configure();
                    self.queue_mode_placement(&window, serial, area.loc, from);
                }
                if props.minimized {
                    self.props_mut(&window).minimized_location = Some(area.loc);
                } else if !self.windows.pending_mode.contains_key(&window)
                    && self.windows.space.element_location(&window).is_some()
                {
                    self.windows.space.map_element(window, area.loc, false);
                }
            } else if let Some(location) = self.windows.space.element_location(&window) {
                let constrained = self.reachable_window_location(&window, location);
                self.windows.space.map_element(window, constrained, false);
            }
        }
        self.windows.space.refresh();
        let home = self.windows.space.elements().next().is_none();
        self.shell.reflow_dock(
            self.display.size.w as f32,
            self.display.size.h as f32,
            home,
            self.overview.visible(),
            &crate::input::dock_items(self),
        );
        self.shell.mark_dirty();
    }
}
