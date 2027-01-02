//! Shared Recents geometry. The desktop endpoint keeps moving beneath a
//! gesture. Reversing the gesture never swaps in a different window pose.
use super::*;
use crate::shell::RoundedClip;

/// Keep geometry only. Rendering still samples the live client tree.
/// Home hands off all cards together, including a half-open carousel.
#[derive(Clone, Copy)]
pub(super) struct HomeExit {
    pose: WindowPose,
    progress: f32,
    stack: usize,
    rejoin_at: f32,
}

impl HomeExit {
    pub(super) fn reopen(&mut self, progress: f32) {
        // A pan can keep settling while the live preview recedes. Blend
        // back towards that moving camera over the entire remaining path.
        self.rejoin_at = self.rejoin_at.min(progress);
    }

    fn sample(self, regular: WindowPose, progress: f32, minimized: bool) -> WindowPose {
        // Reopening first retraces the receding card. Above the interrupted
        // progress hand it back to the current camera and client geometry.
        let t = (progress / self.progress).clamp(0., 1.);
        let join = if minimized {
            self.rejoin_at
        } else {
            self.progress
        };
        let reveal = if !minimized && progress <= self.progress {
            // The chosen card becomes a desktop window again.
            crate::motion::smooth_opacity(1. - t)
        } else if progress > join {
            crate::motion::smooth_opacity((progress - join) / (1. - join))
        } else {
            0.
        };
        if reveal == 1. {
            return regular;
        }
        let mut start = self.pose;
        if minimized {
            start = retreat(start, 1. - t);
            start.alpha *= crate::motion::smooth_opacity(t);
        }
        let visible = interpolate_frame(start.visible_rect(), regular.visible_rect(), reveal);
        let radius = |p: WindowPose| p.clip.map_or(0., |c| c.radius);
        let alpha = start.alpha;
        let mut pose = WindowPose::cover(
            regular.source,
            visible,
            alpha + (regular.alpha - alpha) * reveal,
        );
        pose.clip = Some(RoundedClip {
            rect: visible,
            radius: radius(start) + (radius(regular) - radius(start)) * reveal,
        });
        pose
    }
}

/// A returned task steps back in depth around its own center. Keep the
/// silhouette rounded and lift it slightly as Home comes into focus.
fn retreat(mut pose: WindowPose, amount: f32) -> WindowPose {
    let area = pose.visible_rect();
    let scale = 1. - 0.14 * amount;
    let rect = RectF {
        x: area.x + area.w * (1. - scale) * 0.5,
        y: area.y + area.h * (1. - scale) * 0.5 - area.h.min(600.) * 0.04 * amount,
        w: area.w * scale,
        h: area.h * scale,
    };
    let radius = pose.clip.map_or(0., |clip| clip.radius) * scale;
    pose = WindowPose::cover(pose.source, rect, pose.alpha);
    pose.clip = Some(RoundedClip { rect, radius });
    pose
}

impl State {
    pub(crate) fn capture_recents_home(&mut self) -> bool {
        let progress = self.overview.progress();
        if !shell::android_mode() || self.shell.reduce_motion || progress == 0. {
            return false;
        }
        let w = self.display.size.w as f32;
        let h = self.display.size.h as f32;
        for (stack, index) in self.overview_order().into_iter().enumerate() {
            if self.overview.open
                || self.overview.items[index].home_exit.is_none()
                || !self
                    .window_props(&self.overview.items[index].window)
                    .minimized
            {
                let pose = self.overview_pose(w, h, index);
                self.overview.items[index].home_exit = Some(HomeExit {
                    pose,
                    progress,
                    stack,
                    rejoin_at: 1.,
                });
            }
        }
        true
    }

    /// Reversing Home and selecting a card before the carousel settles
    /// must keep the actual displayed contour when the client is remapped.
    pub(in crate::desktop) fn capture_restored_card(&mut self, window: &Window) -> bool {
        let progress = self.overview.progress();
        if !self.overview.visible() || self.shell.reduce_motion || progress == 0. {
            return false;
        }
        let Some(index) = self
            .overview
            .items
            .iter()
            .position(|item| &item.window == window && item.home_exit.is_some())
        else {
            return false;
        };
        let pose = self.overview_pose(
            self.display.size.w as f32,
            self.display.size.h as f32,
            index,
        );
        if let Some(exit) = &mut self.overview.items[index].home_exit {
            exit.pose = pose;
            exit.progress = progress;
            exit.rejoin_at = progress;
        }
        true
    }

    /// MRU chooses the slots, desktop stacking chooses the overlap order.
    pub(crate) fn overview_order(&self) -> Vec<usize> {
        let items = &self.overview.items;
        if items.len() <= 1 {
            return (0..items.len()).collect();
        }
        if items.iter().all(|i| i.home_exit.is_some()) {
            let mut order: Vec<_> = (0..items.len()).collect();
            order.sort_unstable_by_key(|&i| items[i].home_exit.unwrap().stack);
            return order;
        }
        // Match graphics/windows.rs. Departures follow windows.order
        // above the stack. Already hidden clients fade in behind it.
        #[expect(
            clippy::mutable_key_type,
            reason = "Smithay Window hashes and compares only its immutable ID"
        )]
        let mut slots: HashMap<_, _> = items
            .iter()
            .enumerate()
            .map(|(index, item)| (&item.window, index))
            .collect();
        let mut order = Vec::with_capacity(items.len());
        if items.iter().any(|item| item.departing) {
            for window in self.windows.order.iter().rev() {
                if let Some(&index) = slots.get(window) {
                    if items[index].departing && self.window_props(window).minimized {
                        order.push(index);
                        slots.remove(window);
                    }
                }
            }
        }
        order.extend(
            self.windows
                .space
                .elements()
                .rev()
                .filter_map(|window| slots.remove(window)),
        );
        if !slots.is_empty() {
            order.extend(
                (0..items.len())
                    .rev()
                    .filter(|&i| slots.contains_key(&items[i].window)),
            );
        }
        order.reverse();
        if shell::android_mode() && items.iter().any(|i| i.motion.offset() != 0.) {
            // A card from the second row has to fly over the first row.
            // Reuse the same order for input and for a mid-swipe Home exit.
            order.sort_by_key(|&i| items[i].motion.offset() != 0.);
        }
        order
    }

    pub(crate) fn overview_pose(&self, w: f32, h: f32, index: usize) -> WindowPose {
        let item = &self.overview.items[index];
        let source = self.overview_frame(&item.window);
        let mut card = self.overview.card(w, h, index);
        let offset = self.overview.card_offset(index);
        card.y -= offset;
        // Hold the preview aspect stable across configure/commit. The actual
        // buffer uniformly covers that contour even if its aspect has changed.
        let reference = item.origin.source;
        let scale = (card.w / reference.w.max(1.)).min(card.h / reference.h.max(1.));
        let preview = RectF {
            x: card.x + (card.w - reference.w * scale) / 2.,
            y: card.y + (card.h - reference.h * scale) / 2.,
            w: (reference.w * scale).max(1.),
            h: (reference.h * scale).max(1.),
        };
        let start = self.overview_endpoint(&item.window, source, preview);
        let radius = config::design().overview.card_radius * card.w
            / self.overview.card_size(w, h).0.max(1.);
        let pose = card_pose(
            start,
            preview,
            offset,
            radius,
            self.overview.motion_progress(),
        );
        if !shell::android_mode() {
            return pose;
        }
        let progress = self.overview.progress();
        if let Some(exit) = item.home_exit {
            return exit.sample(pose, progress, self.window_props(&item.window).minimized);
        }
        // Already on Home (gesture, Back or toggle). Reveal from the
        // same depth as an explicit Home exit, without moving a live app.
        let amount = (1. - endpoint_weight(start.alpha, progress)) * (1. - progress);
        if amount > 0. {
            retreat(pose, amount)
        } else {
            pose
        }
    }

    fn overview_endpoint(&self, window: &Window, source: RectF, slot: RectF) -> WindowPose {
        if !self.window_props(window).minimized {
            return self.desktop_window_pose(window, source);
        }
        // A suspended client can commit a different aspect. Keep its
        // moving contour but cover it with the current client geometry.
        if let Some((_, pose)) = self.shell.departure_pose(window) {
            return WindowPose { source, ..pose };
        }
        let mut hidden = WindowPose::cover(source, slot, 0.);
        hidden.clip = Some(RoundedClip {
            rect: slot,
            radius: 0.,
        });
        hidden
    }

    /// The cached desktop card includes its identity and footer. Transform
    /// that texture from a local origin so the inverse also returns local pixels.
    pub(crate) fn overview_chrome_pose(&self, w: f32, h: f32, index: usize) -> WindowPose {
        let item = &self.overview.items[index];
        let offset = item.motion.offset();
        let mut card = self.overview.card(w, h, index);
        card.y -= offset;
        let start = self.overview_endpoint(&item.window, self.overview_frame(&item.window), card);
        let from = interpolate_frame(
            card,
            start.visible_rect(),
            endpoint_weight(start.alpha, self.overview.progress()),
        );
        chrome_pose(
            from,
            card,
            self.overview.card_size(w, h),
            offset,
            self.overview.motion_progress(),
        )
    }

    pub fn overview_hit(&self, w: f32, h: f32, p: Point<f64, Logical>) -> Option<OverviewHit> {
        let overview = &self.overview;
        let android = shell::android_mode();
        // Keep the command strip inert until its controls are visible.
        if android && crate::motion::smooth_opacity(overview.progress()) >= 0.25 {
            if let Some(hit) = overview.carousel_control(w, h, p) {
                return Some(hit);
            }
        }
        for index in self.overview_order().into_iter().rev() {
            let pose = self.overview_pose(w, h, index);
            // The live surface is painted over its own chrome. A covered
            // footer cannot intercept a click through the moving client.
            let action = if pose.alpha > 0.01 && pose.covers(p, |_| false) {
                Some(
                    if android
                        && overview.pending_split.is_none()
                        && crate::motion::smooth_opacity(overview.progress()) >= 0.5
                        && Carousel::badge(pose.visible_rect())
                            .is_some_and(|r| r.contains_rounded(p, r.h / 2.))
                    {
                        OverviewAction::Options
                    } else {
                        OverviewAction::Select
                    },
                )
            } else if !android {
                chrome_hit(self.overview_chrome_pose(w, h, index), p)
            } else {
                None
            };
            if let Some(action) = action {
                return (!overview.items[index].motion.dismissing())
                    .then_some(OverviewHit { index, action });
            }
        }
        None
    }
}

fn chrome_pose(
    from: RectF,
    card: RectF,
    size: (f32, f32),
    offset: f32,
    progress: f32,
) -> WindowPose {
    let d = &config::design().overview;
    let scale = card.w / size.0.max(1.);
    let source = RectF {
        x: 0.,
        y: 0.,
        w: size.0,
        h: size.1 + d.app_header_height + d.footer_height,
    };
    let full = RectF {
        x: card.x,
        y: card.y - d.app_header_height * scale,
        w: card.w,
        h: source.h * scale,
    };
    let t = WindowPose::spatial_progress(progress, from, full);
    let mut target = interpolate_frame(from, full, t);
    target.y += offset;
    WindowPose {
        source,
        target,
        alpha: progress.clamp(0., 1.),
        clip: None,
    }
}

fn chrome_hit(pose: WindowPose, p: Point<f64, Logical>) -> Option<OverviewAction> {
    if pose.alpha < 0.25 {
        return None;
    }
    let local = pose.source_point(p)?;
    if !pose.source.contains(local) {
        return None;
    }
    let footer = pose.source.h - config::design().overview.footer_height;
    if local.y >= f64::from(footer) {
        let button = (local.x, local.y - f64::from(footer)).into();
        Some(footer_action(pose.source.w, button))
    } else {
        Some(OverviewAction::Select)
    }
}

/// At handoff keep the exact live pose, even for an almost faded window.
/// During reveal its contribution smoothly vanishes as alpha approaches
/// zero. Retiring the departure or reversing it then needs no extra snapshot.
fn endpoint_weight(alpha: f32, progress: f32) -> f32 {
    let extra = (1. - alpha) * progress.clamp(0., 1.);
    if extra <= 0. {
        return 1.;
    }
    crate::motion::smooth_opacity(alpha / (alpha + extra))
}

pub(crate) fn card_pose(
    start: WindowPose,
    preview: RectF,
    offset: f32,
    radius: f32,
    progress: f32,
) -> WindowPose {
    let t = progress.clamp(0., 1.);
    let weight = endpoint_weight(start.alpha, t);
    let from = interpolate_frame(preview, start.visible_rect(), weight);
    let spatial = WindowPose::spatial_progress(progress, from, preview);
    let mut rect = interpolate_frame(from, preview, spatial);
    rect.y += offset;
    let alpha = start.alpha + (1. - start.alpha) * crate::motion::smooth_opacity(t);
    let mut pose = WindowPose::cover(start.source, rect, alpha);
    let start_radius = weight * start.clip.map_or(0., |c| c.radius);
    if t > 0. || start.clip.is_some() {
        pose.clip = Some(RoundedClip {
            rect,
            radius: start_radius * (1. - t) + radius * t,
        });
    }
    pose
}

pub(crate) fn interpolate_frame(from: RectF, to: RectF, t: f32) -> RectF {
    // Interpolate around the destination to land exactly on fractional bounds.
    let lerp = |a: f32, b: f32| if t == 0. { a } else { b + (a - b) * (1. - t) };
    RectF {
        x: lerp(from.x, to.x),
        y: lerp(from.y, to.y),
        w: lerp(from.w, to.w).max(1.),
        h: lerp(from.h, to.h).max(1.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_exit_recedes_without_expanding_then_rejoins_a_moving_camera() {
        let desktop = RectF {
            x: 0.,
            y: 38.,
            w: 1920.,
            h: 960.,
        };
        let slot = RectF {
            x: 621.,
            y: 196.,
            w: 690.,
            h: 578.,
        };
        let regular = WindowPose::cover(desktop, desktop, 1.);
        for progress in [0.19, 0.63, 1.] {
            let pose = card_pose(regular, slot, -37., 32., progress);
            let mut exit = HomeExit {
                pose,
                progress,
                stack: 0,
                rejoin_at: 1.,
            };
            let first = exit.sample(regular, progress, true);
            assert_eq!(first.visible_rect(), pose.visible_rect());
            assert_eq!(first.clip.unwrap().radius, pose.clip.unwrap().radius);
            assert_eq!(first.alpha, pose.alpha);
            let mut last = first;
            for step in (0..100).rev() {
                let frame = exit.sample(regular, progress * step as f32 / 100., true);
                let r = frame.visible_rect();
                let previous = last.visible_rect();
                assert!(r.w < previous.w && r.h < previous.h);
                assert!(r.y + 0.5 * r.h <= previous.y + 0.5 * previous.h);
                assert!(frame.alpha <= last.alpha);
                assert!((frame.target.w / frame.target.h - 2.).abs() < 0.0001);
                last = frame;
            }
            assert_eq!(last.alpha, 0.);

            let reversal = 0.43 * progress;
            let before = exit.sample(regular, reversal, true);
            exit.reopen(reversal);
            let next_slot = RectF { x: 721., ..slot };
            let camera = card_pose(regular, next_slot, 0., 32., 1.);
            let after = exit.sample(camera, reversal, true);
            assert_eq!(before.visible_rect(), after.visible_rect());
            assert_eq!(before.alpha, after.alpha);
            let end = exit.sample(camera, 1., true);
            assert_eq!(end.visible_rect(), next_slot);
            assert_eq!(end.alpha, 1.);

            // Selecting before re-entry has finished must begin at this
            // exact crop, even if the client now supplies a portrait buffer.
            let mut late = WindowPose::cover(RectF { w: 410., ..desktop }, desktop, 1.);
            late.clip = Some(RoundedClip {
                rect: desktop,
                radius: 8.,
            });
            let restored = HomeExit {
                pose: before,
                progress: reversal,
                ..exit
            };
            let selected = restored.sample(late, reversal, false);
            assert_eq!(selected.visible_rect(), before.visible_rect());
            assert_eq!(selected.alpha, before.alpha);
            assert!((selected.target.w / selected.target.h - 410. / 960.).abs() < 0.0001);
            assert_eq!(restored.sample(late, 0., false).visible_rect(), desktop);
        }
    }

    #[test]
    fn desktop_recents_footer_follows_the_moving_texture_in_both_axes() {
        let source = RectF {
            x: 87.,
            y: 40.,
            w: 570.,
            h: 890.,
        };
        let card = RectF {
            x: 765.4,
            y: 388.3,
            w: 425.,
            h: 255.,
        };
        for progress in [0., 0.12, 0.55, 1., 1.08] {
            let pose = chrome_pose(source, card, (500., 300.), -42., progress);
            let d = &config::design().overview;
            for (button, action) in shell::recent_action_rects(500.)
                .into_iter()
                .zip([OverviewAction::Split, OverviewAction::Close])
            {
                let x = button.x + button.w * 0.5;
                let y = pose.source.h - d.footer_height + button.y + button.h * 0.5;
                let point = (
                    f64::from(pose.target.x.round() + x * pose.target.w / pose.source.w),
                    f64::from(pose.target.y.round() + y * pose.target.h / pose.source.h),
                )
                    .into();
                assert_eq!(
                    chrome_hit(pose, point),
                    (progress >= 0.25).then_some(action)
                );
            }
        }
    }

    #[test]
    fn recents_uses_the_visible_crop_and_preserves_a_moving_entrance_on_reversal() {
        let icon = RectF {
            x: 90.,
            y: 920.,
            w: 72.,
            h: 72.,
        };
        let preview = RectF {
            x: 380.,
            y: 151.,
            w: 1160.,
            h: 618.,
        };
        for source in [
            RectF {
                x: 0.,
                y: 36.,
                w: 1920.,
                h: 910.,
            },
            RectF {
                x: 670.,
                y: 56.,
                w: 400.,
                h: 890.,
            },
        ] {
            let mut opening = WindowPose::cover(source, icon, 0.21);
            opening.clip = Some(RoundedClip {
                rect: icon,
                radius: 34.,
            });
            let handoff = card_pose(opening, preview, 0., 32., 0.);
            assert_eq!(handoff.visible_rect(), icon);
            assert_eq!(handoff.target, opening.target);
            assert_eq!(handoff.alpha, opening.alpha);
            assert_eq!(handoff.clip.unwrap().radius, 34.);
            let mut spring = Spring::at(0., 180., 0.72);
            spring.set_target(1.);
            spring.step(0.083);
            let sample = |s: &Spring| card_pose(opening, preview, -12., 32., s.value());
            let mut reversed = spring;
            reversed.set_panel_target(false, 180., 0.72);
            let before = sample(&spring);
            let after = sample(&reversed);
            assert_eq!(after.visible_rect(), before.visible_rect());
            assert_eq!(after.alpha, before.alpha);
            spring.step(0.0001);
            reversed.step(0.0001);
            assert!(
                (sample(&spring).visible_rect().w - sample(&reversed).visible_rect().w).abs()
                    < 0.005
            );
            let end = card_pose(opening, preview, 0., 32., 1.);
            assert_eq!(end.visible_rect(), preview);
            assert!((end.target.w / end.target.h - source.w / source.h).abs() < 0.0001);
            assert_eq!(end.alpha, 1.);
            assert!(!end.covers((380., 151.).into(), |_| true));
            assert!(end.covers((420., 191.).into(), |_| false));
        }
    }

    #[test]
    fn recents_handoff_preserves_minimize_and_retiring_the_departure_is_continuous() {
        let source = RectF {
            x: 90.,
            y: 76.,
            w: 730.,
            h: 890.,
        };
        let icon = RectF {
            x: 881.,
            y: 910.,
            w: 62.,
            h: 62.,
        };
        let preview = RectF {
            x: 715.,
            y: 97.,
            w: 490.,
            h: 580.,
        };
        let departure = |a| {
            let mut pose = WindowPose::cover(source, icon, a);
            pose.clip = Some(RoundedClip {
                rect: icon,
                radius: 30.,
            });
            pose
        };
        for alpha in [0.001, 0.1, 0.6, 1.] {
            let start = card_pose(departure(alpha), preview, 0., 32., 0.);
            assert_eq!(start.visible_rect(), icon);
            assert_eq!(start.clip.unwrap().radius, 30.);
            assert_eq!(start.alpha, alpha);
        }
        let mut hidden = WindowPose::cover(source, preview, 0.);
        hidden.clip = Some(RoundedClip {
            rect: preview,
            radius: 0.,
        });
        for progress in [0.015, 0.12, 0.42, 0.9, 1., 1.02] {
            let sample = |start| card_pose(start, preview, -12., 32., progress);
            let after = sample(hidden);
            // The same limits apply when the opening endpoint is restored
            // from zero opacity instead of retiring the departing surface.
            for alpha in [0., 0.00001] {
                let before = sample(departure(alpha));
                assert!((before.visible_rect().x - after.visible_rect().x).abs() < 0.001);
                assert!((before.visible_rect().y - after.visible_rect().y).abs() < 0.001);
                assert!((before.target.w - after.target.w).abs() < 0.001);
                assert!((before.target.h - after.target.h).abs() < 0.001);
                assert!((before.alpha - after.alpha).abs() < 0.00002);
                assert!((before.clip.unwrap().radius - after.clip.unwrap().radius).abs() < 0.001);
            }
        }
    }

    #[test]
    fn recents_rebound_is_bounded_even_for_distant_slots() {
        let frame = RectF {
            x: 0.,
            y: 0.,
            w: 1920.,
            h: 1080.,
        };
        let from = WindowPose::cover(frame, frame, 1.);
        for x in [-12000., 400., 8000.] {
            let card = RectF {
                x,
                y: 140.,
                w: 320.,
                h: 800.,
            };
            let rebound = card_pose(from, card, 0., 36., 1.5);
            let r = rebound.visible_rect();
            assert!((r.x - card.x).abs() <= 8.01);
            assert!((r.right() - card.right()).abs() <= 8.01);
            assert!((r.bottom() - card.bottom()).abs() <= 8.01);
            assert_eq!(rebound.alpha, 1.);
        }
    }
}
