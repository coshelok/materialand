//! Mode placement belongs to the buffer commit acknowledging its configure.
use super::*;
use crate::shell::{RectF, RoundedClip, WindowPose};

#[derive(Clone, Copy)]
pub struct ModePlacement {
    pub serial: Serial,
    pub location: Point<i32, Logical>,
    pub from: RectF,
    pub fullscreen_before: bool,
    pub alpha: f32,
}
impl State {
    /// One desktop endpoint for drawing, hit testing and the live Recents transform.
    /// The cover rectangle can extend well outside the visible split/resize contour.
    pub fn desktop_window_pose(&self, window: &Window, frame: RectF) -> WindowPose {
        let mut pose = self
            .mode_window_pose(window, frame)
            .or_else(|| self.split_pose(window, frame))
            .unwrap_or_else(|| self.shell.window_presentation(window, frame));
        if let Some(rect) = self.window_transition_contour(window, frame) {
            let radius = WindowPose::transition_radius(frame, rect);
            pose.clip = Some(RoundedClip { rect, radius });
        }
        pose
    }
    pub(super) fn mode_transition_origin(&self, window: &Window) -> Option<RectF> {
        self.shell
            .window_geometry_contour(window)
            .or_else(|| self.windows.pending_mode.get(window).map(|p| p.from))
            .or_else(|| {
                self.window_frame_rect(window).map(|frame| {
                    self.split_contour(window).unwrap_or_else(|| {
                        self.shell.window_presentation(window, frame).visible_rect()
                    })
                })
            })
    }
    /// Only temporary transforms are clipped; settled client popups can extend
    /// outside their parent just as they do in normal floating windows.
    pub fn window_transition_contour(&self, window: &Window, source: RectF) -> Option<RectF> {
        self.shell.window_geometry_contour(window).or_else(|| {
            self.windows
                .pending_mode
                .get(window)
                .map(|p| p.from)
                .or_else(|| self.split_contour(window))
                .filter(|r| {
                    (r.x - source.x).abs() > 0.5
                        || (r.y - source.y).abs() > 0.5
                        || (r.w - source.w).abs() > 0.5
                        || (r.h - source.h).abs() > 0.5
                })
        })
    }
    pub fn mode_window_pose(
        &self,
        window: &Window,
        source: RectF,
    ) -> Option<crate::shell::WindowPose> {
        self.shell.window_geometry_pose(window, source).or_else(|| {
            self.windows
                .pending_mode
                .get(window)
                .map(|p| crate::shell::WindowPose::cover(source, p.from, p.alpha))
        })
    }
    pub(super) fn queue_mode_placement(
        &mut self,
        window: &Window,
        serial: Serial,
        location: Point<i32, Logical>,
        from: Option<RectF>,
    ) {
        if let Some(from) = from.filter(|_| !self.window_props(window).minimized) {
            let fullscreen_before = self.window_presented_fullscreen(window);
            let alpha = self
                .mode_window_pose(window, from)
                .unwrap_or_else(|| self.shell.window_presentation(window, from))
                .alpha;
            self.shell.hold_window_geometry(window);
            self.windows.pending_resize.remove(window);
            self.windows.pending_mode.insert(
                window.clone(),
                ModePlacement {
                    serial,
                    location,
                    from,
                    fullscreen_before,
                    alpha,
                },
            );
        }
    }
    pub(super) fn commit_mode_placement(&mut self, window: &Window) {
        let Some(pending) = self.windows.pending_mode.get(window).copied() else {
            return;
        };
        let committed = window.toplevel().and_then(|top| {
            compositor::with_states(top.wl_surface(), |states| {
                states
                    .data_map
                    .get::<XdgToplevelSurfaceData>()?
                    .lock()
                    .ok()?
                    .current_serial
            })
        });
        if !committed.is_some_and(|serial| serial.is_no_older_than(&pending.serial)) {
            return;
        }
        self.windows.pending_mode.remove(window);
        if self.window_props(window).minimized {
            self.props_mut(window).minimized_location = Some(pending.location);
            self.shell.cancel_window_open(window);
            self.shell.clear_window_geometry(window);
            return;
        }
        if self.windows.space.element_location(window).is_none() {
            return;
        }
        self.windows
            .space
            .map_element(window.clone(), pending.location, false);
        if let Some(target) = self.window_frame_rect(window) {
            if self.interaction.window() == Some(window) {
                // A live drag already owns the window's trajectory. Recents
                // instead follows the desktop endpoint, even during reversal.
                self.shell.clear_window_geometry(window);
            } else {
                self.shell
                    .animate_window_geometry(window, pending.from, target, pending.alpha);
            }
        }
    }
    /// Do not hide decorations or system bars before the fullscreen buffer commits.
    pub fn window_presented_fullscreen(&self, window: &Window) -> bool {
        if let Some(pending) = self.windows.pending_mode.get(window) {
            return pending.fullscreen_before;
        }
        use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State as XdgState;
        window
            .toplevel()
            .is_some_and(|top| top.current_state().states.contains(XdgState::Fullscreen))
    }
}
