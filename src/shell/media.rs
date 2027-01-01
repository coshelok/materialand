//! One set of geometry for media painting, clipping and pointer input.
use super::*;
use crate::system::media::Command;
const COMMANDS: [Command; 3] = [Command::Previous, Command::PlayPause, Command::Next];

fn button(width: f32, index: usize) -> RectF {
    let side = ((width - 16.) / 4.).clamp(1., 48.);
    RectF {
        x: width - 8. - (3 - index) as f32 * side,
        y: (96. - side) / 2.,
        w: side,
        h: side,
    }
}

impl Shell {
    pub fn invalidate_media(&mut self) {
        self.home.player_changed(
            self.player.is_some(),
            self.reduce_motion
                || !self.home_active
                || self.quick_settings_open
                || self.launcher_open,
        );
        self.media_revision = self.media_revision.wrapping_add(1);
        self.player_layer = LayerCache::default();
    }
    pub fn media_height(&self) -> f32 {
        if self.player.is_some() {
            96. + material::CARD_GAP
        } else {
            0.
        }
    }
    pub fn tile_inset(&self) -> f32 {
        if smart_dock()
            && !self.notifications_open
            && self.connection_page.is_none()
            && !self.appearance_page
        {
            self.media_height()
        } else {
            0.
        }
    }
    pub(super) fn player_rect(&self, card: RectF, top: f32, scroll: f32) -> RectF {
        let inset = config::design().quick_settings.padding;
        RectF {
            x: card.x + inset,
            y: card.y + top - scroll,
            w: (card.w - 2. * inset).max(1.),
            h: 96.,
        }
    }
    pub fn media_hit(&self, w: f32, h: f32, pos: Point<f64, Logical>) -> Option<Command> {
        let player = self.player.as_ref()?;
        let notifications = shade_split(w) || self.notifications_open;
        let (panel, top, scroll) = if notifications {
            (
                notification_panel(w, h),
                notification_top(w),
                if shade_split(w) {
                    self.notice_scroll.value()
                } else {
                    self.shade_scroll
                },
            )
        } else if self.tile_inset() > 0. {
            (
                quick_settings_rect(w, h),
                quick_tiles_top(),
                self.shade_scroll,
            )
        } else {
            return None;
        };
        let footer = if notifications {
            super::notifications::notification_footer_height()
        } else {
            0.
        };
        if pos.y < f64::from(panel.y + top) || pos.y >= f64::from(panel.bottom() - footer) {
            return None;
        }
        let mut pos = pos;
        if notifications {
            if let Some(gap) = self.notice_gap(w, h) {
                pos.y = f64::from(gap.unmap(pos.y as f32)?);
            }
        }
        let rect = self.player_rect(panel, top, scroll);
        if !rect.contains(pos) {
            return None;
        }
        let local = (pos.x - f64::from(rect.x), pos.y - f64::from(rect.y)).into();
        COMMANDS.into_iter().enumerate().find_map(|(i, cmd)| {
            (player.enabled[i] && button(rect.w, i).contains(local)).then_some(cmd)
        })
    }

    pub(super) fn paint_player(&self, s: &mut Surface, fonts: &mut Fonts, theme: &Theme, r: RectF) {
        let Some(p) = &self.player else { return };
        s.fill_round_rect(
            r.x,
            r.y,
            r.w,
            r.h,
            material::CARD_RADIUS,
            theme.secondary_container,
        );
        let inset = if android_mode() && r.w > 408. {
            let cx = r.x + 54.;
            let cy = r.y + r.h / 2.;
            s.fill_round_rect(cx - 34., cy - 34., 68., 68., 19., theme.tertiary);
            for (i, height) in [10., 23., 38., 18., 30., 16., 8.].into_iter().enumerate() {
                s.fill_round_rect(
                    cx - 23. + i as f32 * 7.,
                    cy - height / 2.,
                    4.,
                    height,
                    2.,
                    theme.on_tertiary,
                );
            }
            106.
        } else {
            18.
        };
        let width = (button(r.w, 0).x - inset - 8.).max(1.);
        for (text, style, dy) in [
            (p.title.as_str(), material::title(), 22.),
            (
                if p.failed {
                    ui("Playback command failed", "Не удалось управлять плеером")
                } else {
                    p.artist.as_str()
                },
                material::label(),
                52.,
            ),
        ] {
            let text = fit_text(fonts, style, text, width);
            fonts.draw_text_role(
                s,
                r.x + inset,
                r.y + dy,
                style,
                &text,
                theme.on_secondary_container,
            );
        }
        for (i, glyph) in [
            "skip_previous",
            if p.playing { "pause" } else { "play_arrow" },
            "skip_next",
        ]
        .into_iter()
        .enumerate()
        {
            let b = button(r.w, i);
            let (x, y) = (r.x + b.x + b.w / 2., r.y + b.y + b.h / 2.);
            let mut color = theme.on_secondary_container;
            if i == 1 && p.enabled[i] {
                s.circle(x, y, b.w * 0.46, theme.primary);
                color = theme.on_primary;
            }
            if !p.enabled[i] {
                color = Theme::with_alpha(color, 0.36);
            }
            fonts.draw_icon_centered(s, x, y, glyph, b.w.min(28.), color);
        }
    }

    pub(super) fn player_buffer(
        &mut self,
        fonts: &mut Fonts,
        theme: &Theme,
        rect: RectF,
    ) -> MemoryRenderBuffer {
        let key = KeyHash::new().u64(theme.cache_key()).f32(rect.w).finish();
        if !self.player_layer.select(key) {
            let mut surface = Surface::new(rect.w.ceil() as u32, rect.h.ceil() as u32);
            self.paint_player(
                &mut surface,
                fonts,
                theme,
                RectF {
                    x: 0.,
                    y: 0.,
                    ..rect
                },
            );
            let buffer = surface.to_memory_buffer();
            self.player_layer.store(CachedLayer {
                surface,
                buffer,
                key,
            });
        }
        self.player_layer.as_ref().unwrap().buffer.clone()
    }
}
