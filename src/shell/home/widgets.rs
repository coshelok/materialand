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
        } else if !android_mode() && layout.clock_visible() {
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
        if !android_mode() && !smart_dock() && layout.search.h > 0. {
            let r = layout.search;
            let x = r.x - layout.area.x;
            let y = r.y - layout.area.y;
            surface.fill_round_rect(
                x,
                y,
                r.w,
                r.h,
                r.h / 2.,
                Theme::with_alpha(theme.surface_container_low, 0.96),
            );
            let cy = y + r.h / 2.;
            fonts.draw_icon_centered(
                surface,
                x + r.h / 2.,
                cy,
                "search",
                d.statusbar.icon_size,
                theme.on_surface_variant,
            );
            let style = TextStyle {
                size: 20.,
                line_height: 28.,
                ..TextStyle::body_large()
            };
            let text = fit_text(fonts, style, "Search apps", (r.w - 2. * r.h).max(1.));
            fonts.draw_text_role(
                surface,
                x + r.h,
                cy - 14.,
                style,
                &text,
                theme.on_surface_variant,
            );
            fonts.draw_icon_centered(
                surface,
                x + r.w - r.h / 2.,
                cy,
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
                    let x = tile.x - layout.area.x;
                    let y = tile.y - layout.area.y;
                    surface.fill_round_rect(
                        x,
                        y,
                        tile.w,
                        tile.h,
                        d.shape.large,
                        Theme::with_alpha(theme.surface, 0.18),
                    );
                    surface.stroke_round_rect(
                        x + 1.,
                        y + 1.,
                        tile.w - 2.,
                        tile.h - 2.,
                        d.shape.large,
                        1.5,
                        Theme::with_alpha(theme.on_surface, 0.38),
                    );
                }
            }
        }
    }

    pub(super) fn append_search(
        &mut self,
        frame: &mut OverlayFrame,
        fonts: &mut Fonts,
        t: &Theme,
        w: f32,
        h: f32,
    ) {
        let r = self.home_search_rect(w, h);
        if r.h < 1. || self.placing_widgets() {
            return;
        }
        let key = KeyHash::new().u64(t.cache_key()).f32(r.w).f32(r.h).finish();
        let pad = 8.;
        if !self.home.search.select(key) {
            let mut s = Surface::new(
                (r.w + 2. * pad).ceil() as u32,
                (r.h + 2. * pad).ceil() as u32,
            );
            let cy = pad + r.h / 2.;
            let cx = pad + r.h / 2.;
            let nested = r.w > r.h * 3.;
            let inset = if nested { 6. } else { 0. };
            s.shadow_round_rect(
                pad,
                pad + 2.,
                r.w,
                r.h,
                r.h / 2.,
                6.,
                Theme::with_alpha(t.shadow, 0.20),
            );
            s.fill_round_rect(
                pad,
                pad,
                r.w,
                r.h,
                r.h / 2.,
                Theme::with_alpha(t.surface_container_low, 0.97),
            );
            let core = if nested { r.w - r.h + inset - 2. } else { r.w };
            s.fill_round_rect(
                pad + inset,
                pad + inset,
                core - 2. * inset,
                r.h - 2. * inset,
                r.h / 2. - inset,
                t.surface_container_highest,
            );
            fonts.draw_icon_centered(&mut s, cx, cy, "search", 27., t.on_surface);
            let style = TextStyle {
                size: 19.,
                line_height: 26.,
                ..TextStyle::body_large()
            };
            let label = fit_text(
                fonts,
                style,
                ui("Search apps", "Поиск приложений"),
                (core - 1.42 * r.h).max(1.),
            );
            fonts.draw_text_role(
                &mut s,
                pad + 0.91 * r.h,
                cy - 13.,
                style,
                &label,
                t.on_surface_variant,
            );
            if nested {
                let end = pad + r.w - r.h / 2.;
                s.circle(end, cy, r.h / 2. - inset, t.primary_container);
                fonts.draw_icon_centered(&mut s, end, cy, "keyboard", 24., t.on_primary_container);
            }
            self.home.search.store(CachedLayer {
                key,
                buffer: s.to_memory_buffer(),
                surface: s,
            });
        }
        let cached = self.home.search.as_ref().unwrap();
        let scale = self.press_scale(PressKey::Search);
        let width = (cached.surface.width() as f32 * scale).round();
        let height = (cached.surface.pixmap.height() as f32 * scale).round();
        frame.pieces.push((
            LayerFrame {
                buffer: cached.buffer.clone(),
                source: None,
                rounded: None,
                loc: (
                    f64::from(r.x + (r.w - width) * 0.5),
                    f64::from(r.y + (r.h - height) * 0.5),
                )
                    .into(),
                size: Some((width as i32, height as i32).into()),
            },
            1.,
        ));
    }

    pub(super) fn append_glance(
        &mut self,
        frame: &mut OverlayFrame,
        fonts: &mut Fonts,
        t: &Theme,
        mut l: HomeLayout,
    ) {
        let d = config::design();
        if !android_mode() || l.glance.h <= 0. || !(d.home.show_clock || d.home.show_date) {
            self.home.date_width = 0.;
            return;
        }
        let x = l.glance.x + l.clock_offset() + self.first_page_offset(l);
        // The clock paints relative to its own edge. Rebase right-aligned
        // content before rasterization so the cache is only one widget wide.
        l.glance.w = l.glance.w.min(600.);
        if x + l.glance.w <= 0. {
            return;
        }
        let w = l.glance.w.ceil() as u32;
        let h = l.glance.h.ceil() as u32;
        let key = KeyHash::new()
            .u64(t.cache_key())
            .str(&self.calendar.now.date_text())
            .str(&self.clock)
            .f32(l.glance.w)
            .f32(l.glance.h)
            .finish();
        if !self.home.glance.select(key) {
            let mut s = Surface::new(w, h);
            self.android_glance(&mut s, fonts, t, l);
            self.home.glance.store(CachedLayer {
                key,
                buffer: s.to_memory_buffer(),
                surface: s,
            });
        }
        frame.pieces.push((
            LayerFrame {
                buffer: self.home.glance.as_ref().unwrap().buffer.clone(),
                loc: (f64::from(x), f64::from(l.glance.y)).into(),
                source: Some(RectF {
                    x: 0.,
                    y: 0.,
                    w: w as f32,
                    h: h as f32,
                }),
                size: Some((w as i32, h as i32).into()),
                rounded: None,
            },
            1.,
        ));
    }

    fn android_glance(&mut self, s: &mut Surface, fonts: &mut Fonts, t: &Theme, l: HomeLayout) {
        let d = config::design();
        let h = l.glance.h;
        self.home.date_width = 0.;
        if h <= 0. || !(d.home.show_clock || d.home.show_date) {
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
        // The right-hand clock can straddle bright petals even in dark mode.
        // Match the protected foreground used over personal photographs.
        if d.android.wallpaper == "image"
            || (d.home.clock_side == "right" && d.android.wallpaper != "tonal")
        {
            s.fill_round_rect(
                l.clock_offset(),
                0.,
                l.glance.w.min(600.),
                h,
                d.shape.extra_large,
                Theme::with_alpha(t.surface, 0.86),
            );
        }
        if analog {
            self.paint_tablet_clock(s, fonts, t, l);
        } else if l.clock_visible() {
            let clock = TextStyle {
                size: digit_size,
                line_height: digit_size * 1.1,
                tracking: -0.022 * digit_size,
                kind: crate::graphics::text::FontKind::Clock,
            };
            let width = fonts.text_width_styled(clock, &self.clock);
            fonts.draw_text_centered(
                s,
                (l.clock_offset() + 12. + width / 2., (h - date_h) / 2.),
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
                (
                    l.clock_offset() + 18.,
                    (h - date_h + digit_size) / 2. + date_h / 2.,
                )
            } else {
                (l.clock_offset() + 14., h / 2.)
            };
            let text = android::date(&self.calendar.now);
            let style = TextStyle {
                size: date_size,
                line_height: date_h,
                ..TextStyle::title_medium()
            };
            let label = fit_text(
                fonts,
                style,
                &text,
                (l.glance.w - x - 10.).min(600. + l.clock_offset() - x),
            );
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
        self.paint_dial(surface, fonts, theme, layout.clock_geometry());
    }
    pub(super) fn paint_dial(
        &self,
        surface: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        (cx, cy, radius): (f32, f32, f32),
    ) {
        use std::f32::consts::{FRAC_PI_2, TAU};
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
