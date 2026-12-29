//! Cached date, time and calendar raster layer.
use super::*;
impl Shell {
    pub fn render_calendar(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
        mask: Option<CircleMask>,
    ) -> OverlayFrame {
        let design = crate::config::design();
        let card = calendar_rect(w, h);
        let pad = design.shadow.padding;
        let now = &self.calendar.now;
        let picker = android_mode();
        let key = KeyHash::new()
            .u64(theme.cache_key())
            .i32(now.year)
            .u32(now.month)
            .u32(now.day)
            .u32(now.weekday as u32)
            .u32(now.hour)
            .u32(now.minute)
            .u32(if picker { 0 } else { now.second })
            .str(&now.zone)
            .i32(self.calendar.year)
            .u32(self.calendar.month)
            .u32(card.w as u32)
            .u32(card.h as u32)
            .u32(self.calendar.selected_day.unwrap_or(0))
            .u32(match self.calendar.pressed {
                None => 0,
                Some(CalendarAction::Previous) => 1,
                Some(CalendarAction::Today) => 2,
                Some(CalendarAction::Next) => 3,
                Some(CalendarAction::Cell(i)) => 4 + u32::from(i),
            })
            .finish();
        let missing = !self.calendar_layer.select(key);
        if missing && picker {
            let mut s = Surface::new(
                (card.w + 2.0 * pad).ceil() as u32,
                (card.h + 2.0 * pad).ceil() as u32,
            );
            picker::Picker::new(RectF {
                x: pad,
                y: pad,
                ..card
            })
            .paint(&self.calendar, &mut s, fonts, theme);
            let buffer = s.to_memory_buffer();
            self.calendar_layer.store(CachedLayer {
                key,
                surface: s,
                buffer,
            });
        } else if missing {
            let mut s = Surface::new(
                (card.w + 2.0 * pad).ceil() as u32,
                (card.h + 2.0 * pad).ceil() as u32,
            );
            s.shadow_round_rect(
                pad,
                pad,
                card.w,
                card.h,
                design.shape.extra_large,
                design.shadow.spread,
                theme.shadow,
            );
            s.fill_round_rect(
                pad,
                pad,
                card.w,
                card.h,
                design.shape.extra_large,
                theme.surface_container_low,
            );
            // A distinct tonal surface groups month navigation and day cells.
            s.fill_round_rect(
                pad + 12.0,
                pad + design.calendar.nav_y - 12.0,
                card.w - 24.0,
                (card.h - design.calendar.nav_y).max(1.0),
                material::CARD_RADIUS,
                theme.surface_container,
            );
            let x = pad + design.calendar.padding;
            let now = &self.calendar.now;
            fonts.draw_text_role(
                &mut s,
                x,
                pad + design.calendar.heading_y,
                TextStyle::label_large(),
                "Date & time",
                theme.on_surface_variant,
            );
            let large = TextStyle {
                size: design.calendar.time_size,
                line_height: design.calendar.time_height,
                tracking: TextStyle::headline_small().tracking,
                kind: TextStyle::headline_small().kind,
            };
            fonts.draw_text_role(
                &mut s,
                x,
                pad + design.calendar.time_y,
                large,
                &now.seconds_text(),
                theme.on_surface,
            );
            let date = fit_text(
                fonts,
                material::body(),
                &now.date_text(),
                card.w - 2.0 * design.calendar.padding,
            );
            fonts.draw_text_role(
                &mut s,
                x,
                pad + design.calendar.date_y,
                material::body(),
                &date,
                theme.on_surface,
            );
            fonts.draw_text_role(
                &mut s,
                x,
                pad + design.calendar.zone_y,
                material::label(),
                &now.zone,
                theme.on_surface_variant,
            );
            let month = format!(
                "{} {}",
                MONTHS[(self.calendar.month - 1) as usize],
                self.calendar.year
            );
            fonts.draw_text_role(
                &mut s,
                x,
                pad + design.calendar.month_y,
                material::title(),
                &month,
                theme.on_surface,
            );
            for (action, icon) in [
                (CalendarAction::Previous, "chevron_left"),
                (CalendarAction::Next, "chevron_right"),
            ] {
                let Some(r) = nav_rect(card, action) else {
                    continue;
                };
                let (rx, ry) = (r.x - card.x + pad, r.y - card.y + pad);
                let color = if self.calendar.pressed == Some(action) {
                    theme.primary_container
                } else {
                    theme.surface_container_high
                };
                s.fill_round_rect(rx, ry, r.w, r.h, r.h / 2.0, color);
                fonts.draw_icon_centered(
                    &mut s,
                    rx + r.w / 2.0,
                    ry + r.h / 2.0,
                    icon,
                    design.calendar.nav_icon_size,
                    theme.on_surface,
                );
            }

            let cell = (card.w - 2.0 * design.calendar.grid_padding) / 7.0;
            let row_h = ((card.h - design.calendar.reserved_height) / 6.0).clamp(
                design.calendar.min_row_height,
                design.calendar.max_row_height,
            );
            for (i, label) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
                let tw = fonts.text_width_styled(material::label(), label);
                fonts.draw_text_role(
                    &mut s,
                    pad + design.calendar.grid_padding + (i as f32 + 0.5) * cell - tw / 2.0,
                    pad + design.calendar.weekdays_y,
                    material::label(),
                    label,
                    theme.on_surface_variant,
                );
            }
            let first = first_weekday(self.calendar.year, self.calendar.month);
            for day in 1..=days_in_month(self.calendar.year, self.calendar.month) {
                let index = first + day as usize - 1;
                let cx =
                    pad + design.calendar.grid_padding + (index % 7) as f32 * cell + cell / 2.0;
                let cy = pad + design.calendar.first_day_y + (index / 7) as f32 * row_h;
                let today = self.calendar.year == now.year
                    && self.calendar.month == now.month
                    && day == now.day;
                if today {
                    s.circle(
                        cx,
                        cy,
                        (row_h * design.calendar.today_radius_ratio)
                            .min(design.calendar.today_radius),
                        theme.primary,
                    );
                }
                let text = day.to_string();
                let tw = fonts.text_width_styled(material::body(), &text);
                fonts.draw_text_role(
                    &mut s,
                    cx - tw / 2.0,
                    cy - design.calendar.day_label_offset,
                    material::body(),
                    &text,
                    if today {
                        theme.on_primary
                    } else {
                        theme.on_surface
                    },
                );
            }
            let buffer = s.to_memory_buffer();
            self.calendar_layer.store(CachedLayer {
                key,
                surface: s,
                buffer,
            });
        }
        let cached = self.calendar_layer.as_ref().expect("calendar layer");
        let (scale, tx, ty) = self.calendar_placement(w, h).buffer_transform(pad);
        let loc = Point::from(((card.x - pad + tx) as f64, (card.y - pad + ty) as f64));
        let p = self.calendar_progress().clamp(0.0, 1.0);
        if let Some(mask) = mask {
            // Match other panels during the palette reveal.
            let mut surface = Surface::new(
                cached.surface.pixmap.width(),
                cached.surface.pixmap.height(),
            );
            surface.blit(
                &cached.surface,
                SkTransform::from_scale(scale, scale).post_translate(tx, ty),
                1.0,
                None,
            );
            let origin = Point::from(((card.x - pad) as f64, (card.y - pad) as f64));
            let (buffer, loc) =
                masked_from(&surface, Some(mask), &surface.to_memory_buffer(), origin);
            return OverlayFrame::single(buffer, loc, None, p);
        }
        OverlayFrame::single(
            cached.buffer.clone(),
            loc,
            Some(Size::from((
                (cached.surface.pixmap.width() as f32 * scale).round() as i32,
                (cached.surface.pixmap.height() as f32 * scale).round() as i32,
            ))),
            p,
        )
    }
}
