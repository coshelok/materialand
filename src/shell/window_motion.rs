//! Window entrance geometry starts at its launch icon and advances after presentation.
use super::*;
mod entrance;
mod geometry;
pub(super) use geometry::GeometryMotion;
mod launches;
mod starting;
pub(super) use entrance::Entrance;
pub use entrance::WindowPose;
pub(super) use launches::LaunchOrigins;
pub(super) use starting::StartingSurface;

pub(super) struct Departure {
    geometry: Rectangle<i32, Logical>,
    frame: RectF,
    pub(super) motion: Entrance,
    initial_origin: RectF,
    initial_progress: f32,
}

impl Shell {
    #[cfg(feature = "inspection")]
    pub(crate) fn window_progress(&self) -> (f32, f32) {
        let entering = self
            .window_in
            .values()
            .map(Entrance::progress)
            .reduce(f32::min);
        let leaving = self
            .window_out
            .values()
            .map(|d| d.motion.progress())
            .reduce(f32::max);
        (entering.unwrap_or(-1.), leaving.unwrap_or(-1.))
    }

    pub(super) fn retune_windows(&mut self) {
        if let Some(starting) = &mut self.starting {
            starting.retune();
        }
        for entrance in self.window_in.values_mut() {
            entrance.reverse(true);
        }
        for departure in self.window_out.values_mut() {
            departure.motion.reverse(false);
        }
        for resize in self.window_geometry.values_mut() {
            resize.retune();
        }
    }

    pub fn remember_app_launch(&mut self, id: u64, app: &AppEntry, origin: RectF) {
        if !self.reduce_motion {
            self.launch_origins.remember(id, app.clone(), origin);
            if android_mode()
                && self.home_active
                && config::design().navigation.tablet_maximize_apps
            {
                self.starting = Some(StartingSurface::new(id, app, origin));
            }
        }
    }
    pub fn forget_failed_launch(&mut self, id: u64) {
        self.launch_origins.forget(id);
        if self.starting.as_ref().is_some_and(|s| s.id == id) {
            self.starting = None;
        }
    }
    pub fn on_window_mapped(&mut self, window: &Window, app_id: &str) {
        if let Some(mut departure) = self.window_out.remove(window) {
            if !self.reduce_motion {
                departure.motion.reverse(true);
                self.window_in.insert(window.clone(), departure.motion);
            }
            return;
        }
        if self.reduce_motion {
            return;
        }
        let entrance = self.launch_entrance(window, app_id);
        self.window_in.insert(window.clone(), entrance);
    }
    pub fn set_window_launch_origin(&mut self, window: &Window, origin: RectF) {
        if self.window_in.get(window).is_some_and(Entrance::presented) {
            return; // A restored departure already has a continuous trajectory.
        }
        if !self.reduce_motion {
            self.window_in
                .insert(window.clone(), Entrance::new(Some(origin)));
        }
    }
    pub fn on_window_destroyed(&mut self, window: &Window) {
        if self.starting.as_ref().is_some_and(|s| s.owns(window)) {
            self.starting = None;
        }
        self.decoration_controls.remove(window);
        self.window_in.remove(window);
        self.window_out.remove(window);
        self.window_geometry.remove(window);
    }
    pub fn cancel_window_open(&mut self, window: &Window) {
        self.window_in.remove(window);
        self.window_out.remove(window);
    }
    pub fn bind_window_launch_origin(&mut self, window: &Window, app_id: &str) {
        if !app_id.is_empty()
            && self
                .window_in
                .get(window)
                .is_some_and(|entrance| entrance.origin.is_none() && !entrance.presented())
        {
            let entrance = self.launch_entrance(window, app_id);
            self.window_in.insert(window.clone(), entrance);
        }
    }
    pub fn hold_window_geometry(&mut self, window: &Window) {
        if let Some(motion) = self.window_geometry.get_mut(window) {
            motion.retarget(motion.rect());
        }
        self.window_in.remove(window);
    }
    pub fn animate_window_geometry(&mut self, window: &Window, from: RectF, to: RectF, alpha: f32) {
        self.window_in.remove(window);
        if self.reduce_motion {
            self.window_geometry.remove(window);
            return;
        }
        self.window_geometry
            .entry(window.clone())
            .and_modify(|motion| motion.retarget(to))
            .or_insert_with(|| GeometryMotion::new(from, to, alpha));
    }
    pub fn window_geometry_pose(&self, window: &Window, frame: RectF) -> Option<WindowPose> {
        self.window_geometry
            .get(window)
            .map(|motion| WindowPose::cover(frame, motion.rect(), motion.alpha()))
    }
    pub fn window_geometry_contour(&self, window: &Window) -> Option<RectF> {
        self.window_geometry.get(window).map(GeometryMotion::rect)
    }
    pub fn clear_window_geometry(&mut self, window: &Window) {
        self.window_geometry.remove(window);
    }
    pub fn clear_geometry_transitions(&mut self) {
        self.window_geometry.clear();
    }
    pub(crate) fn awaiting_window_frame(&self, window: &Window) -> bool {
        self.window_in
            .get(window)
            .is_some_and(|motion| !motion.presented())
            || self
                .window_out
                .get(window)
                .is_some_and(|out| !out.motion.presented())
            || self
                .window_geometry
                .get(window)
                .is_some_and(|motion| !motion.presented())
    }
    pub fn window_frame_built(&mut self, window: &Window) {
        if let Some(starting) = &mut self.starting {
            if self.window_in.contains_key(window) && !starting.owns(window) {
                // An anonymous client can map without supplying an app ID.
                self.starting = None;
            } else {
                starting.window_built(window);
            }
        }
        if let Some(motion) = self.window_geometry.get_mut(window) {
            motion.built();
        }
        if let Some(entrance) = self.window_in.get_mut(window) {
            entrance.built();
        }
        if let Some(departure) = self.window_out.get_mut(window) {
            departure.motion.built();
        }
    }
    pub fn window_frame_presented(&mut self) {
        if let Some(starting) = &mut self.starting {
            starting.present();
        }
        for motion in self.window_geometry.values_mut() {
            motion.present();
        }
        for entrance in self.window_in.values_mut() {
            entrance.present();
        }
        for departure in self.window_out.values_mut() {
            departure.motion.present();
        }
    }
    pub fn is_opening(&self, window: &Window) -> bool {
        self.window_in.contains_key(window)
    }
    pub fn window_presentation(&self, window: &Window, frame: RectF) -> WindowPose {
        if let Some(pose) = self.window_geometry_pose(window, frame) {
            return pose;
        }
        if let Some(entrance) = self.window_in.get(window) {
            return entrance.pose(frame);
        }
        WindowPose::centered(frame, 1.0, 1.0)
    }
    pub fn minimize_presentation(
        &mut self,
        window: &Window,
        geometry: Rectangle<i32, Logical>,
        frame: RectF,
        destination: RectF,
    ) {
        let entrance = self.window_in.remove(window);
        if self.reduce_motion {
            return;
        }
        let mut motion = entrance.unwrap_or_else(|| Entrance::departure(destination));
        motion.reverse(false);
        let initial_progress = motion.progress();
        let initial_origin = motion.origin.unwrap_or_else(|| {
            WindowPose::centered(frame, config::design().motion.window_initial_scale, 1.0).target
        });
        self.window_out.insert(
            window.clone(),
            Departure {
                geometry,
                frame,
                motion,
                initial_origin,
                initial_progress,
            },
        );
    }
    pub(crate) fn return_destination(
        &self,
        w: f32,
        h: f32,
        items: &[DockItem],
        index: usize,
        home: bool,
    ) -> RectF {
        if android_mode() && home {
            if let Some(DockItem::Focus { app: Some(app), .. }) = items.get(index) {
                let id = app.identity();
                if let Some(i) = self.home.apps.iter().position(|a| a.identity() == id) {
                    let r = app_icon_rect(self.home_tile_rect(w, h, i));
                    if r.x >= 0. && r.right() <= w && r.y >= 0. && r.bottom() <= h {
                        return r;
                    }
                }
            }
        }
        self.dock_item_rect(w, h, items.len(), index)
    }

    /// Follow the visible shortcut or the same moving taskbar geometry that is painted this frame.
    /// An interrupted entrance blends from its existing origin, avoiding a jump
    /// from a Home/drawer icon to a different taskbar slot at minimize time.
    pub fn follow_departure_destinations(&mut self, w: f32, h: f32, items: &[DockItem]) {
        let windows: Vec<_> = self.window_out.keys().cloned().collect();
        for window in windows {
            let index = items
                .iter()
                .position(|item| {
                    matches!(item,
                DockItem::Focus { window: candidate, .. } if candidate == &window)
                })
                .unwrap_or(0);
            let destination = self.return_destination(w, h, items, index, self.home_active);
            let departure = self
                .window_out
                .get_mut(&window)
                .expect("collected departure");
            departure.motion.origin = Some(departure_origin(
                departure.initial_origin,
                destination,
                departure.initial_progress,
                departure.motion.progress(),
            ));
        }
    }
    pub fn departure_pose(&self, window: &Window) -> Option<(Rectangle<i32, Logical>, WindowPose)> {
        self.window_out
            .get(window)
            .map(|d| (d.geometry, d.motion.pose(d.frame)))
    }
    pub fn clear_departures(&mut self) {
        self.window_out.clear();
    }
    pub fn begin_frame(&mut self) {
        self.frame_epoch = self.frame_epoch.wrapping_add(1);
    }
    pub fn end_frame(&mut self) {
        let epoch = self.frame_epoch;
        self.decor_cache.retain(|_, entry| entry.epoch == epoch);
    }
}

/// Fade the destination change in with zero initial/final derivative. The target
/// itself can keep moving with the taskbar; no screen-coordinate snapshot is used.
fn departure_origin(from: RectF, to: RectF, start: f32, progress: f32) -> RectF {
    let t = crate::motion::smooth_opacity(1.0 - progress / start.max(0.001));
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    RectF {
        x: lerp(from.x, to.x),
        y: lerp(from.y, to.y),
        w: lerp(from.w, to.w),
        h: lerp(from.h, to.h),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimize_origin_starts_without_a_jump_and_lands_on_the_current_icon() {
        let from = RectF {
            x: 100.0,
            y: 200.0,
            w: 56.0,
            h: 56.0,
        };
        let to = RectF {
            x: 800.0,
            y: 720.0,
            w: 48.0,
            h: 48.0,
        };
        for start in [0.15, 0.5, 1.0] {
            assert_eq!(departure_origin(from, to, start, start), from);
            let halfway = departure_origin(from, to, start, start / 2.0);
            assert!((halfway.x - (from.x + to.x) / 2.0).abs() < 0.001);
            let moved = RectF { x: 1000.0, ..to };
            assert_eq!(departure_origin(from, moved, start, 0.0), moved);
            let near_start = departure_origin(from, to, start, start * 0.999);
            assert!((near_start.x - from.x).abs() < 0.001);
        }
    }
}
