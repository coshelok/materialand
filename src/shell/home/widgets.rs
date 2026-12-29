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
        if self.home.remove_target {
            if let Some(button) = layout.remove_button() {
                let x = button.x - layout.area.x;
                let y = button.y - layout.area.y;
                surface.fill_round_rect(
                    x,
                    y,
                    button.w,
                    button.h,
                    button.h / 2.,
                    theme.error_container,
                );
                fonts.draw_icon_centered(
                    surface,
                    x + 31.,
                    y + button.h / 2.,
                    "remove_circle_outline",
                    25.,
                    theme.on_error_container,
                );
                let label = fit_text(
                    fonts,
                    material::body(),
                    ui("Remove from Home", "Убрать с экрана"),
                    button.w - 72.,
                );
                fonts.draw_text_centered(
                    surface,
                    (x + (button.w + 30.) / 2., y + button.h / 2.),
                    material::body(),
                    &label,
                    theme.on_error_container,
                );
            }
        } else if android_mode() {
            self.android_glance(surface, fonts, theme, layout);
        } else if layout.clock_visible() {
            self.paint_tablet_clock(surface, fonts, theme, layout);
        }
        if !android_mode() && d.home.show_date && layout.glance.h > 0.0 {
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
        if !smart_dock() && layout.search.h > 0. {
            let r = layout.search;
            let x = r.x - layout.area.x;
            let y = r.y - layout.area.y;
            if android_mode() {
                surface.shadow_round_rect(
                    x,
                    y + 3.,
                    r.w,
                    r.h,
                    r.h / 2.,
                    8.,
                    Theme::with_alpha(theme.shadow, 0.26),
                );
            }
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
                if android_mode() {
                    26.
                } else {
                    d.statusbar.icon_size
                },
                if android_mode() {
                    theme.primary
                } else {
                    theme.on_surface_variant
                },
            );
            let search_style = TextStyle {
                size: 20.0,
                line_height: 28.0,
                ..TextStyle::body_large()
            };
            let text = fit_text(
                fonts,
                search_style,
                if android_mode() {
                    if r.w < 434. {
                        ui("Search apps", "Поиск приложений")
                    } else {
                        ui("Search apps and settings", "Поиск приложений и настроек")
                    }
                } else {
                    "Search apps"
                },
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
                if android_mode() { "keyboard" } else { "apps" },
                if android_mode() {
                    24.
                } else {
                    d.statusbar.icon_size
                },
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

    fn android_glance(&mut self, s: &mut Surface, fonts: &mut Fonts, t: &Theme, l: HomeLayout) {
        let d = config::design();
        let h = l.glance.h;
        self.home.date_width = 0.;
        if h <= 0. {
            return;
        }
        let analog = d.android.clock == "analog" && l.clock_visible();
        let date = d.home.show_date && (!l.clock_visible() || h >= 77. || analog);
        let date_size = (h * 0.22).clamp(15., 25.);
        let date_h = if date { date_size + 10. } else { 0. };
        let digit_size = ((h - date_h) * 0.79).min(142.).min(l.glance.w * 0.33);
        let ink = if d.android.wallpaper == "horizon" {
            if t.is_dark {
                Color::from_rgba8(238, 245, 255, 255)
            } else {
                Color::from_rgba8(17, 45, 73, 255)
            }
        } else {
            t.on_surface
        };
        if analog {
            self.paint_tablet_clock(s, fonts, t, l);
        } else if l.clock_visible() {
            let clock = TextStyle {
                size: digit_size,
                line_height: digit_size * 1.1,
                ..TextStyle::title_medium()
            };
            let width = fonts.text_width_styled(clock, &self.clock);
            fonts.draw_text_centered(
                s,
                (12. + width / 2., (h - date_h) / 2.),
                clock,
                &self.clock,
                ink,
            );
            self.home.date_width = width;
        }
        if date {
            let (x, y) = if analog {
                let (cx, cy, r) = l.clock_geometry();
                (cx + r + 20., cy)
            } else if l.clock_visible() {
                (18., (h - date_h + digit_size) / 2. + date_h / 2.)
            } else {
                (14., h / 2.)
            };
            let text = android::date(&self.calendar.now);
            let style = TextStyle {
                size: date_size,
                line_height: date_h,
                ..TextStyle::title_medium()
            };
            let label = fit_text(fonts, style, &text, l.glance.w - x - 10.);
            let width = fonts.text_width_styled(style, &label);
            fonts.draw_text_centered(s, (x + width / 2., y), style, &label, ink);
            self.home.date_width = self.home.date_width.max(width);
        }
    }

    pub(in crate::shell) fn clock_turns(&self) -> (f32, f32) {
        let (hour, minute) = self.clock.split_once(':').unwrap_or(("0", "0"));
        let hour = hour.parse::<f32>().unwrap_or_default();
        let minute = minute.parse::<f32>().unwrap_or_default() / 60.;
        ((hour + minute) / 12., minute)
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
        let (hour, minute) = self.clock_turns();
        for (angle, length, width, color) in [
            (
                hour * TAU,
                radius * 0.43,
                16.0 * scale,
                theme.on_primary_container,
            ),
            (minute * TAU, radius * 0.64, 10.0 * scale, theme.primary),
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
