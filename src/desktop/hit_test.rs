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
                    pose.target.contains(point)
                        || pose.source_point(point).is_some_and(|source| {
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
            let split_pose = self
                .window_frame_rect(window)
                .and_then(|frame| self.split_pose(window, frame));
            let split_transforming = split_pose.is_some_and(|pose| {
                (pose.source.x - pose.target.x).abs() > 1.0
                    || (pose.source.y - pose.target.y).abs() > 1.0
                    || (pose.source.w - pose.target.w).abs() > 1.0
                    || (pose.source.h - pose.target.h).abs() > 1.0
            });
            let contour = self
                .window_frame_rect(window)
                .and_then(|frame| self.window_transition_contour(window, frame));
            if let Some(contour) = contour {
                if contour.contains(point) {
                    return Some(WindowHit::Opening(window.clone()));
                }
                continue;
            }
            if self.shell.is_opening(window) || split_transforming {
                if self.window_frame_rect(window).is_some_and(|frame| {
                    let pose =
                        split_pose.unwrap_or_else(|| self.shell.window_presentation(window, frame));
                    // The rendered group includes popup/subsurface/CSD pixels
                    // outside the frame. Consume their clicks during motion too;
                    // otherwise they reach an unrelated window underneath.
                    pose.target.contains(point)
                        || pose.source_point(point).is_some_and(|source| {
                            window
                                .surface_under(
                                    self.surface_space(window).local(source),
                                    WindowSurfaceType::ALL,
                                )
                                .is_some()
                        })
                }) {
                    return Some(WindowHit::Opening(window.clone()));
                }
                continue;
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
