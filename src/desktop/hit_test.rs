//! Hit testing and rendering share the same surface placement contract.
use super::*;
use smithay::desktop::WindowSurfaceType;
pub enum WindowHit {
    Opening(Window),
    Client {
        window: Window,
        surface: WlSurface,
        origin: Point<f64, Logical>,
    },
    Decoration {
        window: Window,
        geometry: Rectangle<i32, Logical>,
        hit: crate::shell::DecorHit,
    },
}
impl State {
    pub fn window_under(&self, point: Point<f64, Logical>) -> Option<WindowHit> {
        // Consume clicks on a departing visual; never deliver input to a
        // suspended client or accidentally activate the window behind it.
        for window in self.windows.order.iter().rev() {
            if self
                .shell
                .departure_pose(window)
                .is_some_and(|(geometry, pose)| {
                    pose.covers(point, |source| {
                        let coordinates = super::coordinates::SurfaceSpace::new(
                            geometry.loc,
                            window.geometry().loc,
                        );
                        window
                            .surface_under(coordinates.local(source), WindowSurfaceType::ALL)
                            .is_some()
                    })
                })
            {
                return Some(WindowHit::Opening(window.clone()));
            }
        }
        for window in self.windows.space.elements().rev() {
            if !self.window_has_content(window) {
                continue;
            }
            if let Some(frame) = self.window_frame_rect(window) {
                let pose = self.desktop_window_pose(window, frame);
                if pose.clip.is_some() || self.shell.is_opening(window) {
                    // The clipped contour owns only its rounded interior. Outside
                    // an unclipped frame, transformed popups and CSD still count.
                    if pose.covers(point, |source| {
                        window
                            .surface_under(
                                self.surface_space(window).local(source),
                                WindowSurfaceType::ALL,
                            )
                            .is_some()
                    }) {
                        return Some(WindowHit::Opening(window.clone()));
                    }
                    continue;
                }
            }
            let coordinates = self.surface_space(window);
            if let Some((surface, offset)) =
                window.surface_under(coordinates.local(point), WindowSurfaceType::ALL)
            {
                return Some(WindowHit::Client {
                    window: window.clone(),
                    surface,
                    origin: coordinates.surface_origin(offset),
                });
            }
            if self.window_presented_fullscreen(window) {
                return None;
            }
            if self.window_server_decor(window) {
                if let Some(geometry) = self.windows.space.element_geometry(window) {
                    let frame = crate::shell::decor_layout(geometry);
                    let hit = crate::shell::frame_hit(
                        &frame,
                        point,
                        self.window_props(window).maximized || self.split_member(window),
                    );
                    if hit != crate::shell::DecorHit::None {
                        return Some(WindowHit::Decoration {
                            window: window.clone(),
                            geometry,
                            hit,
                        });
                    }
                }
            }
        }
        None
    }
}
