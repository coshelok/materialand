//! Smooth bounded scrolling shared by launcher painting, picking and wheel input.
use super::*;
impl Shell {
    pub fn launcher_scroll(&self) -> f32 {
        self.launcher_scroll.value().max(0.0)
    }
    pub fn hover_result_at(&mut self, w: f32, h: f32, cursor: Point<f64, Logical>) -> bool {
        let next = if self.launcher_open && self.app_menu.is_none() {
            let local = self
                .launcher_placement(w, h, self.launcher_progress())
                .unmap(cursor);
            match self.launcher_hit(w, h, local) {
                LauncherHit::Tile(slot) => Some(slot),
                _ => None,
            }
        } else {
            None
        };
        let changed = next != self.hover_result;
        self.hover_result = next;
        changed
    }

    pub(super) fn cancel_result_press(&mut self) {
        self.hover_result = None;
        self.press_search = None;
        self.press_launch = None;
        self.press
            .retain(|key, _| !matches!(key, PressKey::Launcher(_)));
    }
    pub fn reset_launcher_scroll(&mut self) {
        // Typing and switching scopes also reset the scroll position. Keep
        // reusable rows until the drawer has actually left the screen.
        if !self.launcher_open && self.launcher_progress() == 0. {
            self.search_rows.clear();
        }
        self.launcher_selection = None;
        self.launcher_scroll.snap(0.0);
        self.launcher_scroll_target = 0.0;
        self.cancel_result_press();
    }
    pub fn clamp_launcher_scroll(&mut self, w: f32, h: f32) {
        let max = self
            .result_layout(w, h)
            .scroll_max(self.search_results().len());
        if let Some(slot) = self.launcher_selection {
            let layout = self.result_layout(w, h);
            let r = layout.rect(slot, 0.);
            self.launcher_scroll_target = self
                .launcher_scroll_target
                .max(r.bottom() - layout.viewport.bottom())
                .min(r.y - layout.viewport.y);
        }
        self.launcher_scroll_target = self.launcher_scroll_target.clamp(0.0, max);
        if self.reduce_motion {
            self.launcher_scroll.snap(self.launcher_scroll_target);
        } else if self.launcher_scroll() > max {
            self.launcher_scroll.snap(max);
        }
        self.launcher_scroll.set_target(self.launcher_scroll_target);
    }
    pub fn scroll_launcher(&mut self, w: f32, h: f32, delta: f32) {
        if !delta.is_finite() {
            return;
        }
        self.launcher_selection = None;
        self.clamp_launcher_scroll(w, h);
        let max = self
            .result_layout(w, h)
            .scroll_max(self.search_results().len());
        self.launcher_scroll_target = (self.launcher_scroll_target + delta).clamp(0.0, max);
        self.launcher_scroll.set_target(self.launcher_scroll_target);
        if self.reduce_motion {
            self.launcher_scroll.snap(self.launcher_scroll_target);
        }
        self.cancel_result_press();
    }
}

impl Shell {
    /// Finger input follows directly; only release inertia moves it afterwards.
    pub(crate) fn follow_touchpad_scroll(&mut self) {
        self.launcher_scroll.snap(self.launcher_scroll_target);
        self.shade_scroll_motion.snap(self.shade_scroll_target);
        self.shade_scroll = self.shade_scroll_target;
        self.notice_scroll.snap(self.notice_scroll_target);
    }
    pub(crate) fn stop_touchpad_scroll(&mut self) {
        self.launcher_scroll_target = self.launcher_scroll();
        self.shade_scroll_target = self.shade_scroll;
        self.notice_scroll_target = self.notice_scroll.value();
        self.follow_touchpad_scroll();
    }
    pub(crate) fn touchpad_scroll_positions(&self) -> (f32, f32, f32) {
        (
            self.launcher_scroll(),
            self.shade_scroll,
            self.notice_scroll.value(),
        )
    }
}
