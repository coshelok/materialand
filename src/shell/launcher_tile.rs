//! Component painting.
use super::*;
impl Shell {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_launcher_tile(
        &self,
        s: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        app: &AppEntry,
        (x, y): (f32, f32),
        scale: f32,
        on_home: bool,
    ) {
        let design = crate::config::design();
        let center = (
            x + design.launcher.tile_size / 2.0,
            y + design.apps.icon_center_y,
        );
        if android_mode() {
            let diameter = 2. * design.apps.medallion_radius * scale;
            if on_home {
                s.shadow_round_rect(
                    center.0 - diameter / 2.,
                    center.1 - diameter / 2. + 2.,
                    diameter,
                    diameter,
                    diameter
                        * if design.apps.icon_shape == "circle" {
                            0.5
                        } else {
                            0.28
                        },
                    6.,
                    Theme::with_alpha(theme.shadow, 0.28),
                );
            }
            self.draw_adaptive(s, fonts, theme, &app.icon, center, diameter, on_home);
        } else {
            // Desktop icon themes mix square and freeform assets. A common circular
            // container gives them a stable silhouette without recoloring the logo.
            s.circle(
                center.0,
                center.1,
                design.apps.medallion_radius * scale,
                theme.surface_container_high,
            );
            if !self.app_icon(&app.icon).paint(
                s,
                (
                    x + design.launcher.tile_size / 2.0,
                    y + design.apps.icon_center_y,
                ),
                1.55 * design.apps.medallion_radius * scale,
            ) {
                let icon_name = config::icon_for_key(&app.icon);
                let (fill, on) = app_colors(theme, &app.icon);
                s.circle(
                    x + design.launcher.tile_size / 2.0,
                    y + design.apps.icon_center_y,
                    design.apps.medallion_radius * scale,
                    fill,
                );
                fonts.draw_icon_centered(
                    s,
                    x + design.launcher.tile_size / 2.0,
                    y + design.apps.icon_center_y,
                    icon_name,
                    design.apps.glyph_size * scale,
                    on,
                );
            }
        }
        if !(if on_home {
            design.home.show_labels
        } else {
            design.launcher.show_labels
        }) {
            return;
        }
        let android = android_mode();
        let size = (design.apps.label_size * design.fonts.scale).round();
        let style = if android {
            TextStyle {
                size,
                line_height: size + 4.,
                ..TextStyle::title_small()
            }
        } else if tablet_mode() {
            material::body()
        } else {
            TextStyle::body_medium()
        };
        let wallpaper = android && on_home;
        let width = if wallpaper {
            (s.width() as f32 - 6.).max(1.)
        } else {
            design.launcher.tile_size
        };
        let caption = truncate(
            &app.name,
            if android {
                64
            } else {
                design.apps.label_max_chars
            },
        );
        let first = fit_text(fonts, style, &caption, width);
        let remaining = design.launcher.tile_size - design.apps.label_y;
        let split =
            (android && !on_home && first != caption && remaining >= 2. * style.line_height + 2.)
                .then(|| first.trim_end_matches('…').rfind(char::is_whitespace))
                .flatten();
        let lines = if let Some(at) = split {
            let (left, right) = caption.split_at(at);
            [left.to_owned(), fit_text(fonts, style, right.trim(), width)]
        } else {
            [first, String::new()]
        };
        let count = if lines[1].is_empty() { 1. } else { 2. };
        let height = style.line_height * count;
        let top = if android {
            design
                .apps
                .label_y
                .min(design.launcher.tile_size - height - 2.)
                .max(0.)
        } else {
            design.apps.label_y
        };
        for (i, line) in lines.iter().enumerate().filter(|(_, l)| !l.is_empty()) {
            // A row shares one baseline even when a name has no ascenders.
            // Keep the shadow in the cached caption, off the animation path.
            let left = center.0 - fonts.text_width_styled(style, line) * 0.5;
            let baseline = y + top + style.line_height * i as f32;
            if wallpaper {
                let light = theme.is_dark
                    || matches!(design.android.wallpaper.as_str(), "image" | "horizon");
                let ink = if light {
                    Color::WHITE
                } else {
                    theme.on_surface
                };
                wallpaper_label(s, fonts, (left, baseline), style, line, ink, light);
            } else {
                fonts.draw_text_role(s, left, baseline, style, line, theme.on_surface);
            }
        }
    }
}

/// Blur a small strip of glyph coverage once. Contact and ambient shadows
/// share the same subpixel glyph positions, including combining marks.
fn wallpaper_label(
    dst: &mut Surface,
    fonts: &mut Fonts,
    (left, y): (f32, f32),
    style: TextStyle,
    text: &str,
    ink: Color,
    light_ink: bool,
) {
    let w = dst.width() as usize;
    let h = style.line_height.ceil() as usize + 10;
    let mut label = Surface::new(w as u32, h as u32);
    fonts.draw_text_role(&mut label, left, 4., style, text, ink);
    if w >= 5 {
        let pixels = label.data_mut().as_chunks_mut::<4>().0;
        let mut horizontal = vec![0u16; w * h];
        // Separable binomial blur with sufficient headroom for 255 * 16^2.
        for (src, row) in pixels.chunks_exact(w).zip(horizontal.chunks_exact_mut(w)) {
            for (p, value) in src.windows(5).zip(&mut row[2..]) {
                let a = |i: usize| u16::from(p[i][3]);
                *value = a(0) + 4 * a(1) + 6 * a(2) + 4 * a(3) + a(4);
            }
        }
        let shadow = if light_ink { 0 } else { 255 };
        for (i, px) in pixels.iter_mut().enumerate().take(w * (h - 2)).skip(3 * w) {
            let at = |i| horizontal[i];
            let blur =
                |i| at(i - 2 * w) + 4 * at(i - w) + 6 * at(i) + 4 * at(i + w) + at(i + 2 * w);
            let coverage = (u32::from(blur(i)) + u32::from(blur(i - w))) / 300;
            let below = (coverage.min(228) * u32::from(255 - px[3]) + 127) / 255;
            for c in &mut px[..3] {
                *c += (shadow * below / 255) as u8;
            }
            px[3] += below as u8;
        }
    }
    dst.blit(
        &label,
        SkTransform::from_translate(0., y.round() - 4.),
        1.,
        None,
    );
}
