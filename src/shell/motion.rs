//! Motion.
use super::*;

impl Shell {
    /// During a drag, the pointer owns progress; idle ticks must not move it.
    pub fn drag_launcher(&mut self, progress: f32) {
        self.launcher.snap(progress);
    }
    /// Fade Home and the dock under the Android cards, leaving the wallpaper.
    pub fn shade_background_visibility(&self) -> f32 {
        if android_mode() {
            1. - crate::motion::smooth_opacity(self.quick_settings_progress() * 1.5)
        } else {
            1.
        }
    }
    pub fn drag_shade(&mut self, progress: f32) {
        self.quick_settings.snap(progress);
    }
    pub fn release_launcher_drag(&mut self, open: bool, velocity: f32) {
        self.launcher_open = open;
        self.set_launcher_open(open);
        if !self.reduce_motion {
            self.launcher.set_velocity(velocity);
        }
    }
    pub fn release_shade_drag(&mut self, open: bool, velocity: f32) {
        self.set_quick_settings_open(open);
        if !self.reduce_motion {
            self.quick_settings.set_velocity(velocity);
        }
    }

    pub fn launcher_progress(&self) -> f32 {
        self.launcher.value()
    }

    pub fn brightness_progress(&self) -> f32 {
        self.brightness.value()
    }

    pub fn set_launcher_open(&mut self, open: bool) {
        retarget_panel(&mut self.launcher, open);
        if self.reduce_motion {
            self.launcher.snap(if open { 1.0 } else { 0.0 });
        }
        if !open {
            // Stop input now but preserve the exact rows under the closing
            // animation. Switching to the grid here flashes unrelated apps.
            self.cancel_result_press();
            self.launcher_scroll_target = self.launcher_scroll();
            self.launcher_scroll.snap(self.launcher_scroll_target);
            self.finish_closed_launcher();
        }
    }

    fn finish_closed_launcher(&mut self) {
        if !self.launcher_open
            && self.launcher_progress() == 0.
            && (self.search_source.is_some()
                || !self.launcher_query.is_empty()
                || self.search_scope != Scope::All
                || self.launcher_selection.is_some()
                || self.launcher_scroll_target != 0.)
        {
            self.clear_launcher_query();
            self.search_source = None;
            self.search_windows.clear();
        }
    }

    pub fn set_launcher_origin(&mut self, rect: RectF) {
        self.launcher_origin = Some(rect);
    }

    pub fn set_brightness_open(&mut self, open: bool) {
        self.brightness_open = open;
        self.brightness.set_target(if open { 1.0 } else { 0.0 });
        if self.reduce_motion {
            self.brightness.snap(if open { 1.0 } else { 0.0 });
        }
    }

    pub fn quick_settings_progress(&self) -> f32 {
        self.quick_settings.value()
    }

    pub fn set_quick_settings_open(&mut self, open: bool) {
        self.quick_settings_open = open;
        if !open {
            self.volume_preview = None;
        }
        retarget_panel(&mut self.quick_settings, open);
        if self.reduce_motion {
            self.quick_settings.snap(if open { 1.0 } else { 0.0 });
        }
    }

    pub fn set_qs_origin(&mut self, rect: RectF) {
        self.qs_origin = Some(rect);
    }

    pub fn power_progress(&self) -> f32 {
        self.power.value()
    }

    pub fn set_power_open(&mut self, open: bool) {
        if open {
            self.set_power_confirmation(None);
            self.power_page.snap(1.);
        }
        self.power_open = open;
        retarget_panel(&mut self.power, open);
        if self.reduce_motion {
            self.power.snap(if open { 1.0 } else { 0.0 });
        }
    }

    pub fn night_light_progress(&self) -> f32 {
        self.night_light.value()
    }

    pub fn toggle_night_light(&mut self) {
        self.night_light_on = !self.night_light_on;
        let target = if self.night_light_on { 1.0 } else { 0.0 };
        self.night_light.set_target(target);
        let switch = &mut self.switches[quick_action_index(QuickAction::NightLight)];
        switch.set_target(target);
        if self.reduce_motion {
            self.night_light.snap(target);
            switch.snap(target);
        }
    }

    pub fn set_slider_active(&mut self, active: bool) {
        let target = if active { 1.0 } else { 0.0 };
        self.slider.set_target(target);
        if self.reduce_motion {
            self.slider.snap(target);
        }
    }

    pub fn set_reduce_motion(&mut self, enabled: bool) {
        self.reduce_motion = enabled;
        // The tile's own switch must follow the setting, not just the springs.
        let switch = &mut self.switches[quick_action_index(QuickAction::ReduceMotion)];
        switch.set_target(if enabled { 1.0 } else { 0.0 });
        if enabled {
            self.window_geometry.clear();
            self.dock_motion.snap();
            self.home_visibility.finish();
            self.taskbar_surface.finish();
            self.home.snap();
            self.calendar.animation.finish();
            self.launcher_scroll.snap(self.launcher_scroll_target);
            self.shade_scroll_motion.snap(self.shade_scroll_target);
            self.shade_scroll = self.shade_scroll_target;
            self.notice_scroll.snap(self.notice_scroll_target);
            self.launcher
                .snap(if self.launcher_open { 1.0 } else { 0.0 });
            self.finish_closed_launcher();
            self.brightness
                .snap(if self.brightness_open { 1.0 } else { 0.0 });
            self.quick_settings
                .snap(if self.quick_settings_open { 1.0 } else { 0.0 });
            self.power_page.finish();
            self.power.snap(if self.power_open { 1.0 } else { 0.0 });
            self.night_light
                .snap(if self.night_light_on { 1.0 } else { 0.0 });
            self.slider.finish();
            for s in self.switches.iter_mut() {
                s.finish();
            }
            self.window_in.clear();
            self.window_out.clear();
            self.launch_origins = Default::default();
            self.press.retain(|_, press| {
                press.scale.finish();
                press.ripple = None;
                press.pressed
            });
        }
    }

    pub fn tick(&mut self, dt: f32) -> bool {
        let mut active = self.dock_motion.tick(dt);
        self.window_geometry.retain(|_, motion| {
            let moving = motion.step(dt);
            active |= moving;
            moving
        });
        active |= self.home_visibility.step(dt);
        active |= self.taskbar_surface.step(dt);
        active |= self.shade_scroll_motion.step(dt);
        active |= self.notice_scroll.step(dt);
        self.shade_scroll = self.shade_scroll_motion.value().max(0.0);
        active |= self.home.tick(dt);
        active |= self.calendar.animation.step(dt);
        active |= self.launcher_scroll.step(dt);
        active |= self.launcher.step_panel(dt);
        self.finish_closed_launcher();
        active |= self.brightness.step(dt);
        active |= self.quick_settings.step_panel(dt);
        active |= self.power.step_panel(dt);
        active |= self.power_page.step(dt);
        active |= self.night_light.step(dt);
        active |= self.slider.step(dt);
        for s in self.switches.iter_mut() {
            active |= s.step(dt);
        }
        for s in self.window_in.values_mut() {
            active |= s.step(dt);
        }
        self.window_in.retain(|_, s| !s.settled());
        for departure in self.window_out.values_mut() {
            active |= departure.motion.step(dt);
        }
        self.window_out.retain(|_, d| !d.motion.settled());
        for p in self.press.values_mut() {
            active |= p.scale.step(dt);
            if let Some(r) = &mut p.ripple {
                if r.progress.step(dt) {
                    active = true;
                } else {
                    p.ripple = None;
                }
            }
        }
        self.press
            .retain(|_, p| p.pressed || p.ripple.is_some() || !p.scale.settled());
        active
    }
}

fn retarget_panel(spring: &mut Spring, open: bool) {
    let motion = &config::design().motion;
    let (stiffness, damping) = if tablet_mode() {
        (motion.sheet_stiffness, motion.sheet_damping)
    } else {
        (motion.spatial_stiffness, motion.spatial_damping)
    };
    spring.set_panel_target(open, stiffness, damping);
}
