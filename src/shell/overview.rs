//! Android-style app identity strips and actions; live pixels are composed on the GPU.
use super::*;
use crate::desktop::split::Side;

/// Footer-local rectangles shared by painting and transformed pointer routing.
pub fn recent_action_rects(width: f32) -> [RectF; 2] {
    let gap = 12.0f32.min(width / 5.0);
    let button_w = ((width - gap) / 2.0).clamp(1.0, 112.0);
    let x = (width - 2.0 * button_w - gap).max(0.0);
    let h = (config::design().overview.footer_height - 16.0).max(1.0);
    [
        RectF {
            x,
            y: 8.0,
            w: button_w,
            h,
        },
        RectF {
            x: x + button_w + gap,
            y: 8.0,
            w: button_w,
            h,
        },
    ]
}

impl Shell {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_recent_card(
        &self,
        theme: &Theme,
        fonts: &mut Fonts,
        meta: &WindowMeta,
        size: (f32, f32),
        side: Option<Side>,
        focused: bool,
    ) -> Surface {
        let d = &config::design().overview;
        let (w, h) = size;
        let mut s = Surface::new(
            w.ceil() as u32,
            (h + d.app_header_height + d.footer_height).ceil() as u32,
        );
        let badge = d.app_header_height * 0.7;
        let label_style = material::body();
        let label = fit_text(fonts, label_style, &meta.title, (w - badge - 36.0).max(1.0));
        let identity_width = (badge + 28.0 + fonts.text_width_styled(label_style, &label)).min(w);
        s.fill_round_rect(
            0.0,
            2.0,
            identity_width,
            d.app_header_height - 4.0,
            (d.app_header_height - 4.0) / 2.0,
            if focused {
                theme.primary_container
            } else {
                theme.surface_container
            },
        );
        let icon = self.window_icon(meta);
        if !icon.paint(&mut s, (badge / 2.0, d.app_header_height / 2.0), badge) {
            s.circle(
                badge / 2.0,
                d.app_header_height / 2.0,
                badge / 2.0,
                theme.primary_fixed,
            );
            fonts.draw_icon_centered(
                &mut s,
                badge / 2.0,
                d.app_header_height / 2.0,
                config::icon_for_key(icon.key),
                config::design().statusbar.icon_size,
                theme.on_primary_fixed,
            );
        }
        fonts.draw_text_role(
            &mut s,
            badge + 12.0,
            (d.app_header_height - label_style.line_height) / 2.0,
            label_style,
            &label,
            if focused {
                theme.on_primary_container
            } else {
                theme.on_surface
            },
        );
        s.fill_round_rect(
            0.0,
            d.app_header_height,
            w,
            h,
            d.card_radius,
            theme.surface_container_low,
        );
        let footer_y = d.app_header_height + h;
        for (index, button) in recent_action_rects(w).into_iter().enumerate() {
            let active = index == 0 && side.is_some();
            let (icon, label) = match (index, side) {
                (1, _) => ("close", "Close"),
                (_, Some(Side::Left)) => ("arrow_back", "Left"),
                (_, Some(Side::Right)) => ("arrow_forward", "Right"),
                (_, None) => ("splitscreen", "Split"),
            };
            s.fill_round_rect(
                button.x,
                footer_y + button.y,
                button.w,
                button.h,
                button.h / 2.0,
                if active {
                    theme.primary_container
                } else {
                    theme.surface_container_high
                },
            );
            fonts.draw_icon_centered(
                &mut s,
                button.x + 22.0,
                footer_y + button.y + button.h / 2.0,
                icon,
                config::design().statusbar.icon_size,
                if active {
                    theme.on_primary_container
                } else {
                    theme.on_surface
                },
            );
            let label = fit_text(fonts, material::label(), label, (button.w - 44.0).max(1.0));
            fonts.draw_text_role(
                &mut s,
                button.x + 40.0,
                footer_y + button.y + (button.h - material::label().line_height) / 2.0,
                material::label(),
                &label,
                if active {
                    theme.on_primary_container
                } else {
                    theme.on_surface
                },
            );
        }
        s
    }
}
impl Shell {
    #[allow(clippy::too_many_arguments)]
    pub fn overview_card(
        &mut self,
        window: &Window,
        theme: &Theme,
        fonts: &mut Fonts,
        meta: &WindowMeta,
        size: (f32, f32),
        side: Option<Side>,
        focused: bool,
    ) -> MemoryRenderBuffer {
        let (w, h) = size;
        let key = KeyHash::new()
            .u64(theme.cache_key())
            .str(&meta.title)
            .str(&meta.app_id)
            .str(self.window_icon(meta).key)
            .u32(w.to_bits())
            .u32(h.to_bits())
            .bool(side.is_some())
            .bool(side == Some(Side::Right))
            .bool(focused)
            .finish();
        if let Some(piece) = self
            .overview_cards
            .get(window)
            .and_then(|cache| cache.iter().find(|p| p.key == key))
        {
            return piece.buffer.clone();
        }
        let surface = self.paint_recent_card(theme, fonts, meta, size, side, focused);
        let buffer = surface.to_memory_buffer();
        let cache = self.overview_cards.entry(window.clone()).or_default();
        cache.push(Piece {
            key,
            surface,
            buffer: buffer.clone(),
        });
        if cache.len() > 2 {
            cache.remove(0);
        }
        buffer
    }
    pub fn overview_header(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        w: f32,
        label: &str,
    ) -> MemoryRenderBuffer {
        let key = KeyHash::new()
            .u64(theme.cache_key())
            .str(label)
            .u32(w.to_bits())
            .finish();
        if self.overview_header.select(key) {
            return self.overview_header.as_ref().unwrap().buffer.clone();
        }
        let d = &config::design().overview;
        let mut s = Surface::new(w.ceil() as u32, d.header_height.ceil() as u32);
        let label = fit_text(
            fonts,
            TextStyle::title_medium(),
            label,
            (w - 2.0 * d.margin).max(1.0),
        );
        let text_w = fonts.text_width_styled(TextStyle::title_medium(), &label);
        fonts.draw_text_role(
            &mut s,
            (w - text_w) / 2.0,
            top_inset() + 12.0,
            TextStyle::title_medium(),
            &label,
            theme.on_surface,
        );
        let buffer = s.to_memory_buffer();
        self.overview_header.store(CachedLayer {
            key,
            surface: s,
            buffer: buffer.clone(),
        });
        buffer
    }
    pub fn retain_overview_cards(&mut self, windows: &[Window]) {
        self.overview_cards.retain(|w, _| windows.contains(w));
    }
}
