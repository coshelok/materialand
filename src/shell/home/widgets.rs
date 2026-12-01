//! Fixed home search and drag placement guides.
use super::layout::HomeLayout;
use super::*;
impl Shell {
    pub(super) fn paint_home_widgets(
        &mut self,
        surface: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        layout: HomeLayout,
    ) {
        let d = config::design();
        if layout.clock_visible() {
            self.paint_tablet_clock(surface, fonts, theme, layout);
        }
        if d.home.show_date && layout.glance.h > 0.0 {
            let label = fit_text(
                fonts,
                TextStyle {
                    size: 24.0,
                    line_height: 32.0,
                    ..TextStyle::title_medium()
                },
                &self.calendar.now.date_text(),
                layout.glance.w - 32.0,
            );
            self.home.date_width = fonts.text_width_styled(
                TextStyle {
                    size: 24.0,
                    line_height: 32.0,
                    ..TextStyle::title_medium()
                },
                &label,
            );
            fonts.draw_text_role(
                surface,
                12.0,
                28.0,
                TextStyle {
                    size: 24.0,
                    line_height: 32.0,
                    ..TextStyle::title_medium()
                },
                &label,
                theme.on_surface,
            );
        }
        if !smart_dock() {
            let r = layout.search;
            let x = r.x - layout.area.x;
            let y = r.y - layout.area.y;
            surface.fill_round_rect(
                x,
                y,
                r.w,
                r.h,
                r.h / 2.0,
                Theme::with_alpha(theme.surface_container_low, 0.96),
            );
            fonts.draw_icon_centered(
                surface,
                x + r.h / 2.0,
                y + r.h / 2.0,
                "search",
                d.statusbar.icon_size,
                theme.on_surface_variant,
            );
            let search_style = TextStyle {
                size: 20.0,
                line_height: 28.0,
                ..TextStyle::body_large()
            };
            let text = fit_text(
                fonts,
                search_style,
                "Search apps",
                (r.w - 2.0 * r.h).max(1.0),
            );
            fonts.draw_text_role(
                surface,
                x + r.h,
                y + (r.h - search_style.line_height) / 2.0,
                search_style,
                &text,
                theme.on_surface_variant,
            );
            fonts.draw_icon_centered(
                surface,
                x + r.w - r.h / 2.0,
                y + r.h / 2.0,
                "apps",
                d.statusbar.icon_size,
                theme.on_surface_variant,
            );
        }
        if self.dragged_identity.is_some() {
            for row in 0..layout.rows {
                for col in 0..layout.columns {
                    let cell = workspace::Cell {
                        page: self.home.page,
                        column: col,
                        row,
                    };
                    let tile = layout.tile(cell, self.home.page as f32, 0.0);
                    surface.circle(
                        tile.x - layout.area.x + tile.w / 2.0,
                        tile.y - layout.area.y + tile.h / 2.0,
                        d.home.page_dot_radius,
                        theme.outline_variant,
                    );
                    if self.home.drop_hint == Some(layout.slot(cell)) {
                        surface.fill_round_rect(
                            tile.x - layout.area.x,
                            tile.y - layout.area.y,
                            tile.w,
                            tile.h,
                            d.shape.large,
                            theme.state_layer(theme.primary, d.state.pressed),
                        );
                    }
                }
            }
        }
    }

    fn paint_tablet_clock(
        &self,
        surface: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        layout: HomeLayout,
    ) {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let (cx, cy, radius) = layout.clock_geometry();
        let scale = (radius / 105.0).min(1.0);
        // Smooth twelve-lobed clock face, drawn at native output resolution.
        let mut face = PathBuilder::new();
        for i in 0..=720 {
            let a = i as f32 * TAU / 720.0;
            let r = HomeLayout::face_radius(radius, a);
            let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
            if i == 0 {
                face.move_to(x, y);
            } else {
                face.line_to(x, y);
            }
        }
        face.close();
        surface.fill_path(&face.finish().unwrap(), theme.primary_container);
        for (label, dx, dy) in [
            ("12", 0.0, -0.72),
            ("3", 0.72, 0.0),
            ("6", 0.0, 0.72),
            ("9", -0.72, 0.0),
        ] {
            fonts.draw_text_centered(
                surface,
                (cx + dx * radius, cy + dy * radius),
                TextStyle {
                    size: 28.0 * scale,
                    line_height: 36.0 * scale,
                    ..TextStyle::title_medium()
                },
                label,
                theme.on_primary_container,
            );
        }
        // Clock and cache use the same minute value, including synthetic fixtures.
        let (hour, minute) = self
            .clock
            .split_once(':')
            .map(|(h, m)| {
                (
                    h.parse::<f32>().unwrap_or(0.0),
                    m.parse::<f32>().unwrap_or(0.0),
                )
            })
            .unwrap_or((0.0, 0.0));
        for (angle, length, width, color) in [
            (
                (hour + minute / 60.0) * TAU / 12.0,
                radius * 0.43,
                16.0 * scale,
                theme.on_primary_container,
            ),
            (
                minute * TAU / 60.0,
                radius * 0.64,
                10.0 * scale,
                theme.primary,
            ),
        ] {
            let a = angle - FRAC_PI_2;
            let (x, y) = (cx + length * a.cos(), cy + length * a.sin());
            let mut hand = PathBuilder::new();
            hand.move_to(cx, cy);
            hand.line_to(x, y);
            surface.stroke_path(&hand.finish().unwrap(), width, color);
            surface.circle(x, y, width / 2.0, color);
        }
        surface.circle(cx, cy, 10.0 * scale, theme.primary);
    }
}
