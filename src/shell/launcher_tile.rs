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
                    diameter / 2.,
                    6.,
                    Theme::with_alpha(theme.shadow, 0.28),
                );
            }
            self.adaptive_icon(s, fonts, theme, &app.icon, center, diameter);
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
        let label_style = if android_mode() {
            TextStyle {
                size: 17.,
                line_height: 23.,
                ..TextStyle::title_small()
            }
        } else if tablet_mode() {
            material::body()
        } else {
            TextStyle::body_medium()
        };
        let caption = truncate(
            &app.name,
            if android_mode() {
                64
            } else {
                design.apps.label_max_chars
            },
        );
        let width = design.launcher.tile_size;
        let label = fit_text(fonts, label_style, &caption, width);
        let lines = if android_mode() && label != caption {
            label
                .trim_end_matches('…')
                .rfind(char::is_whitespace)
                .map(|split| {
                    let (first, rest) = caption.split_at(split);
                    [
                        first.to_string(),
                        fit_text(fonts, label_style, rest.trim(), width),
                    ]
                })
        } else {
            None
        }
        .unwrap_or([label, String::new()]);
        for (i, label) in lines.into_iter().enumerate() {
            if label.is_empty() {
                continue;
            }
            let label_y = y + design.apps.label_y + 20. * i as f32;
            let lw = fonts.text_width_styled(label_style, &label);
            let home_label = on_home && android_mode();
            if home_label {
                // Keep white labels readable even on the bright lake reflection.
                // The glyph halo is cached with the shortcut, not painted each frame.
                for (dx, dy, a) in [
                    (-1., -1., 0.55),
                    (0., -1., 0.65),
                    (1., -1., 0.55),
                    (-1., 0., 0.70),
                    (1., 0., 0.70),
                    (-1., 1., 0.60),
                    (0., 1., 0.75),
                    (1., 1., 0.60),
                    (0., 2., 0.42),
                ] {
                    fonts.draw_text_role(
                        s,
                        center.0 - lw / 2. + dx,
                        label_y + dy,
                        label_style,
                        &label,
                        Theme::with_alpha(Color::BLACK, a),
                    );
                }
            }
            fonts.draw_text_role(
                s,
                x + design.launcher.tile_size / 2.0 - lw / 2.0,
                label_y,
                label_style,
                &label,
                if home_label {
                    Color::WHITE
                } else {
                    theme.on_surface
                },
            );
        }
    }
}
