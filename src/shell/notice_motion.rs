//! A swipe owns one cached notification row. A dismissal commits immediately;
//! only the visible crop of the old texture participates in the exit animation.
use super::notifications::stride;
use super::*;
use crate::notifications::Snapshot;

#[derive(Default)]
pub(super) struct NoticeMotion {
    spring: Option<Spring>,
    row: Option<Row>,
    grab_offset: f32,
    // At most one delayed insertion while the cursor owns a row.
    pending: Option<Snapshot>,
}

struct Row {
    panel: RectF,
    scroll: f32,
    destination_scroll: f32,
    output: (f32, f32),
    media: u64,
    theme: u64,
    y: f32,
    /// When a child becomes the new group header it grows into part of
    /// the gap. Only move the rows below by the net height removed.
    removed: f32,
    above: Option<(u32, f32)>,
    below: Option<(u32, f32)>,
    source: RectF,
    buffer: MemoryRenderBuffer,
}

/// Vertical translations of each side of the gap relative to the committed
/// list. At the scroll limit it is the upper half that must move down.
pub(super) struct Gap {
    start: f32,
    height: f32,
    above: f32,
    below: f32,
}

impl Gap {
    pub(super) fn unmap(&self, y: f32) -> Option<f32> {
        if y < self.start {
            Some(y - self.above)
        } else if y >= self.start + self.height {
            Some(y - self.below)
        } else {
            None
        }
    }
}

fn notice_spring(value: f32, exiting: bool) -> Spring {
    let motion = &config::design().motion;
    if exiting {
        Spring::at(
            value,
            motion.spatial_stiffness,
            motion.spatial_damping.max(0.9),
        )
    } else {
        Spring::responsive(value)
    }
    .scaled(motion.notification_speed)
}

impl Shell {
    pub(super) fn retune_notice(&mut self) {
        if let Some(spring) = &mut self.notice_motion.spring {
            spring.retune(notice_spring(0., self.notice_motion.row.is_some()));
        }
    }

    pub(crate) fn cancel_notice(&mut self) {
        self.notice_stack = Default::default();
        self.notice_drag = None;
        if let Some(next) = std::mem::take(&mut self.notice_motion).pending {
            self.set_notifications(next);
        }
    }

    /// Keep a held row under the pointer when new notices arrive above it.
    /// Withdrawals and replacements must reach the screen immediately.
    pub(super) fn defer_insertion(&mut self, next: Snapshot) -> Option<Snapshot> {
        let old = &self.notifications;
        if self
            .notice_drag
            .is_some_and(|(_, rev, _)| rev == old.revision)
            && self.notice_motion.spring.is_none()
            && old.quiet == next.quiet
            && next.items.len() > old.items.len()
            && old.items.iter().all(|n| {
                next.items
                    .iter()
                    .any(|m| n.id == m.id && n.generation == m.generation)
            })
        {
            self.notice_motion.pending = Some(next);
            None
        } else {
            self.notice_motion.pending = None;
            Some(next)
        }
    }

    pub(crate) fn drag_notice(&mut self, id: u32, revision: u64, dx: f32) {
        self.notice_stack = Default::default();
        if revision != self.notifications.revision {
            self.cancel_notice();
            return;
        }
        // Catch a returning card where it is, including the small overshoot.
        if self.notice_motion.spring.is_some() {
            let offset = self.notice_offset(id);
            self.cancel_notice();
            self.notice_motion.grab_offset = offset;
        }
        self.notice_drag = Some((id, revision, dx + self.notice_motion.grab_offset));
    }

    pub(crate) fn release_notice(&mut self, dismiss: bool) {
        self.release_notice_with_velocity(dismiss, 0.);
    }

    pub(crate) fn release_notice_with_velocity(&mut self, dismiss: bool, velocity: f32) {
        let Some((_, revision, dx)) = self.notice_drag else {
            return;
        };
        if self.notice_motion.spring.is_some() {
            return;
        }
        if self.reduce_motion
            || revision != self.notifications.revision
            || self.notice_motion.pending.is_some()
        {
            self.cancel_notice();
            return;
        }
        let mut spring = if let Some(row) = self.notice_motion.row.as_ref().filter(|_| dismiss) {
            let mut s = notice_spring(1., true);
            // x = end + (dx - end) * remaining². Match its first derivative
            // to pointer speed, with no inward bounce after a confirmed close.
            let distance = (row.panel.w - dx.abs()).max(1.);
            s.set_velocity((-velocity * dx.signum() / (2. * distance)).clamp(-8., 0.));
            s
        } else {
            self.notice_motion.row = None;
            let mut s = notice_spring(dx, false);
            s.set_velocity(velocity);
            s
        };
        spring.set_target(0.);
        self.notice_motion.spring = Some(spring);
    }

    pub(super) fn tick_notice(&mut self, dt: f32) -> bool {
        let Some(spring) = &mut self.notice_motion.spring else {
            return false;
        };
        // The exit has no visible pixels left once the gap rounds to zero.
        // A returning row can still overshoot, so let its spring settle.
        if !spring.step(dt) || (self.notice_motion.row.is_some() && spring.value() <= 0.04) {
            self.cancel_notice();
            return false;
        }
        true
    }

    pub(super) fn update_notice_motion(&mut self, next: &crate::notifications::Snapshot) {
        let Some((id, revision, _)) = self.notice_drag else {
            return;
        };
        // Keep the crop only if the service actually removed that exact row.
        // A group's counter may change, but row identity and order must agree.
        let old = &self.notifications;
        let identity = |n: &crate::notifications::Notice| (n.id, n.generation);
        if revision != old.revision
            || self.notice_motion.spring.is_none()
            || self.notice_motion.row.is_none()
            || next.items.len() + 1 != old.items.len()
            || !old
                .items
                .iter()
                .filter(|n| n.id != id)
                .map(identity)
                .eq(next.items.iter().map(identity))
        {
            self.cancel_notice();
            return;
        }
        let row = self.notice_motion.row.as_ref().unwrap();
        let (w, h) = row.output;
        if self.notice_scroll_y(w) != row.scroll || self.media_revision != row.media {
            self.cancel_notice();
            return;
        }
        // Keep the first surviving row reachable, even when the removed
        // row was partly above the viewport or the old list hit its end.
        let hidden = (row.panel.y + notification_top(w) - row.y).max(0.);
        let removed =
            old.items.iter().map(stride).sum::<f32>() - next.items.iter().map(stride).sum::<f32>();
        let max = (self.notification_scroll_max(w, h) - removed).max(0.);
        let scroll = (row.scroll - hidden).clamp(0., max);
        let row = self.notice_motion.row.as_mut().unwrap();
        row.removed = removed;
        if let Some((id, step)) = &mut row.below {
            if let Some(n) = next.items.iter().find(|n| n.id == *id) {
                *step = stride(n);
            }
        }
        row.destination_scroll = scroll;
        if shade_split(w) {
            self.notice_scroll.snap(scroll);
            self.notice_scroll_target = scroll;
        } else {
            self.shade_scroll_motion.snap(scroll);
            self.shade_scroll = scroll;
            self.shade_scroll_target = scroll;
        }
    }

    fn held_offset(&self, dx: f32) -> f32 {
        // The exit spring represents remaining progress, not pixels.
        // Keep the last grabbed pose until the service confirms removal.
        if self.notice_motion.row.is_some() {
            dx
        } else {
            self.notice_motion.spring.map_or(dx, |s| s.value())
        }
    }

    fn neighbor_offset(&self) -> f32 {
        if self.reduce_motion {
            return 0.;
        }
        let Some((_, revision, dx)) = self.notice_drag else {
            return 0.;
        };
        let pull = |x: f32| 0.5 * material::CARD_GAP * (x / 78.).tanh();
        if self.notifications.revision != revision {
            pull(dx)
                * self
                    .notice_motion
                    .spring
                    .map_or(0., |s| s.value().clamp(0., 1.))
        } else {
            pull(self.held_offset(dx))
        }
    }

    pub(super) fn notice_offset(&self, id: u32) -> f32 {
        let Some((card, revision, dx)) = self.notice_drag else {
            return 0.;
        };
        if self.notifications.revision == revision {
            if id == card {
                return self.held_offset(dx);
            }
            if self.notifications.items.windows(2).any(|pair| {
                (pair[0].id == card && pair[1].id == id) || (pair[0].id == id && pair[1].id == card)
            }) {
                return self.neighbor_offset();
            }
        } else if let Some(row) = &self.notice_motion.row {
            if [row.above, row.below]
                .into_iter()
                .flatten()
                .any(|(n, _)| n == id)
            {
                return self.neighbor_offset();
            }
        }
        0.
    }

    fn notice_scroll_y(&self, w: f32) -> f32 {
        if shade_split(w) {
            self.notice_scroll.value()
        } else {
            self.shade_scroll
        }
    }

    // The disappearing row is no longer actionable. Painting and hit testing
    // share the top and height of the gap while the remaining rows move up.
    pub(super) fn notice_gap(&self, w: f32, h: f32) -> Option<Gap> {
        let (_, revision, _) = self.notice_drag?;
        if revision == self.notifications.revision {
            return None;
        }
        let row = self.notice_motion.row.as_ref()?;
        let scroll = self.notice_scroll_y(w);
        let final_scroll = row.destination_scroll;
        if row.panel != notification_panel(w, h)
            || row.media != self.media_revision
            || scroll != final_scroll
        {
            return None;
        }
        let remaining = self.notice_motion.spring.as_ref()?.value();
        let phase = crate::motion::smooth_opacity(remaining * 1.35);
        let correction = row.scroll - final_scroll;
        let height = (row.removed * phase).round();
        let above = -(correction * phase).round();
        Some(Gap {
            start: row.y + correction + above,
            height,
            above,
            below: above + height,
        })
    }

    pub(super) fn slide_notice(&mut self, frame: &mut OverlayFrame, w: f32, h: f32, theme: u64) {
        let Some((id, revision, delta)) = self.notice_drag else {
            return;
        };
        if !self.notifications_open && !shade_split(w) {
            return;
        }
        let panel = notification_panel(w, h);
        let top = panel.y + notification_top(w);
        let bottom = panel.bottom() - super::notifications::notification_footer_height();
        let scroll = self.notice_scroll_y(w);
        let Some(index) = frame.pieces.iter().position(|(layer, _)| {
            (layer.loc.x as f32 - panel.x).abs() < 0.5
                && (layer.loc.y as f32 - top).abs() < 0.5
                && layer.source.is_some()
        }) else {
            return;
        };
        let body = &frame.pieces[index].0;
        let source = body.source.unwrap();
        let exiting = revision != self.notifications.revision;
        let (gap, dx, above, below) = if exiting {
            let Some(gap) = self.notice_gap(w, h) else {
                self.cancel_notice();
                return;
            };
            let remaining = self
                .notice_motion
                .spring
                .as_ref()
                .unwrap()
                .value()
                .clamp(0., 1.);
            let row = self.notice_motion.row.as_ref().unwrap();
            if row.theme != theme {
                self.cancel_notice();
                return;
            }
            let end = delta.signum() * panel.w;
            (
                gap,
                end + (delta - end) * remaining * remaining,
                row.above,
                row.below,
            )
        } else {
            let mut y = top + self.media_height() - scroll;
            let items = &self.notifications.items;
            let Some(i) = items.iter().position(|n| n.id == id) else {
                self.cancel_notice();
                return;
            };
            let neighbor = |i| {
                items
                    .get(i)
                    .map(|n: &crate::notifications::Notice| (n.id, stride(n)))
            };
            let above = neighbor(i + 1);
            let below = i.checked_sub(1).and_then(neighbor);
            y += items[i + 1..].iter().map(stride).sum::<f32>();
            let height = stride(&items[i]);
            let start = y.max(top);
            let end = (y + height).min(bottom);
            if end - start < 1. {
                self.notice_motion.row = None;
                return;
            }
            if !self.reduce_motion && self.notice_motion.spring.is_none() {
                self.notice_motion.row = Some(Row {
                    panel,
                    scroll,
                    destination_scroll: scroll,
                    output: (w, h),
                    media: self.media_revision,
                    theme,
                    y,
                    removed: height,
                    above,
                    below,
                    source: RectF {
                        y: source.y + start - top,
                        h: end - start,
                        ..source
                    },
                    buffer: body.buffer.clone(),
                });
            }
            (
                Gap {
                    start: y,
                    height,
                    above: 0.,
                    below: 0.,
                },
                self.notice_offset(id),
                above,
                below,
            )
        };
        let dx = dx.round().clamp(-panel.w, panel.w);
        let (body, alpha) = frame.pieces.remove(index);
        let neighbor = self.neighbor_offset().round();
        let start = gap.start;
        let end = start + gap.height;
        let prev = start - above.map_or(0., |(_, h)| h);
        let next = end + below.map_or(0., |(_, h)| h);
        // Only the two neighbors follow the pull, by at most half a gap.
        // On wide screens a floating Android card can travel outside the
        // column. Keep its silhouette intact all the way to the screen edge.
        let floating = android_mode() && shade_split(w);
        for (from, to, offset, shift, swiped) in [
            (top, prev, 0., gap.above, false),
            (prev, start, neighbor, gap.above, false),
            (end, next, neighbor, gap.below, false),
            (next, bottom, 0., gap.below, false),
            (start, end, dx, 0., true),
        ] {
            let from = from.max(top);
            let mut height = to.min(bottom) - from;
            if height < 1. {
                continue;
            }
            if !floating && (offset != 0. || (swiped && exiting)) {
                frame.pieces.push((
                    LayerFrame {
                        rounded: body.rounded,
                        buffer: self.shade_surface.as_ref().unwrap().buffer.clone(),
                        loc: (f64::from(panel.x), f64::from(from)).into(),
                        source: None,
                        size: Some((panel.w.round() as i32, height.round() as i32).into()),
                    },
                    alpha,
                ));
            }
            let width = source.w - if floating { 0. } else { offset.abs() };
            if width < 1. {
                continue;
            }
            let (buffer, x, y) = if swiped && exiting {
                let row = self.notice_motion.row.as_ref().unwrap();
                height = if floating {
                    row.source.h.min(bottom - from)
                } else {
                    height.min(row.source.h)
                };
                (&row.buffer, row.source.x, row.source.y)
            } else {
                (&body.buffer, source.x, source.y + from - top - shift)
            };
            frame.pieces.push((
                LayerFrame {
                    rounded: if floating { None } else { body.rounded },
                    buffer: buffer.clone(),
                    source: Some(RectF {
                        x: x + if floating { 0. } else { (-offset).max(0.) },
                        y,
                        w: width,
                        h: height,
                    }),
                    loc: (
                        f64::from(panel.x + if floating { offset } else { offset.max(0.) }),
                        f64::from(from),
                    )
                        .into(),
                    size: Some((width.round() as i32, height.round() as i32).into()),
                },
                if swiped {
                    alpha * (1. - offset.abs() / panel.w)
                } else {
                    alpha
                },
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_return_inherits_velocity_at_each_refresh_rate() {
        let mut shell = Shell::new_pending_icons(vec![], ThemeSpec::default());
        shell.set_reduce_motion(false);
        let mut poses = Vec::new();
        for hz in [30, 60, 90, 120, 144, 165, 240] {
            shell.drag_notice(7, shell.notifications.revision, 54.);
            shell.release_notice_with_velocity(false, -850.);
            let spring = shell.notice_motion.spring.unwrap();
            assert_eq!(spring.value(), 54.);
            assert_eq!(spring.velocity(), -850.);
            let steps = hz / 10;
            for _ in 0..steps {
                shell.tick_notice(1. / hz as f32);
            }
            shell.tick_notice(0.1 - steps as f32 / hz as f32);
            poses.push(shell.notice_offset(7));
            shell.tick_notice(2.);
            assert!(!shell.tick_notice(0.02));
        }
        assert!(poses.iter().all(|v| (v - poses[0]).abs() < 0.001));
    }

    #[test]
    fn notice_no_intermediate_frame_never_leaves_an_exit_or_a_stale_owner() {
        let mut s = Shell::new_pending_icons(vec![], ThemeSpec::default());
        let make = |generation| crate::notifications::Notice {
            id: 8,
            generation,
            ..Default::default()
        };
        s.notifications.items.push(make(1));
        s.drag_notice(8, 0, 130.);
        s.release_notice_with_velocity(true, 980.);
        let mut removed = s.notifications.clone();
        removed.revision += 1;
        removed.items.clear();
        s.set_notifications(removed);
        assert!(s.notice_drag.is_none());
        assert!(!s.tick_notice(0.01));

        // Reusing a numeric ID is safe even if an insertion arrived mid-drag.
        s.notifications.items.push(make(2));
        s.drag_notice(8, 1, 120.);
        let mut more = s.notifications.clone();
        more.revision += 1;
        more.items.push(crate::notifications::Notice {
            id: 9,
            ..Default::default()
        });
        s.set_notifications(more.clone());
        assert_eq!(s.notifications.revision, 1);
        more.items[0] = make(3);
        more.revision += 1;
        s.set_notifications(more);
        assert!(s.notice_drag.is_none());
        s.release_notice_with_velocity(true, 1400.);
        assert_eq!(s.notifications.items[0].generation, 3);
        assert!(s.notice_motion.pending.is_none());
        assert!(!s.tick_notice(0.01));
    }

    #[test]
    fn android_notice_follows_drag_during_shade_reveal() {
        if !config::android_test() {
            return;
        }
        let spec = ThemeSpec::default();
        let mut s = Shell::new_pending_icons(vec![], spec);
        s.notifications.items.push(crate::notifications::Notice {
            id: 5,
            ..Default::default()
        });
        let mut fonts = Fonts::load().unwrap();
        let (w, h) = (1920., 1080.);
        let panel = notification_panel(w, h);
        let dx = 91.;
        s.drag_shade(0.83);
        s.drag_notice(5, s.notifications.revision, dx);
        for p in [0.83, 1.012, 1.] {
            s.quick_settings.snap(p);
            let frame = s.render_quick_settings(
                &spec.light(),
                &mut fonts,
                w,
                h,
                p,
                0.54,
                spec.variant,
                None,
            );
            let (layer, alpha) = frame
                .pieces
                .iter()
                .find(|(piece, _)| {
                    piece.loc.x == f64::from(panel.x + dx)
                        && piece.source.is_some_and(|r| r.w == panel.w)
                })
                .unwrap();
            assert!((0.1..1.).contains(alpha));
            assert_eq!(layer.loc.x as f32, panel.x + dx);
            for (shift, expected) in [(52., None), (170., Some(5))] {
                let point = (f64::from(panel.x + shift), layer.loc.y + 46.).into();
                let local = s.shade_content_point(w, h, point).unwrap();
                assert_eq!(
                    s.notification_hit(w, h, local)
                        .and_then(NotificationHit::card),
                    expected
                );
            }
        }
        s.release_notice_with_velocity(false, -550.);
        s.tick_notice(0.018);
        let spring = s.notice_motion.spring.unwrap();
        s.retune_notice();
        let tuned = s.notice_motion.spring.unwrap();
        assert_eq!(spring.value(), tuned.value());
        assert_eq!(spring.velocity(), tuned.velocity());
        assert!(!s.tick_notice(2.));
    }

    #[test]
    fn android_notice_edge_reflow_preserves_hits_and_cache() {
        if !config::android_test() {
            return;
        }
        let spec = ThemeSpec::default();
        let theme = spec.light();
        let mut fonts = Fonts::load().unwrap();
        for (w, h) in [(1920., 1080.), (720., 420.)] {
            let mut s = Shell::new_pending_icons(vec![], spec);
            s.set_reduce_motion(true);
            s.set_quick_settings_open(true);
            s.notifications_open = !shade_split(w);
            s.set_reduce_motion(false);
            s.notifications.items = (1..=12)
                .map(|id| crate::notifications::Notice {
                    id,
                    generation: id.into(),
                    app: format!("Item {id}"),
                    ..Default::default()
                })
                .collect();
            let step = stride(&s.notifications.items[0]);
            let panel = notification_panel(w, h);
            let top = panel.y + notification_top(w);
            let bottom = panel.bottom() - super::super::notifications::notification_footer_height();
            let x = panel.x + config::design().quick_settings.padding;
            let hit = |s: &Shell, dx, y| {
                s.notification_hit(w, h, (f64::from(x + dx), f64::from(y)).into())
                    .and_then(NotificationHit::card)
            };
            let mut draw = |s: &mut Shell| {
                s.render_quick_settings(&theme, &mut fonts, w, h, 1., 0.54, spec.variant, None)
            };
            let cache = |s: &Shell| {
                let c = if shade_split(w) {
                    &s.notice_layer
                } else {
                    &s.qs_layer
                };
                c.as_ref().unwrap().surface.pixmap.data().as_ptr() as usize
            };
            let mut remove = |s: &mut Shell, id| {
                // Capture the visible crop before releasing, just as a
                // presented drag frame does in render_tablet_shade.
                draw(s);
                assert!(s.notice_motion.row.is_some());
                let mut next = s.notifications.clone();
                next.revision += 1;
                next.items.retain(|n| n.id != id);
                s.release_notice_with_velocity(true, 1200.);
                s.set_notifications(next);
                draw(s);
            };
            s.drag_shade_list(w, h, 54., shade_split(w));
            s.drag_notice(12, 0, 124.);
            assert_eq!(hit(&s, 44., top + 12.), None);
            remove(&mut s, 12);
            assert_eq!(s.notice_scroll_y(w), 0.);
            assert_eq!(hit(&s, 120., top + 12.), None);
            assert_eq!(hit(&s, 120., top + step - 54. + 16.), Some(11));
            s.tick(1.);
            assert_eq!(hit(&s, 120., top + 16.), Some(11));
            s.drag_shade_list(w, h, 9999., shade_split(w));
            let old = s.notice_scroll_y(w);
            s.drag_notice(1, 1, 112.);
            remove(&mut s, 1);
            assert_eq!(s.notice_scroll_y(w), old - step);
            let stable = cache(&s);
            assert_eq!(hit(&s, 120., bottom - 54.), None);
            for _ in 0..18 {
                s.tick(0.01);
                draw(&mut s);
                assert_eq!(cache(&s), stable);
                if let Some(gap) = s.notice_gap(w, h) {
                    let center = gap.start - 54.;
                    if center >= top {
                        assert_eq!(hit(&s, 120., center), Some(2));
                    }
                }
            }
            s.tick(1.);
            assert_eq!(hit(&s, 120., bottom - 54.), Some(2));
        }
    }

    #[test]
    fn android_notice_motion_full_hd() {
        if !config::android_test() {
            return;
        }
        let (w, h) = (1920., 1080.);
        let spec = ThemeSpec::default();
        let mut shell = Shell::new_pending_icons(vec![], spec);
        shell.set_reduce_motion(true);
        shell.set_quick_settings_open(true);
        shell.set_reduce_motion(false);
        shell.notifications.items = (1..=3)
            .map(|id| crate::notifications::Notice {
                id,
                app: format!("App {id}"),
                ..Default::default()
            })
            .collect();
        let panel = notification_panel(w, h);
        let y = panel.y + notification_top(w);
        let hit = |s: &Shell, x, dy| {
            s.notification_hit(w, h, (f64::from(panel.x + x), f64::from(y + dy)).into())
                .and_then(NotificationHit::card)
        };
        let mut fonts = Fonts::load().unwrap();
        let theme = spec.dark();
        let mut draw = |s: &mut Shell| {
            s.render_quick_settings(&theme, &mut fonts, w, h, 1., 0.62, spec.variant, None)
        };
        let rev = shell.notifications.revision;
        assert_eq!(
            hit(&shell, config::design().quick_settings.padding + 1., 1.),
            None
        );
        shell.drag_notice(2, rev, 94.);
        let pull = shell.notice_offset(1);
        assert!(pull > 1. && pull <= 0.5 * material::CARD_GAP);
        assert_eq!(pull, shell.notice_offset(3));
        assert_eq!(
            hit(&shell, config::design().quick_settings.padding + 1., 48.),
            None
        );
        let moved = draw(&mut shell);
        assert_eq!(
            moved
                .pieces
                .iter()
                .filter(|(l, _)| l.loc.x == f64::from(panel.x + pull.round()))
                .count(),
            2
        );
        shell.drag_notice(2, rev, -94.);
        assert_eq!(shell.notice_offset(1), -pull);
        shell.cancel_notice();
        shell.drag_notice(3, rev, 72.);
        draw(&mut shell);
        assert_eq!(hit(&shell, 54., 48.), None);
        shell.release_notice(false);
        assert_eq!(shell.notice_offset(3), 72.);
        shell.tick(0.04);
        let offset = shell.notice_offset(3);
        assert!(offset > 0. && offset < 72.);
        shell.drag_notice(3, rev, 16.);
        assert_eq!(shell.notice_offset(3), offset + 16.);
        shell.release_notice(false);
        shell.tick(1.);
        assert!(shell.notice_drag.is_none());
        assert_eq!(hit(&shell, 54., 48.), Some(3));

        shell.drag_notice(3, rev, -116.);
        draw(&mut shell);
        shell.release_notice(true);
        let mut next = shell.notifications.clone();
        next.items.pop();
        next.revision += 1;
        shell.set_notifications(next);
        assert_eq!(hit(&shell, 150., 48.), None);
        assert_eq!(hit(&shell, 150., 190.), Some(2));
        let crop = |frame: OverlayFrame| {
            frame
                .pieces
                .into_iter()
                .find_map(|(layer, alpha)| {
                    let r = layer.source?;
                    (layer.loc.x < f64::from(panel.x) && r.w == panel.w && alpha < 1.)
                        .then_some((layer.loc.x, r.h))
                })
                .unwrap()
        };
        let initial = crop(draw(&mut shell));
        assert_eq!(initial.0, f64::from(panel.x - 116.));
        shell.tick(0.07);
        let moving = crop(draw(&mut shell));
        assert!(moving.0 < initial.0);
        assert_eq!(moving.1, initial.1);
        let gap = shell.notice_gap(w, h).unwrap().height;
        assert_eq!(hit(&shell, 150., gap + 36.), Some(2));
        shell.tick(1.);
        assert!(shell.notice_drag.is_none());
        assert_eq!(hit(&shell, 150., 48.), Some(2));

        // A concurrent replacement must never inherit an outgoing crop.
        shell.drag_notice(2, rev + 1, 110.);
        draw(&mut shell);
        shell.release_notice(true);
        let mut replacement = shell.notifications.clone();
        replacement.items.last_mut().unwrap().generation += 1;
        replacement.revision += 1;
        shell.set_notifications(replacement);
        assert!(shell.notice_drag.is_none());

        shell.drag_notice(2, rev + 2, 45.);
        shell.release_notice(false);
        shell.set_reduce_motion(true);
        assert!(shell.notice_drag.is_none());
        shell.drag_notice(2, rev + 2, 45.);
        shell.release_notice(false);
        assert!(shell.notice_drag.is_none());
    }
}
