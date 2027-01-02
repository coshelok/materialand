//! Two real Wayland clients share one work area; buffer commits remain client-owned.
use super::*;
use crate::{
    motion::Spring,
    shell::{self, RectF, WindowPose},
};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State as XdgState;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

pub struct Split {
    pub left: Window,
    pub right: Window,
    pub dragging: bool,
    drag_offset: f32,
    layout_dirty: bool,
    originals: [Rectangle<i32, Logical>; 2],
    frames: [RectF; 2],
    ratio: Spring,
    entrance: Spring,
    lower: f32,
    upper: f32,
}
pub fn pane_frames(area: Rectangle<i32, Logical>, ratio: f32, gap: f32) -> [RectF; 2] {
    let width = area.size.w.max(2) as f32;
    let gap = gap.min((width - 2.0).max(0.0));
    let left = (width * ratio - gap / 2.0).clamp(1.0, (width - gap - 1.0).max(1.0));
    [
        RectF {
            x: area.loc.x as f32,
            y: area.loc.y as f32,
            w: left,
            h: area.size.h as f32,
        },
        RectF {
            x: area.loc.x as f32 + left + gap,
            y: area.loc.y as f32,
            w: (width - left - gap).max(1.0),
            h: area.size.h as f32,
        },
    ]
}
fn rounded_frame(r: RectF) -> Rectangle<i32, Logical> {
    Rectangle::new(
        (r.x.round() as i32, r.y.round() as i32).into(),
        (
            (r.right().round() - r.x.round()).max(1.0) as i32,
            (r.bottom().round() - r.y.round()).max(1.0) as i32,
        )
            .into(),
    )
}
/// Widths in frame coordinates, including borders. Compute both constraints
/// in pixels before division so an exactly fitting pair remains possible.
fn ratio_limits(width: f32, gap: f32, left: (f32, f32), right: (f32, f32)) -> Option<(f32, f32)> {
    let low = (left.0 + gap / 2.).max(width - right.1 - gap / 2.);
    let high = (width - right.0 - gap / 2.).min(left.1 + gap / 2.);
    (width > 0. && low <= high).then_some((low / width, high / width))
}

impl State {
    fn split_limits(&self, left: &Window, right: &Window) -> Option<(f32, f32)> {
        let area = self.available_area();
        let d = &config::design().split;
        let widths = |window: &Window| {
            let client = super::placement::content_area(area, self.window_server_decor(window));
            let min = self.constrained_size(window, (1, 1).into());
            let max = self.constrained_size(window, client.size);
            let extra = (area.size.w - client.size.w) as f32;
            (min.h <= client.size.h && max.h >= client.size.h).then_some((
                (min.w as f32).max(d.minimum_width) + extra,
                max.w as f32 + extra,
            ))
        };
        ratio_limits(
            area.size.w as f32,
            d.divider_width,
            widths(left)?,
            widths(right)?,
        )
    }

    pub fn start_split(&mut self, first: Window, partner: Window, side: Side) -> bool {
        let (left, right) = match side {
            Side::Left => (first, partner.clone()),
            Side::Right => (partner.clone(), first),
        };
        if left == right || !self.window_has_content(&left) || !self.window_has_content(&right) {
            return false;
        }
        let Some((lower, upper)) = self.split_limits(&left, &right) else {
            self.overview.notice = Some(
                if shell::russian() {
                    "Эти окна не помещаются рядом"
                } else {
                    "These windows can't share the available space"
                }
                .into(),
            );
            return false;
        };
        self.end_split();
        let originals = [
            self.normal_restore_geometry(&left),
            self.normal_restore_geometry(&right),
        ];
        let frames = std::array::from_fn(|i| {
            let w = if i == 0 { &left } else { &right };
            if let Some(frame) = self.window_frame_rect(w) {
                return frame;
            }
            if self.window_server_decor(w) {
                shell::decor_layout(originals[i]).frame
            } else {
                let r = originals[i];
                RectF {
                    x: r.loc.x as f32,
                    y: r.loc.y as f32,
                    w: r.size.w as f32,
                    h: r.size.h as f32,
                }
            }
        });
        for window in [&left, &right] {
            if self.window_props(window).fullscreen {
                self.set_fullscreen(window, false);
            }
            if self.window_props(window).maximized {
                self.set_maximized(window, false);
            }
            if self.window_props(window).minimized {
                let serial = self.next_serial();
                self.restore_window(window, serial);
            }
            self.shell.cancel_window_open(window);
            self.shell.clear_window_geometry(window);
            self.windows.pending_mode.remove(window);
            self.windows.pending_resize.remove(window);
        }
        let mut entrance = Spring::spatial(0.0);
        entrance.set_target(1.0);
        // Recents already interpolates each live task from the preview to
        // the pane. Animating its endpoint from a second full-screen window
        // would make even two correctly ordered cards cross in mid-flight.
        if self.shell.reduce_motion || shell::android_mode() && self.overview.open {
            entrance.finish();
        }
        self.split = Some(Split {
            left: left.clone(),
            right: right.clone(),
            dragging: false,
            drag_offset: 0.0,
            layout_dirty: false,
            originals,
            frames,
            ratio: Spring::spatial(0.5f32.clamp(lower, upper)),
            entrance,
            lower,
            upper,
        });
        self.configure_split();
        self.windows.space.raise_element(&left, false);
        self.windows.space.raise_element(&right, false);
        let serial = self.next_serial();
        self.focus_window(Some(partner), serial);
        self.overview.close(self.shell.reduce_motion);
        true
    }
    pub fn split_area_for(&self, window: &Window) -> Option<Rectangle<i32, Logical>> {
        self.pane_area(window, self.split.as_ref()?.ratio.target())
    }
    fn pane_area(&self, window: &Window, ratio: f32) -> Option<Rectangle<i32, Logical>> {
        let split = self.split.as_ref()?;
        let index = if &split.left == window {
            0
        } else if &split.right == window {
            1
        } else {
            return None;
        };
        let r = pane_frames(
            self.available_area(),
            ratio.clamp(split.lower, split.upper),
            config::design().split.divider_width,
        )[index];
        Some(super::placement::content_area(
            rounded_frame(r),
            self.window_server_decor(window),
        ))
    }
    pub fn split_contour(&self, window: &Window) -> Option<RectF> {
        let split = self.split.as_ref()?;
        let index = if &split.left == window {
            0
        } else if &split.right == window {
            1
        } else {
            return None;
        };
        let area = self.pane_area(window, split.ratio.value())?;
        if split.entrance.settled()
            && split.ratio.settled()
            && window
                .toplevel()
                .is_some_and(|top| top.current_state().size == Some(area.size))
        {
            // A client using size increments may be a few pixels smaller
            // than configured. Rendering and input must agree on its frame.
            if let Some(frame) = self.window_frame_rect(window) {
                return Some(frame);
            }
        }
        let target = if self.window_server_decor(window) {
            shell::decor_layout(area).frame
        } else {
            RectF {
                x: area.loc.x as f32,
                y: area.loc.y as f32,
                w: area.size.w as f32,
                h: area.size.h as f32,
            }
        };
        let from = split.frames[index];
        let t = split.entrance.value().clamp(0.0, 1.0);
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        Some(RectF {
            x: lerp(from.x, target.x),
            y: lerp(from.y, target.y),
            w: lerp(from.w, target.w).max(1.0),
            h: lerp(from.h, target.h).max(1.0),
        })
    }
    pub fn split_pose(&self, window: &Window, source: RectF) -> Option<WindowPose> {
        self.split_contour(window).map(|contour| {
            WindowPose::cover(
                source,
                contour,
                self.shell.window_presentation(window, source).alpha,
            )
        })
    }
    pub fn split_divider(&self) -> Option<RectF> {
        let split = self.split.as_ref()?;
        let area = self.available_area();
        let d = config::design().split.divider_width;
        let panes = pane_frames(area, split.ratio.value().clamp(split.lower, split.upper), d);
        Some(RectF {
            x: panes[0].right().round(),
            y: area.loc.y as f32,
            w: (panes[1].x.round() - panes[0].right().round()).max(1.0),
            h: area.size.h as f32,
        })
    }
    pub fn move_split_divider(&mut self, x: f32) {
        let area = self.available_area();
        if let Some(split) = &mut self.split {
            let offset = if split.dragging {
                split.drag_offset
            } else {
                0.0
            };
            split.ratio.set_target(
                ((x - offset - area.loc.x as f32) / area.size.w as f32)
                    .clamp(split.lower, split.upper),
            );
            split.layout_dirty = true;
            if self.shell.reduce_motion || split.dragging {
                split.ratio.finish();
            }
        }
    }
    /// Key repeats accumulate against the destination, even if the previous
    /// animation has just started. Respect the clients' minimum widths.
    pub fn nudge_split(&mut self, direction: Side) {
        let Some(split) = &mut self.split else { return };
        let step = match direction {
            Side::Left => -0.05,
            Side::Right => 0.05,
        };
        let target = (split.ratio.target() + step).clamp(split.lower, split.upper);
        split.ratio.set_target(target);
        split.layout_dirty = true;
        if self.shell.reduce_motion {
            split.ratio.finish();
        }
    }
    pub fn begin_split_drag(&mut self) {
        if self.split.is_none() {
            return;
        }
        let area = self.available_area();
        if let Some(split) = &mut self.split {
            split.dragging = true;
            split
                .ratio
                .snap(split.ratio.value().clamp(split.lower, split.upper));
            let center = area.loc.x as f32
                + area.size.w as f32 * split.ratio.value().clamp(split.lower, split.upper);
            split.drag_offset = self.cursor.x as f32 - center;
            split.entrance.finish();
            self.windows.pending_resize.remove(&split.left);
            self.windows.pending_resize.remove(&split.right);
        }
        self.last_interactive_press = None;
        self.interaction = Interaction::SplitDivider;
        self.configure_split();
    }
    pub fn split_member(&self, window: &Window) -> bool {
        self.split
            .as_ref()
            .is_some_and(|s| &s.left == window || &s.right == window)
    }
    pub(super) fn split_restore_size(&self, window: &Window) -> Option<Size<i32, Logical>> {
        let split = self.split.as_ref()?;
        if window == &split.left {
            Some(split.originals[0].size)
        } else if window == &split.right {
            Some(split.originals[1].size)
        } else {
            None
        }
    }
    pub fn split_inner_edge(&self, window: &Window, edges: ResizeEdges) -> bool {
        self.split.as_ref().is_some_and(|s| {
            (&s.left == window && edges.right) || (&s.right == window && edges.left)
        })
    }
    pub fn split_divider_hit(&self, point: Point<f64, Logical>) -> bool {
        let Some(mut divider) = self.split_divider() else {
            return false;
        };
        let width = config::design().split.divider_hit_width;
        divider.x -= (width - divider.w) / 2.0;
        divider.w = width;
        if !divider.contains(point) {
            return false;
        }
        // Paired CSD regions and resize borders can overlap the gap. Other
        // windows and actual client popups keep their normal input priority.
        match self.window_under(point) {
            Some(super::hit_test::WindowHit::Client {
                window, surface, ..
            }) => self.split_member(&window) && self.popup_manager.find_popup(&surface).is_none(),
            Some(
                super::hit_test::WindowHit::Decoration { window, .. }
                | super::hit_test::WindowHit::Opening(window),
            ) => self.split_member(&window),
            None => true,
        }
    }
    pub fn reflow_split(&mut self) {
        let Some(split) = &self.split else {
            return;
        };
        let Some((lower, upper)) = self.split_limits(&split.left, &split.right) else {
            self.end_split();
            return;
        };
        let split = self.split.as_mut().unwrap();
        split.lower = lower;
        split.upper = upper;
        split.ratio.snap(split.ratio.target().clamp(lower, upper));
        self.configure_split();
    }

    /// New constraints can arrive with any root commit. Keep a cooperative
    /// terminal's grid-rounded buffer native. If a client has *accepted* a
    /// configure yet exceeds its slot, release the pair instead of trapping
    /// input under an indefinite transition mask.
    pub(super) fn split_commit(&mut self, window: &Window) {
        let Some(split) = &self.split else { return };
        let Some(area) = self.split_area_for(window) else {
            return;
        };
        if self.split_limits(&split.left, &split.right) != Some((split.lower, split.upper)) {
            self.reflow_split();
            return;
        }
        let size = window.geometry().size;
        if (size.w > area.size.w || size.h > area.size.h)
            && window
                .toplevel()
                .is_some_and(|top| top.current_state().size == Some(area.size))
        {
            self.end_split();
        }
    }

    pub fn tick_split(&mut self, dt: f32) -> bool {
        let active = if let Some(split) = &mut self.split {
            if self.shell.reduce_motion {
                split.ratio.finish();
                split.entrance.finish();
            }
            split.ratio.step(dt) | split.entrance.step(dt)
        } else {
            false
        };
        // Configure the destination once per input batch, independently of
        // the number of animation frames the presentation spring needs.
        if self.split.as_ref().is_some_and(|s| s.layout_dirty) {
            self.configure_split();
        }
        active
    }
    pub fn configure_split(&mut self) {
        let Some(split) = &mut self.split else {
            return;
        };
        split.layout_dirty = false;
        let windows = [split.left.clone(), split.right.clone()];
        let dragging = split.dragging;
        for window in windows {
            let Some(area) = self.split_area_for(&window) else {
                continue;
            };
            if let Some(top) = window.toplevel() {
                let changed = top.with_pending_state(|s| {
                    let mut changed = s.size != Some(area.size)
                        || s.bounds != Some(area.size)
                        || !s.states.contains(XdgState::TiledLeft)
                        || s.states.contains(XdgState::Resizing) != dragging;
                    s.size = Some(area.size);
                    s.bounds = Some(area.size);
                    for flag in [
                        XdgState::TiledLeft,
                        XdgState::TiledRight,
                        XdgState::TiledTop,
                        XdgState::TiledBottom,
                    ] {
                        s.states.set(flag);
                    }
                    if dragging {
                        s.states.set(XdgState::Resizing);
                    } else {
                        s.states.unset(XdgState::Resizing);
                    }
                    changed |= s.states.contains(XdgState::Maximized)
                        || s.states.contains(XdgState::Fullscreen);
                    s.states.unset(XdgState::Maximized);
                    s.states.unset(XdgState::Fullscreen);
                    changed
                });
                if changed {
                    top.send_configure();
                }
            }
            self.place_mapped_window(&window, area.loc);
        }
        self.windows.space.refresh();
    }
    pub fn end_split_if_contains(&mut self, window: &Window) {
        if self
            .split
            .as_ref()
            .is_some_and(|split| &split.left == window || &split.right == window)
        {
            self.end_split();
        }
    }
    pub fn end_split(&mut self) {
        self.release_split(None);
    }
    pub(super) fn release_split(&mut self, unmapped: Option<&Window>) {
        let contours = self
            .split
            .as_ref()
            .map(|s| [self.split_contour(&s.left), self.split_contour(&s.right)]);
        let Some(split) = self.split.take() else {
            return;
        };
        if matches!(self.interaction, Interaction::SplitDivider) {
            self.interaction = Interaction::None;
        }
        for (i, window) in [split.left, split.right].into_iter().enumerate() {
            if !self.windows.props.contains_key(&window) {
                continue;
            }
            let bounds = self.window_available_area(&window).size;
            if let Some(top) = window.toplevel() {
                top.with_pending_state(|s| {
                    for flag in [
                        XdgState::TiledLeft,
                        XdgState::TiledRight,
                        XdgState::TiledTop,
                        XdgState::TiledBottom,
                        XdgState::Resizing,
                    ] {
                        s.states.unset(flag);
                    }
                    s.size = Some(split.originals[i].size);
                    s.bounds = Some(bounds);
                });
                if unmapped == Some(&window) {
                    // A null-buffer unmap is not a request to remap the app.
                    continue;
                }
                let serial = top.send_configure();
                self.queue_mode_placement(
                    &window,
                    serial,
                    split.originals[i].loc,
                    contours.and_then(|c| c[i]),
                );
            }
            self.place_mapped_window(&window, split.originals[i].loc);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_limits_respect_either_clients_maximum_and_exact_fits() {
        let wide = (300., 2000.);
        assert_eq!(
            ratio_limits(1012., 12., (500., 500.), wide),
            Some((0.5, 0.5))
        );
        assert_eq!(
            ratio_limits(1012., 12., wide, (500., 500.)),
            Some((0.5, 0.5))
        );
        assert!(ratio_limits(1012., 12., (540., 800.), (480., 800.)).is_none());
        assert!(ratio_limits(1012., 12., (300., 410.), (300., 580.)).is_none());
        assert!(ratio_limits(0., 12., wide, wide).is_none());
    }
    #[test]
    fn fractional_resize_keeps_both_outer_edges_fixed_and_the_gap_open() {
        for width in [1023, 1280, 1921, 2560] {
            let area = Rectangle::new((11, 32).into(), (width, 701).into());
            for step in 250..750 {
                let frames = pane_frames(area, step as f32 / 1000.0, 12.0);
                let [left, right] = frames.map(rounded_frame);
                assert_eq!(left.loc, area.loc);
                assert_eq!(left.loc.x + left.size.w + 12, right.loc.x);
                assert_eq!(right.loc.x + right.size.w, area.loc.x + area.size.w);
                assert_eq!(left.size.h, area.size.h);
                assert_eq!(right.size.h, area.size.h);
            }
        }
    }
    #[test]
    fn panes_and_divider_cover_work_area_without_overlap() {
        let area = Rectangle::new((0, 0).into(), (1280, 744).into());
        for ratio in [0.25, 0.5, 0.75] {
            let panes = pane_frames(area, ratio, 12.0);
            assert_eq!(panes[0].x, 0.0);
            assert_eq!(panes[0].right() + 12.0, panes[1].x);
            assert_eq!(panes[1].right(), 1280.0);
            assert_eq!(panes[1].h, 744.0);
        }
    }
}
