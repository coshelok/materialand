//! A disclosure changes the space between two native-size crops. Keep the
//! same pixels for the rows that move, including a partial row at either
//! edge. Only an explicit user action can animate a removed notification.
use super::notifications::stride;
use super::*;
use crate::notifications::Snapshot;

#[derive(Default)]
pub(super) struct Stack {
    last: Option<Page>,
    change: Option<Change>,
}

struct Page {
    panel: RectF,
    theme: u64,
    media: u64,
    scroll: f32,
    header: LayerFrame,
    body: LayerFrame,
    footer: LayerFrame,
}

struct Change {
    before: Page,
    scroll: f32,
    motion: Spring,
    kind: Kind,
}

enum Kind {
    Rows {
        hit: NotificationHit,
        start: f32,
        extent: f32,
        row_height: f32,
        opening: bool,
    },
    Clear(Vec<(f32, f32)>),
}

struct Bands {
    start: f32,
    end: f32,
    above: f32,
    children: f32,
    below: f32,
}

impl Change {
    fn bands(&self) -> Option<Bands> {
        let Kind::Rows {
            start,
            extent,
            opening,
            ..
        } = self.kind
        else {
            return None;
        };
        let visible = self.motion.value().clamp(0., 1.);
        let remaining = if opening { 1. - visible } else { visible };
        let above = ((self.scroll - self.before.scroll) * remaining).round();
        // Even a hundred-message group only unfolds the visible portion.
        // Its off-screen tail still counts for hit testing the rows below.
        let expanded_start = start
            - if opening {
                self.scroll
            } else {
                self.before.scroll
            };
        let available = (self.before.body.source.unwrap().h - expanded_start).max(0.);
        let reveal = extent.min(available);
        let start = start - self.scroll + above;
        let shown = (reveal * visible).round();
        Some(Bands {
            start,
            end: start + shown,
            above,
            children: start + shown - (expanded_start + reveal),
            below: above + shown - if opening { extent } else { 0. },
        })
    }

    fn paint(&self, frame: &mut OverlayFrame) {
        let value = self.motion.value().clamp(0., 1.);
        let old = &self.before;
        if let Kind::Clear(rows) = &self.kind {
            let p = 1. - value;
            for (_, alpha) in &mut frame.pieces {
                *alpha *= crate::motion::smooth_opacity((p - 0.5) * 2.);
            }
            let fade = crate::motion::smooth_opacity(1. - 2. * p);
            frame.pieces.push((old.header.clone(), fade));
            frame.pieces.push((old.footer.clone(), fade));
            for (i, &(y, height)) in rows.iter().rev().enumerate() {
                let delay = i as f32 * 0.36 / rows.len() as f32;
                let phase = ((p - delay) / 0.64).clamp(0., 1.);
                let dx = old.panel.w * 0.54 * phase * phase;
                band(frame, &old.body, y, y + height, 0., dx, 1. - phase);
            }
            return;
        }
        let Some(b) = self.bands() else { return };
        let (body, _) = frame.pieces.remove(1);
        let height = body.source.unwrap().h;
        band(frame, &body, 0., b.start, b.above, 0., 1.);
        if let Kind::Rows {
            start,
            opening: true,
            ..
        } = self.kind
        {
            // A long expansion may push all remaining rows out of the
            // new viewport. The old crop has their complete visible pixels.
            band(
                frame,
                &old.body,
                b.end,
                height,
                b.end - (start - old.scroll),
                0.,
                1.,
            );
        } else {
            band(frame, &body, b.end, height, b.below, 0., 1.);
        }
        match self.kind {
            Kind::Rows { opening: true, .. } => {
                band(
                    frame,
                    &body,
                    b.start,
                    b.end,
                    b.children,
                    0.,
                    crate::motion::smooth_opacity(value),
                );
            }
            Kind::Rows {
                hit: NotificationHit::Dismiss(_),
                start,
                row_height,
                ..
            } => {
                let dx = (1. - value) * old.panel.w * 0.6;
                let shift = b.start - (start - old.scroll);
                band(
                    frame,
                    &old.body,
                    b.start,
                    b.start + row_height,
                    shift,
                    dx,
                    value,
                );
            }
            Kind::Rows { .. } => {
                band(
                    frame,
                    &old.body,
                    b.start,
                    b.end,
                    b.children,
                    0.,
                    crate::motion::smooth_opacity(value),
                );
            }
            Kind::Clear(_) => unreachable!(),
        }
    }
}

/// Coordinates relative to the body, excluding the fixed header and footer.
fn band(
    frame: &mut OverlayFrame,
    body: &LayerFrame,
    from: f32,
    to: f32,
    shift: f32,
    dx: f32,
    alpha: f32,
) {
    let src = body.source.unwrap();
    let y = from.max(0.).max(shift);
    let h = to.min(src.h).min(src.h + shift) - y;
    if h < 1. || alpha <= 0.001 {
        return;
    }
    let mut layer = body.clone();
    layer.rounded = None;
    layer.loc.x += f64::from(dx.round());
    layer.loc.y += f64::from(y);
    layer.source = Some(RectF {
        y: src.y + y - shift,
        h,
        ..src
    });
    layer.size = Some((src.w.round() as i32, h.round() as i32).into());
    frame.pieces.push((layer, alpha));
}

impl Stack {
    pub(super) fn retune(&mut self, model: Spring) {
        if let Some(change) = &mut self.change {
            change.motion.retune(model);
        }
    }

    pub(super) fn unmap(&self, y: f32) -> Option<f32> {
        let Some(change) = &self.change else {
            return Some(y);
        };
        let b = change.bands()?;
        if y >= b.end {
            Some(y - b.below)
        } else if y < b.start {
            Some(y - b.above)
        } else if matches!(change.kind, Kind::Rows { opening: true, .. }) {
            Some(y - b.children)
        } else {
            None
        }
    }

    pub(super) fn tick(&mut self, dt: f32) -> bool {
        let Some(change) = &mut self.change else {
            return false;
        };
        if !change.motion.step(dt) || (change.motion.value() - change.motion.target()).abs() < 0.001
        {
            self.change = None;
        }
        true
    }
}

impl Shell {
    pub(super) fn present_notice_stack(
        &mut self,
        frame: &mut OverlayFrame,
        panel: RectF,
        theme: u64,
        progress: f32,
    ) {
        if !android_mode()
            || self.reduce_motion
            || progress != 1.
            || self.notice_drag.is_some()
            || frame.pieces.len() != 3
        {
            self.notice_stack = Stack::default();
            return;
        }
        let stack = &mut self.notice_stack;
        let scroll = self.notice_scroll.value();
        let same = |page: &Page| {
            page.panel == panel && page.theme == theme && page.media == self.media_revision
        };
        if !self.notifications.items.is_empty()
            && !stack
                .last
                .as_ref()
                .is_some_and(|p| same(p) && p.scroll == scroll)
        {
            stack.last = Some(Page {
                panel,
                theme,
                media: self.media_revision,
                scroll,
                header: frame.pieces[0].0.clone(),
                body: frame.pieces[1].0.clone(),
                footer: frame.pieces[2].0.clone(),
            });
        }
        if let Some(change) = &stack.change {
            if same(&change.before) && scroll == change.scroll {
                change.paint(frame);
            } else {
                stack.change = None;
            }
        }
    }

    pub(crate) fn apply_notice_action(
        &mut self,
        w: f32,
        h: f32,
        hit: NotificationHit,
        next: Snapshot,
    ) {
        use NotificationHit::*;
        let mut stack = std::mem::take(&mut self.notice_stack);
        let Some(before) = stack.last.take().filter(|p| {
            matches!(hit, Clear | Group(_) | Dismiss(_))
                && !self.reduce_motion
                && self.quick_settings_open
                && self.notice_drag.is_none()
                && p.media == self.media_revision
                && p.panel == notification_panel(w, h)
                && p.scroll == self.notice_scroll.value()
                && (if hit == Clear {
                    next.items.is_empty()
                } else {
                    next.revision == self.notifications.revision.wrapping_add(1)
                })
        }) else {
            self.set_notifications(next);
            return;
        };
        let mut start = self.media_height();
        let mut anchor = None;
        let mut rows = Vec::new();
        for n in self.notifications.items.iter().rev() {
            let step = stride(n);
            if Some(n.id) == hit.card() {
                anchor = Some((
                    if matches!(hit, Group(_)) {
                        start + step
                    } else {
                        start
                    },
                    step,
                ));
            }
            let y = start - before.scroll;
            if y + step > 0. && y < before.body.source.unwrap().h {
                rows.push((y, step));
            }
            start += step;
        }
        self.set_notifications(next);
        self.clamp_shade_scroll(w, h);
        let after = self.media_height() + self.notifications.items.iter().map(stride).sum::<f32>();
        let opening = after > start;
        let kind = if self.empty_notice_column() {
            Kind::Clear(rows)
        } else if let Some((anchor, row_height)) = anchor.filter(|_| start != after) {
            Kind::Rows {
                hit,
                start: anchor,
                extent: (after - start).abs(),
                row_height,
                opening,
            }
        } else {
            return;
        };
        let mut motion = stack
            .change
            .filter(|old| matches!(old.kind, Kind::Rows { hit: prev, .. } if prev == hit))
            .map(|old| old.motion)
            .unwrap_or_else(|| {
                Spring::spatial(if opening { 0. } else { 1. })
                    .scaled(config::design().motion.notification_speed)
            });
        motion.set_target(if opening { 1. } else { 0. });
        self.notice_stack.change = Some(Change {
            before,
            motion,
            kind,
            scroll: self.notice_scroll.value(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::Notice;

    fn sample(revision: u64, count: u32, collapsed: bool) -> Snapshot {
        let mut items = vec![Notice {
            app: "Other".into(),
            id: 1,
            ..Default::default()
        }];
        for i in (0..if collapsed { 1 } else { count }).rev() {
            items.push(Notice {
                id: count + 1 - i,
                app: "Test".into(),
                group_size: count as usize,
                group_index: i as usize,
                collapsed,
                ..Default::default()
            });
        }
        Snapshot {
            revision,
            items,
            available: true,
            ..Default::default()
        }
    }

    #[test]
    fn android_notice_fold_follows_the_visible_rows_and_reverses() {
        if !config::android_test() {
            return;
        }
        let (w, h) = (1920., 1080.);
        let spec = ThemeSpec::default();
        let mut fonts = Fonts::load().unwrap();
        let mut draw = |s: &mut Shell| {
            s.render_quick_settings(&spec.dark(), &mut fonts, w, h, 1., 0.5, spec.variant, None)
        };
        let r = notification_panel(w, h);
        for count in [2, 100] {
            let mut s = Shell::new_pending_icons(vec![], spec);
            s.set_reduce_motion(true);
            s.set_quick_settings_open(true);
            s.set_reduce_motion(false);
            s.set_notifications(sample(1, count, false));
            let toggle = NotificationHit::Group(count + 1);
            draw(&mut s);
            s.apply_notice_action(w, h, toggle, sample(2, count, true));
            s.tick(0.081);
            draw(&mut s);
            let bounds = |s: &Shell| s.notice_stack.change.as_ref().unwrap().bands().unwrap();
            let hit = |s: &Shell, y: f32| {
                s.notification_hit(
                    w,
                    h,
                    (
                        f64::from(r.x + 150.),
                        f64::from(r.y + notification_top(w) + y),
                    )
                        .into(),
                )
                .and_then(NotificationHit::card)
            };
            let gap = bounds(&s);
            assert!(gap.end > gap.start && gap.end < 550.);
            assert_eq!(hit(&s, gap.start + 1.), None);
            assert_eq!(hit(&s, gap.end + 34.), Some(1));
            s.apply_notice_action(w, h, toggle, sample(3, count, false));
            assert_eq!(gap.end, bounds(&s).end);
            assert_eq!(hit(&s, gap.end + 34.), Some(1));
            draw(&mut s);
            s.tick(1.);
            assert_eq!(hit(&s, gap.start + 40.), Some(count));
            s.apply_notice_action(w, h, NotificationHit::Clear, Snapshot::default());
            assert!(s.notice_stack.change.is_some());
            assert!(s.notifications.items.is_empty());
            s.set_notifications(sample(5, 2, true));
            assert!(s.notice_stack.change.is_none());
            assert_eq!(hit(&s, 28.), Some(3));
        }
    }

    #[test]
    fn android_notice_dismissal_keeps_a_promoted_child_with_its_group() {
        if !config::android_test() {
            return;
        }
        let mut s = Shell::new_pending_icons(vec![], ThemeSpec::default());
        s.set_quick_settings_open(true);
        s.set_notifications(sample(1, 2, false));
        let mut next = sample(2, 1, false);
        next.items.reverse();
        s.set_notifications(next);
        assert_eq!(s.notifications.items.last().unwrap().id, 2);
        let mut arrival = sample(3, 1, false);
        arrival.items.reverse();
        arrival.items.last_mut().unwrap().generation = 3;
        s.set_notifications(arrival);
        assert_eq!(s.notifications.items.last().unwrap().id, 1);
    }
}
