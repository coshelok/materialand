//! The page opens through the visible Style tile. The two native-size
//! rasters stay put while a shared rounded mask exposes the detail page.
use super::*;

/// Style has its own identity in the keyboard/hover order, but it does not
/// have a device switch or a persisted QuickAction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ShadeTile {
    Control(QuickAction),
    Style,
}

pub(super) struct StyleMotion {
    pub(super) tile: Option<(u64, MemoryRenderBuffer)>,
    progress: Spring,
    /// Offset of the endpoint that does not currently own scroll input.
    other_scroll: f32,
}

pub(super) fn reveal_spring() -> Spring {
    let motion = &config::design().motion;
    // A clip has no pixels to expose beyond its destination.
    Spring::at(0., motion.sheet_stiffness, motion.sheet_damping.max(1.)).scaled(motion.shade_speed)
}

impl Default for StyleMotion {
    fn default() -> Self {
        Self {
            tile: None,
            progress: reveal_spring(),
            other_scroll: 0.,
        }
    }
}

impl StyleMotion {
    pub(super) fn settled(&self) -> bool {
        self.progress.settled()
    }
    pub(super) fn retune(&mut self) {
        self.progress.retune(reveal_spring());
    }

    pub(super) fn finish(&mut self) {
        self.progress.finish();
    }

    pub(super) fn tick(&mut self, dt: f32) -> bool {
        self.progress.step(dt)
    }
}

pub(super) struct Reveal {
    pub clip: RoundedClip,
    pub opacity: f32,
    pub root_scroll: f32,
    pub style_scroll: f32,
}

pub(super) fn visible_clip(mut inner: RoundedClip, parent: RectF) -> Option<RoundedClip> {
    inner.rect.h = inner.rect.h.min(parent.bottom() - inner.rect.y);
    (inner.rect.h > 0.).then_some(inner)
}

impl Shell {
    #[cfg(feature = "inspection")]
    pub(crate) fn style_progress(&self) -> f32 {
        self.style_motion.progress.value()
    }

    /// Right-clicking Home opens the shade directly on Style. In that case
    /// the original shade reveal itself supplies the motion, without a flash
    /// of unrelated quick settings underneath.
    pub(crate) fn set_style_page(&mut self, open: bool, from_shade: bool) {
        let animate = from_shade && android_mode();
        let switching = self.appearance_page != open;
        let interrupted = !self.style_motion.progress.settled();
        self.notifications_open = false;
        self.connection_page = None;
        self.focus_tile = None;
        self.hover_tile = None;
        if !switching && animate && interrupted {
            // A repeated Back must not displace either visible endpoint.
            return;
        }
        if switching && animate {
            let previous = self.shade_scroll;
            let scroll = if !open || interrupted {
                self.style_motion.other_scroll
            } else {
                0.
            };
            self.style_motion.other_scroll = previous;
            self.shade_scroll = scroll;
            self.shade_scroll_target = scroll;
            self.shade_scroll_motion.snap(scroll);
        } else {
            self.style_motion.other_scroll = 0.;
            self.reset_shade_scroll();
        }
        self.appearance_page = open;
        self.style_motion
            .progress
            .set_target(if open { 1. } else { 0. });
        if !animate || self.reduce_motion {
            self.style_motion.finish();
        }
    }

    pub(super) fn style_reveal(&self, w: f32, h: f32) -> Option<Reveal> {
        let motion = &self.style_motion;
        if motion.progress.settled()
            || self.connection_page.is_some()
            || self.notifications_open && !shade_split(w)
            || !android_mode()
        {
            return None;
        }
        let (root_scroll, style_scroll) = if self.appearance_page {
            (motion.other_scroll, self.shade_scroll)
        } else {
            (self.shade_scroll, motion.other_scroll)
        };
        let rect = quick_settings_rect(w, h);
        let root_scroll = root_scroll.clamp(0., shade_scroll_max(w, h, 0.));
        let tile = shade_controls::tool_rect(shade_style_button(rect));
        // Keep a partially scrolled tile inside the visible panel. When
        // returning from Home on a short display the slot may be offscreen.
        let top = (rect.y + controls_header(rect, false)).min(rect.bottom() - 1.);
        let y = (tile.y - root_scroll).clamp(top, rect.bottom() - 1.);
        let bottom = (tile.bottom() - root_scroll).clamp(y + 1., rect.bottom());
        let t = motion.progress.value().clamp(0., 1.);
        let lerp = |from: f32, to: f32| from + t * (to - from);
        let clip = RoundedClip {
            rect: RectF {
                x: lerp(tile.x, rect.x),
                y: lerp(y, rect.y),
                w: lerp(tile.w, rect.w),
                h: lerp(bottom - y, rect.h),
            },
            radius: lerp((bottom - y).min(tile.w) / 2., sheet_radius()),
        };
        Some(Reveal {
            clip,
            opacity: crate::motion::smooth_opacity(t / 0.55),
            root_scroll,
            style_scroll,
        })
    }

    pub(super) fn style_accepts_point(&self, w: f32, h: f32, point: Point<f64, Logical>) -> bool {
        let Some(reveal) = self.style_reveal(w, h) else {
            return true;
        };
        let parent = shade_contour(w, h, self.quick_settings_progress(), false);
        let inside = visible_clip(reveal.clip, parent)
            .is_some_and(|clip| clip.rect.contains_rounded(point, clip.radius));
        if self.appearance_page {
            inside && reveal.opacity >= 0.5
        } else {
            !inside || reveal.opacity < 0.1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn center(r: RectF) -> Point<f64, Logical> {
        (f64::from(r.x + r.w * 0.5), f64::from(r.y + r.h * 0.5)).into()
    }

    #[test]
    fn android_style_mask_tracks_the_disc_and_keeps_velocity_on_reverse() {
        if !config::android_test() {
            return;
        }
        for (w, h) in [(1920., 1080.), (720., 420.), (320., 640.)] {
            let mut s = Shell::new_pending_icons(vec![], ThemeSpec::default());
            s.set_reduce_motion(true);
            s.set_quick_settings_open(true);
            s.set_reduce_motion(false);
            let root = s.shade_scroll_limit(w, h);
            s.drag_shade_list(w, h, root, false);
            let panel = quick_settings_rect(w, h);
            let disc = shade_controls::tool_rect(shade_style_button(panel));
            s.set_style_page(true, true);
            let start = s.style_reveal(w, h).unwrap();
            assert_eq!(start.clip.rect.x, disc.x);
            assert!((start.clip.rect.y - disc.y + root).abs() < 0.01);
            assert_eq!(start.clip.rect.w, disc.w);
            assert_eq!(start.opacity, 0.);
            assert_eq!(s.shade_scroll, 0.);
            assert!(!s.shade_content_visible(w, h, center(start.clip.rect)));
            s.tick(0.08);
            let reveal = s.style_reveal(w, h).unwrap();
            assert!(reveal.clip.rect.w > disc.w && reveal.clip.rect.w < panel.w);
            assert!(s.shade_content_visible(w, h, center(reveal.clip.rect)));
            let back = center(shade_page_button(w, h));
            assert!(!s.shade_content_visible(w, h, back));
            let v = s.style_motion.progress.velocity();
            assert!(v > 0.);
            let style_offset = 53f32.min(s.shade_scroll_limit(w, h));
            s.drag_shade_list(w, h, style_offset, false);
            s.set_style_page(false, true);
            assert_eq!(s.style_reveal(w, h).unwrap().clip.rect, reveal.clip.rect);
            assert_eq!(s.style_motion.progress.velocity(), v);
            assert!(!s.shade_content_visible(w, h, center(reveal.clip.rect)));
            assert_eq!(s.shade_scroll, root);
            s.tick(0.065);
            assert!(s.style_motion.progress.velocity() < 0.);
            let reverse = s.style_reveal(w, h).unwrap().clip.rect;
            s.set_style_page(true, true);
            assert_eq!(s.style_reveal(w, h).unwrap().clip.rect, reverse);
            assert_eq!(s.shade_scroll, style_offset);
            s.set_reduce_motion(true);
            assert!(s.style_reveal(w, h).is_none());
            assert!(s.shade_content_visible(w, h, back));
            s.set_style_page(false, true);
            assert!(s.style_reveal(w, h).is_none());
            assert_eq!(s.shade_scroll, root);
            s.set_reduce_motion(false);
            s.set_style_page(true, false);
            assert!(
                s.style_reveal(w, h).is_none(),
                "direct Home entry uses the shade reveal"
            );
            s.set_style_page(false, true);
            s.tick(5.);
            assert!(s.style_reveal(w, h).is_none());
            assert!(!s.style_motion.tick(1. / 144.));
        }
    }

    #[test]
    fn android_style_reuses_both_rasters_and_preserves_the_notification_column() {
        if !config::android_test() {
            return;
        }
        let spec = ThemeSpec::default();
        let mut s = Shell::new_pending_icons(vec![], spec);
        let mut fonts = Fonts::load().unwrap();
        let (w, h) = (1920., 1080.);
        s.set_reduce_motion(true);
        s.set_quick_settings_open(true);
        s.set_reduce_motion(false);
        let render = |s: &mut Shell, fonts: &mut Fonts| {
            s.render_quick_settings(
                &spec.dark(),
                fonts,
                w,
                h,
                s.quick_settings_progress(),
                0.55,
                spec.variant,
                None,
            )
        };
        let raster = |cache: &LayerCache| cache.as_ref().unwrap().surface.pixmap.data().as_ptr();
        render(&mut s, &mut fonts);
        let quick = raster(&s.qs_layer);
        let notifications = raster(&s.notice_layer);
        let notification = center(notification_panel(w, h));
        s.set_style_page(true, true);
        let mut style = None;
        for dt in [0.02, 0.043, 0.01, 0.02] {
            s.tick(dt);
            let frame = render(&mut s, &mut fonts);
            let reveal = s.style_reveal(w, h).unwrap();
            let mask = reveal.clip.rect;
            let mut pieces = 0;
            for (layer, alpha) in frame.pieces {
                if layer.rounded.is_some_and(|clip| clip.rect == mask) {
                    let source = layer.source.unwrap();
                    assert!((source.w - layer.size.unwrap().w as f32).abs() < 1.);
                    assert!((source.h - layer.size.unwrap().h as f32).abs() < 1.);
                    assert_eq!(alpha, reveal.opacity);
                    pieces += 1;
                }
            }
            assert!(pieces > 0);
            let current = raster(&s.qs_layer);
            assert_ne!(quick, current);
            assert_eq!(current, *style.get_or_insert(current));
            assert_eq!(notifications, raster(&s.notice_layer));
            assert_eq!(
                s.shade_content_point(w, h, notification),
                Some(notification)
            );
            s.set_style_page(!s.appearance_page, true);
        }
        s.set_style_page(false, true);
        s.tick(6.);
        render(&mut s, &mut fonts);
        assert_eq!(quick, raster(&s.qs_layer));

        s.set_style_page(true, false);
        let resting = render(&mut s, &mut fonts).pieces.len();
        let style = raster(&s.qs_layer);
        for key in [PressKey::Style(2), PressKey::Chip(1)] {
            s.press_begin(key, (48., 24.), 120., 0.92);
            s.tick(0.06);
            let frame = render(&mut s, &mut fonts);
            assert!(frame.pieces.len() > resting);
            assert_eq!(style, raster(&s.qs_layer));
            assert_eq!(notifications, raster(&s.notice_layer));
            s.press_end(key);
            s.tick(4.);
            assert_eq!(render(&mut s, &mut fonts).pieces.len(), resting);
        }
    }
}
