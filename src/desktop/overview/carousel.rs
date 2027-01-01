//! Android Recents. Window textures stay live. The focused app, navigation
//! and split commands share a small fixed pair of strips above and below them.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Carousel {
    pub preview: RectF,
    pub identity: RectF,
    pub actions: RectF,
    pub gap: f32,
}

impl Carousel {
    pub fn new(w: f32, h: f32) -> Self {
        let d = &config::design().overview;
        let top = shell::top_inset();
        let bottom = (h - shell::window_bottom_inset(w)).max(top + 1.);
        let available = bottom - top;
        let compact = available < 495.;
        let header = if compact { 56. } else { 92. };
        let footer = if compact { 60. } else { 92. };
        let space = (available - header - footer).max(1.);
        let width = (if w < 760. { w * 0.78 } else { w * 0.594 })
            .min(d.card_width)
            .min((space * 2.15).max(w.min(430.) * 0.74))
            .max(1.);
        let height = (width * d.card_height / d.card_width).min(space).max(1.);
        let occupied = height + header + footer;
        let y = top + (available - occupied).max(0.) / 2.;
        let preview = RectF {
            x: ((w - width) / 2.).round(),
            y: (y + header).round(),
            w: width.round(),
            h: height.round(),
        };
        let action_w = (w - 16.).clamp(1., 548.);
        let identity_w = (w - 16.).clamp(1., 680.);
        Self {
            preview,
            identity: RectF {
                x: ((w - identity_w) / 2.).round(),
                y: y.round(),
                w: identity_w,
                h: header,
            },
            actions: RectF {
                x: ((w - action_w) / 2.).round(),
                y: preview.bottom(),
                w: action_w,
                h: footer,
            },
            gap: d.gap.min(w * 0.045),
        }
    }

    pub fn empty(self) -> RectF {
        let w = self.identity.w.min(456.);
        let h = (self.actions.bottom() - self.identity.y).clamp(1., 232.);
        RectF {
            x: (self.preview.x + (self.preview.w - w) / 2.).round(),
            y: (self.identity.y + (self.actions.bottom() - self.identity.y - h) / 2.).round(),
            w,
            h,
        }
    }
    pub fn open_apps(self) -> RectF {
        let r = self.empty();
        let w = (r.w - 28.).clamp(1., 202.);
        RectF {
            x: r.x + (r.w - w) / 2.,
            y: r.bottom() - 75.,
            w,
            h: 52.,
        }
    }
    pub fn pitch(self) -> f32 {
        self.preview.w + self.gap
    }
    pub fn card(self, distance: f32, offset: f32) -> RectF {
        let d = &config::design().overview;
        let depth = distance.abs().min(1.);
        let scale = 1. - (1. - d.side_scale) * depth;
        let r = self.preview;
        RectF {
            x: r.x + distance * self.pitch() + r.w * (1. - scale) / 2.,
            y: r.y + r.h * (1. - scale) / 2. + depth * d.side_offset + offset,
            w: r.w * scale,
            h: r.h * scale,
        }
    }

    /// Fit each client to its own aspect ratio. Anchor neighboring cards to
    /// the inner edge of their slot so even a portrait window peeks into view.
    pub fn fit(self, distance: f32, offset: f32, source: RectF) -> RectF {
        let r = self.card(distance, offset);
        let sx = source.w.max(1.);
        let sy = source.h.max(1.);
        let scale = (r.w / sx).min(r.h / sy);
        let width = (sx * scale).max(1.);
        let height = (sy * scale).max(1.);
        RectF {
            x: r.x + (r.w - width) * (1. - distance.clamp(-1., 1.)) / 2.,
            y: r.y + (r.h - height) / 2.,
            w: width,
            h: height,
        }
    }

    pub fn buttons(self, split: bool) -> [(OverviewAction, RectF); 4] {
        use OverviewAction::*;
        let r = self.actions;
        let gap = (r.w * 0.032).clamp(4., 12.);
        let side = (r.h - 14.).min(54.).min((r.w - 3. * gap) / 4.).max(1.);
        let width = ((r.w - 2. * side - 3. * gap) / 2.).max(1.);
        let y = (r.y + (r.h - side) / 2.).round();
        let rect = |x, w| RectF { x, y, w, h: side };
        [
            (Previous, rect(r.x, side)),
            (
                if split { SwapSides } else { Split },
                rect(r.x + side + gap, width),
            ),
            (
                if split { CancelSplit } else { Close },
                rect(r.right() - side - gap - width, width),
            ),
            (Next, rect(r.right() - side, side)),
        ]
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(super) enum Drag {
    #[default]
    Tap,
    Pan {
        origin: f32,
    },
    Dismiss,
    Cancel,
}

impl Overview {
    pub(crate) fn carousel_control(
        &self,
        w: f32,
        h: f32,
        p: Point<f64, Logical>,
    ) -> Option<OverviewHit> {
        let layout = Carousel::new(w, h);
        let open = layout.open_apps();
        if self.items.iter().all(|i| i.motion.dismissing()) {
            return open
                .contains_rounded(p, open.h / 2.)
                .then_some(OverviewHit {
                    index: 0,
                    action: OverviewAction::AllApps,
                });
        }
        let selected = self
            .items
            .get(self.selected)
            .filter(|i| !i.motion.dismissing());
        if selected.is_some() {
            for (action, r) in layout.buttons(self.pending_split.is_some()) {
                if r.contains_rounded(p, r.h / 2.) {
                    return Some(OverviewHit {
                        index: self.selected,
                        action,
                    });
                }
            }
        }
        None
    }

    pub(crate) fn begin_background_drag(&mut self, pos: Point<f64, Logical>) {
        self.pressed = None;
        self.background_pressed = true;
        self.drag_start = pos;
        self.drag_y = 0.;
        self.drag = Drag::Tap;
    }

    pub(crate) fn press_timestamp(&mut self, time: u32) {
        self.pan_velocity = card_motion::DragVelocity::default();
        self.pan_velocity.update(0., time);
        if let Some(item) = self.pressed.and_then(|hit| self.items.get_mut(hit.index)) {
            item.motion.drag_velocity.update(self.drag_base, time);
        }
    }

    pub(crate) fn release_timestamp(&mut self, time: u32) {
        self.pan_velocity.expire(time);
        if let Some(item) = self.pressed.and_then(|hit| self.items.get_mut(hit.index)) {
            item.motion.drag_velocity.expire(time);
        }
    }

    pub fn drag_pointer(&mut self, w: f32, h: f32, p: Point<f64, Logical>, time: u32) {
        let delta = p - self.drag_start;
        if !shell::android_mode() {
            if self.pressed.is_some() {
                self.drag_to(delta.y.min(0.) as f32, time);
            }
            return;
        }
        if self.drag == Drag::Tap {
            if delta.x.hypot(delta.y) < f64::from(config::design().drag.threshold.max(10.)) {
                return;
            }
            self.drag = if delta.x.abs() > delta.y.abs() * 1.14 {
                Drag::Pan {
                    origin: self.position.value(),
                }
            } else if delta.y < 0.
                && delta.y.abs() > delta.x.abs() * 1.14
                && self
                    .pressed
                    .is_some_and(|hit| hit.action == OverviewAction::Select)
            {
                Drag::Dismiss
            } else {
                Drag::Cancel
            };
        }
        match self.drag {
            Drag::Pan { origin } => {
                let n = self
                    .items
                    .iter()
                    .filter(|i| i.motion.occupies_slot())
                    .count();
                let pitch = Carousel::new(w, h).pitch();
                let requested = origin - delta.x as f32 / pitch;
                let bound = requested.clamp(0., n.saturating_sub(1) as f32);
                // Mild resistance at the ends. Direct manipulation owns the
                // position until release even if a reflow tick arrives.
                let visible = bound + ((requested - bound) * 0.16).clamp(-0.15, 0.15);
                self.position.snap(visible);
                self.pan_velocity.update((visible - origin) * pitch, time);
            }
            Drag::Dismiss => self.drag_to(delta.y.min(0.) as f32, time),
            _ => {}
        }
    }

    /// Returns true for a completed horizontal pan or a cancelled drag.
    /// Taps and vertical dismissals continue through the shared release path.
    pub fn finish_pan(&mut self, w: f32, h: f32, p: Point<f64, Logical>, reduced: bool) -> bool {
        let drag = std::mem::take(&mut self.drag);
        if matches!(drag, Drag::Tap | Drag::Dismiss) {
            return false;
        }
        if let Some(hit) = self.pressed.take() {
            self.cancel_drag(hit.index, reduced);
        }
        self.background_pressed = false;
        self.drag_y = 0.;
        self.scroll_accum = 0.;
        if let Drag::Pan { origin } = drag {
            let travel = (self.drag_start.x - p.x) as f32;
            let pitch = Carousel::new(w, h).pitch();
            let speed = self.pan_velocity.speed;
            let aim = pan_target(origin, travel, speed, pitch);
            if !reduced {
                // Slots per second, in the same units as the row spring.
                self.position.set_velocity(speed / pitch);
            }
            if let Some((index, _)) = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| !i.motion.dismissing())
                .min_by(|(_, a), (_, b)| {
                    (a.motion.slot_target() - aim)
                        .abs()
                        .total_cmp(&(b.motion.slot_target() - aim).abs())
                })
            {
                self.selected = index;
            }
        }
        self.navigate(0, reduced);
        true
    }

    pub fn recent_count(&self) -> (usize, usize) {
        let mut count = 0;
        let mut selected = 0;
        for (i, _) in self
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| !i.motion.dismissing())
        {
            if i == self.selected {
                selected = count;
            }
            count += 1;
        }
        (selected, count)
    }
}

/// Project a short flick, bounded to less than half a slot. The pointer
/// determines long pans; momentum alone cannot skip several applications.
fn pan_target(origin: f32, travel: f32, speed: f32, pitch: f32) -> f32 {
    let projected = travel + (0.075 * speed).clamp(-0.4 * pitch, 0.4 * pitch);
    let distance = if projected.abs() >= (pitch * 0.24).clamp(45., 128.) {
        projected.signum() * (projected.abs() / pitch).round().max(1.)
    } else {
        0.
    };
    origin.round() + distance
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_flicks_advance_one_slot_while_holds_and_reversals_cancel() {
        for pitch in [260., 540., 1170.] {
            assert_eq!(pan_target(2., 38., 2000., pitch), 3.);
            assert_eq!(pan_target(2., 38., 0., pitch), 2.);
            assert_eq!(pan_target(2., 132., -1500., pitch), 2.);
            assert_eq!(pan_target(2., -38., -4000., pitch), 1.);
            assert_eq!(pan_target(2., -2. * pitch, 0., pitch), 0.);
        }
    }

    #[test]
    fn android_carousel_fits_portraits_and_keeps_actions_in_reach() {
        if !config::android_test() {
            return;
        }
        for (w, h) in [(1920., 1080.), (1280., 720.), (720., 420.), (320., 640.)] {
            let c = Carousel::new(w, h);
            assert!(c.identity.y >= shell::top_inset() - 0.5);
            assert!(c.actions.bottom() <= h - shell::window_bottom_inset(w) + 1.5);
            for split in [true, false] {
                let mut edge = 0.;
                for (_, r) in c.buttons(split) {
                    assert!(r.x >= edge && r.right() <= w && r.h >= 44.);
                    edge = r.right();
                }
            }
            let app = RectF {
                x: 0.,
                y: 0.,
                w: 420.,
                h: 820.,
            };
            let fit = c.fit(0., 0., app);
            assert!((fit.w / fit.h - app.w / app.h).abs() < 0.001);
            assert!((fit.x + fit.w / 2. - w / 2.).abs() <= 1.);
            assert!(c.fit(-1., 0., app).right() > 0. && c.fit(1., 0., app).x < w);
            let button = c.open_apps();
            let p = (
                (button.x + button.w / 2.) as f64,
                (button.y + button.h / 2.) as f64,
            );
            let hit = Overview::default()
                .carousel_control(w, h, p.into())
                .unwrap();
            assert_eq!(hit.action, OverviewAction::AllApps);
        }
    }
}
