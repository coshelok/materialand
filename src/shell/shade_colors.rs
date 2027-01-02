//! Reveal the new scheme from the Dark theme tile. The same effect spring
//! starts immediately even when custom wallpaper is still being rendered.
//! Remember handles to existing control textures only. A
//! notification, client buffer or system dialog is never part of a snapshot.
use super::*;

#[derive(Default)]
pub(super) struct ShadeColors {
    frames: [Option<OverlayFrame>; 2],
    base_dark: bool,
    layout: Option<(RectF, f32, f32)>,
    pub(super) progress: Option<Spring>,
}

pub(crate) struct ColorReveal<'a> {
    pub scrim: &'a (LayerFrame, f32),
    pub base: &'a [(LayerFrame, f32)],
    pub top: &'a [(LayerFrame, f32)],
    pub notices: &'a [(LayerFrame, f32)],
    pub mask: CircleMask,
}

impl Shell {
    /// Keep a stable base through rapid reversals. Neither swapping the
    /// target nor receiving the new backdrop resets velocity.
    pub(crate) fn advance_shade_colors(&mut self, dark: bool, dt: f32) -> bool {
        let colors = &mut self.shade_colors;
        if colors.layout.is_none() || self.reduce_motion {
            return false;
        }
        let reverse = colors.base_dark == dark;
        if reverse && colors.progress.is_none() {
            return false;
        }
        let progress = colors
            .progress
            .get_or_insert_with(|| Spring::effects(0.).scaled(config::design().motion.theme_speed));
        progress.set_target(if reverse { 0. } else { 1. });
        if !progress.step(dt) {
            colors.base_dark = dark;
            colors.frames[usize::from(!dark)] = None;
            colors.progress = None;
        }
        true
    }

    pub(crate) fn shade_color_reveal<'a>(
        &'a mut self,
        t: &Theme,
        w: f32,
        h: f32,
        frame: &'a OverlayFrame,
    ) -> Option<ColorReveal<'a>> {
        if !android_mode()
            || self.reduce_motion
            || !self.quick_settings_open
            || self.quick_settings_progress() != 1.
            || self.appearance_page
            || self.editing_tiles()
            || self.style_reveal(w, h).is_some()
            || self.connection_page.is_some()
            || self.notifications_open && !shade_split(w)
        {
            self.shade_colors = Default::default();
            return None;
        }
        let panel = quick_settings_rect(w, h);
        let (Some(tile), Some((scrim, rest))) = (
            quick_setting_tile(panel, QuickAction::DarkMode),
            frame.pieces.split_first(),
        ) else {
            self.shade_colors = Default::default();
            return None;
        };
        // render_tablet_shade appends the notification column last. Never
        // retain its textures, even for an in-progress notification swipe.
        let count = rest
            .iter()
            .take_while(|(l, _)| l.loc.x < f64::from(panel.right()))
            .count();
        let (live, notices) = rest.split_at(count);
        let cy = tile.y + self.tile_inset() - self.shade_scroll + tile.h * 0.5;
        if live.is_empty() || cy < panel.y + controls_header(panel, false) || cy > panel.bottom() {
            self.shade_colors = Default::default();
            return None;
        }
        let cx = tile.x + tile.w * 0.5;
        let key = (panel, cx, cy);
        let colors = &mut self.shade_colors;
        let current = usize::from(t.is_dark);
        if colors.layout != Some(key) || colors.progress.is_none() {
            colors.frames[1 - current] = None;
            colors.base_dark = t.is_dark;
            colors.layout = Some(key);
            colors.progress = None;
        }
        let controls =
            colors.frames[current].get_or_insert_with(|| OverlayFrame { pieces: Vec::new() });
        controls.pieces.clear();
        controls.pieces.extend_from_slice(live);
        let other = colors.frames[1 - current].as_ref()?.pieces.as_slice();
        // Reverse by keeping the same endpoint underneath. A second press
        // retracts the existing circle, preserving its position and speed.
        let reverse = colors.base_dark == t.is_dark;
        let progress = colors.progress.as_ref()?.value().clamp(0., 1.);
        let radius = (cx - panel.x)
            .max(panel.right() - cx)
            .hypot((cy - panel.y).max(panel.bottom() - cy))
            + 1.;
        let (base, top) = if reverse {
            (live, other)
        } else {
            (other, live)
        };
        Some(ColorReveal {
            scrim,
            base,
            top,
            notices,
            mask: CircleMask {
                cx,
                cy,
                radius: radius * progress,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_shade_reversal_preserves_the_radius_and_keeps_notifications_live() {
        if !config::android_test() {
            return;
        }
        let (w, h) = (1920., 1080.);
        let spec = ThemeSpec::default();
        let mut shell = Shell::new_pending_icons(vec![], spec);
        let mut fonts = Fonts::load().unwrap();
        let (a, b) = (spec.dark(), spec.light());
        shell.set_quick_settings_open(true);
        shell.drag_shade(1.);
        let mut frame = |shell: &mut Shell, theme: &Theme| {
            shell.render_quick_settings(theme, &mut fonts, w, h, 1., 0.6, spec.variant, None)
        };
        let first = frame(&mut shell, &a);
        assert!(shell.shade_color_reveal(&a, w, h, &first).is_none());
        // No wallpaper is ready yet, as during a slow image resize.
        assert!(shell.advance_shade_colors(b.is_dark, 0.028));
        shell.tick(0.028);
        let second = frame(&mut shell, &b);
        let r = shell.shade_color_reveal(&b, w, h, &second).unwrap();
        assert!(!r.notices.is_empty());
        assert!(std::ptr::eq(
            r.notices.last().unwrap(),
            second.pieces.last().unwrap()
        ));
        assert_eq!(1 + r.top.len() + r.notices.len(), second.pieces.len());
        assert_eq!(1 + r.base.len() + r.notices.len(), first.pieces.len());
        let radius = r.mask.radius;
        assert!(radius > 0.);
        assert!(shell.advance_shade_colors(a.is_dark, 0.));
        let third = frame(&mut shell, &a);
        let back = shell.shade_color_reveal(&a, w, h, &third).unwrap();
        assert!((back.mask.radius - radius).abs() < 0.01);
        assert!(std::ptr::eq(&back.base[0], &third.pieces[1]));
        assert!(shell.shade_color_reveal(&a, 1600., h, &third).is_none());
        shell.set_reduce_motion(true);
        assert!(shell.shade_color_reveal(&a, w, h, &first).is_none());
        assert!(shell.shade_colors.frames.iter().all(Option::is_none));
    }
}
