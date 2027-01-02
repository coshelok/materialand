//! Fixed header and a GPU-cropped body share one cached shade texture.
use super::*;

/// Keep only a viewport plus one scroll page in the raster cache. A long
/// history can otherwise exceed both GPU texture limits and system memory.
fn notification_page(height: f32, max: f32, scroll: f32) -> (f32, f32, f32) {
    let extra = height.clamp(1., 1024.).ceil().min(max);
    let scroll = scroll.clamp(0., max);
    let base = if max > extra {
        (scroll / extra).floor() * extra
    } else {
        0.
    };
    let base = base.min(max - extra);
    (base, extra, scroll - base)
}

impl Shell {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_tablet_shade(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
        progress: f32,
        brightness: f32,
        variant: ColorVariant,
    ) -> OverlayFrame {
        let split = shade_split(w);
        let notifications_open = self.notifications_open;
        if split {
            self.notifications_open = false;
        }
        let mut column = |shell: &mut Self| {
            shell.render_control_column(theme, fonts, w, h, progress, brightness, variant)
        };
        let mut frame = if let Some(reveal) = self.style_reveal(w, h) {
            // The two-slot cache holds both endpoints. Compose them in the
            // same order on reversal, even when input has already changed owners.
            let page = self.appearance_page;
            let scroll = self.shade_scroll;
            self.appearance_page = false;
            self.shade_scroll = reveal.root_scroll;
            let mut controls = column(self);
            self.appearance_page = true;
            self.shade_scroll = reveal.style_scroll;
            let style = column(self);
            self.appearance_page = page;
            self.shade_scroll = scroll;
            // Each column starts with an output scrim. Draw it exactly once.
            for (mut layer, alpha) in style.pieces.into_iter().skip(1) {
                layer.rounded = Some(reveal.clip);
                controls.pieces.push((layer, alpha * reveal.opacity));
            }
            controls
        } else {
            column(self)
        };
        self.append_tile_editor(&mut frame, fonts, theme, w, h);
        self.notifications_open = notifications_open;
        if split {
            // While a draft owns input the other column remains live, but
            // visually recedes until the editor is dismissed.
            let opacity = self
                .tile_editor
                .as_ref()
                .map_or(1., |e| 1. - 0.6 * e.progress.value());
            frame.pieces.extend(
                self.render_notification_column(theme, fonts, w, h, progress)
                    .pieces
                    .into_iter()
                    .map(|(layer, alpha)| (layer, alpha * opacity)),
            );
        }
        self.reveal_shade_frame(&mut frame, theme, w, h, progress);
        frame
    }

    #[allow(clippy::too_many_arguments)]
    fn render_control_column(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
        progress: f32,
        brightness: f32,
        variant: ColorVariant,
    ) -> OverlayFrame {
        let rect = quick_settings_rect(w, h);
        let split = shade_split(w);
        let pad = config::design().shadow.padding;
        let limit = self.shade_scroll_limit(w, h);
        let (base, max, local_scroll) = if self.notifications_open {
            notification_page(rect.h, limit, self.shade_scroll)
        } else {
            (0., limit, self.shade_scroll.clamp(0., limit))
        };
        let full = RectF {
            h: rect.h + max,
            ..rect
        };
        // Animate a single control without redrawing an entire panel.
        let separate_tiles = android_mode()
            && !self.notifications_open
            && self.connection_page.is_none()
            && !self.appearance_page;
        let style = android_mode() && self.appearance_page && !self.notifications_open;
        let stable = separate_tiles
            || style
            || (self.appearance_page || self.switches.iter().all(|s| s.settled()))
                && !self
                    .press
                    .keys()
                    .any(|k| matches!(k, PressKey::Tile(_) | PressKey::Chip(_)));
        let theme_key = theme.cache_key();
        let mut key = KeyHash::new()
            .u64(theme_key)
            .f32(full.w)
            .f32(full.h)
            .str(&self.clock)
            .str(&self.calendar.now.date_text())
            .str(self.appearance_error.as_deref().unwrap_or(""))
            .u64(
                if separate_tiles || android_mode() && self.appearance_page {
                    0
                } else {
                    self.status_revision
                },
            )
            .str(self.system_status.error.as_deref().unwrap_or(""))
            .u64(if self.notifications_open {
                self.media_revision
            } else {
                0
            })
            .u64(if self.notifications_open {
                self.notifications.revision
            } else {
                0
            })
            .f32(base)
            .bool(self.notifications_open)
            .bool(split)
            .bool(self.appearance_page)
            .bool(self.using_system_palette)
            .str(&format!("{:?}", self.connection_page))
            .str(variant.name())
            .f32(if android_mode() { 0. } else { brightness })
            .bool(self.brightness_available)
            .bool(self.brightness_error)
            .bool(self.night_light_available);
        if separate_tiles || android_mode() && self.appearance_page {
            // Volume, connection and discovery data live on their own
            // textures. The only device information in the header is charge.
            if let Some(battery) = &self.system_status.battery {
                key = key
                    .u32(battery.percent.into())
                    .bool(battery.charging)
                    .bool(battery.plugged);
            }
        }
        if self.notifications_open {
            key = key
                .bool(self.notifications.available)
                .bool(self.notifications.quiet)
                .str(self.notifications.error.as_deref().unwrap_or(""));
        }
        if !separate_tiles && !self.appearance_page {
            for switch in &self.switches {
                key = key.f32(switch.value());
            }
        }
        let key = key.finish();
        if !stable || !self.qs_layer.select(key) {
            let mut surface = Surface::new(
                (full.w + 2.0 * pad).ceil() as u32,
                (full.h + 2.0 * pad).ceil() as u32,
            );
            let scroll = self.shade_scroll;
            self.shade_scroll = base;
            self.paint_quick_settings(
                &mut surface,
                fonts,
                theme,
                full,
                brightness,
                variant,
                split,
                separate_tiles,
            );
            self.shade_scroll = scroll;
            let buffer = surface.to_memory_buffer();
            self.qs_layer.store(CachedLayer {
                key,
                surface,
                buffer,
            });
        }
        let backdrop_key = KeyHash::new().u64(theme_key).str("shade scrim").finish();
        if !self.shade_backdrop.select(backdrop_key) {
            let mut surface = Surface::new(1, 1);
            surface.clear(if android_mode() {
                theme.scrim
            } else {
                theme.surface_container_low
            });
            let buffer = surface.to_memory_buffer();
            self.shade_backdrop.store(CachedLayer {
                key: backdrop_key,
                surface,
                buffer,
            });
        }
        let placement = self.quick_settings_placement(w, h, progress);
        let target = if separate_tiles && progress == 1. {
            controls_face(placement.target)
        } else {
            placement.target
        };
        let alpha = 1.0;
        let mut frame = OverlayFrame::single(
            self.shade_backdrop.as_ref().unwrap().buffer.clone(),
            (0.0, 0.0).into(),
            Some((w.ceil() as i32, h.ceil() as i32).into()),
            if android_mode() {
                crate::motion::smooth_opacity(progress * 1.7)
                    * if theme.is_dark { 0.34 } else { 0.50 }
            } else {
                crate::motion::smooth_opacity(progress * 3.0)
            },
        );
        // Keep notification actions in a fixed footer on single-column layouts too.
        let footer = if self.notifications_open {
            super::notifications::notification_footer_height()
        } else {
            0.
        };
        let header = (if self.notifications_open {
            notification_top(w)
        } else if self.connection_page.is_some() {
            connection_content_top() + 48.0
        } else {
            controls_header(rect, self.appearance_page)
        })
        .min(rect.h);
        for (y, height, scroll) in [
            (0.0, header, 0.0),
            (header, rect.h - header - footer, local_scroll),
            (rect.h - footer, footer, max),
        ] {
            if height < 1.0 {
                continue;
            }
            let r = placement.map_rect(RectF {
                y: rect.y + y,
                h: height,
                ..rect
            });
            frame.pieces.push((
                LayerFrame {
                    rounded: Some(RoundedClip {
                        rect: target,
                        radius: sheet_radius(),
                    }),
                    buffer: self.qs_layer.as_ref().unwrap().buffer.clone(),
                    source: Some(RectF {
                        x: pad,
                        y: pad + y + scroll,
                        w: rect.w,
                        h: height,
                    }),
                    loc: (f64::from(r.x), f64::from(r.y)).into(),
                    size: Some((r.w.round() as i32, r.h.round() as i32).into()),
                },
                alpha,
            ));
        }
        if style && progress == 1. {
            self.append_style_feedback(&mut frame, theme, rect, local_scroll);
        }
        if separate_tiles {
            self.append_control_tiles(&mut frame, fonts, theme, placement, brightness, 1.);
            let mut levels = self.render_levels(theme, fonts, w, h, brightness);
            if header < quick_tiles_top() {
                let top = rect.y + header;
                let y = levels.loc.y as f32 - local_scroll;
                let crop = (top - y).max(0.);
                let source = levels.source.as_mut().unwrap();
                source.y += crop;
                source.h = (source.h - crop).min(rect.bottom() - y.max(top));
                levels.loc.y = f64::from(y.max(top));
                levels.size.as_mut().unwrap().h = source.h.round() as i32;
            }
            if levels.size.is_some_and(|s| s.h > 0) {
                frame.pieces.push((levels, 1.));
            }
        }
        frame
    }

    fn render_notification_column(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
        progress: f32,
    ) -> OverlayFrame {
        let rect = notification_panel(w, h);
        let (base, max, local_scroll) = notification_page(
            rect.h,
            self.notification_scroll_max(w, h),
            self.notice_scroll.value(),
        );
        let full = RectF {
            h: rect.h + max,
            ..rect
        };
        let top = notification_top(w);
        let footer = super::notifications::notification_footer_height();
        let header = top;
        let key = KeyHash::new()
            .u64(theme.cache_key())
            .u64(self.notifications.revision)
            .f32(base)
            .u64(self.media_revision)
            .bool(self.notifications.available)
            .bool(self.notifications.quiet)
            .str(self.notifications.error.as_deref().unwrap_or(""))
            .f32(full.w)
            .f32(full.h)
            .finish();
        if !self.notice_layer.select(key) {
            let mut surface = Surface::new(full.w.ceil() as u32, full.h.ceil() as u32);
            if android_mode() && !self.empty_notice_column() {
                self.paint_notice_header(&mut surface, fonts, theme, full);
            }
            self.paint_notification_content(&mut surface, fonts, theme, full, 0.0, top, base);
            let buffer = surface.to_memory_buffer();
            self.notice_layer.store(CachedLayer {
                key,
                surface,
                buffer,
            });
        }
        let placement = self.quick_settings_placement(w, h, progress);
        let dy = placement.target.y - placement.source.y;
        let mut frame = OverlayFrame { pieces: vec![] };
        for (y, height, source_y) in [
            (0.0, header, 0.0),
            (
                header,
                (rect.h - header - footer).max(0.0),
                header + local_scroll,
            ),
            (rect.h - footer, footer, full.h - footer),
        ] {
            if height < 1.0 {
                continue;
            }
            frame.pieces.push((
                LayerFrame {
                    rounded: Some(RoundedClip {
                        rect: RectF {
                            y: rect.y + dy,
                            ..rect
                        },
                        radius: sheet_radius(),
                    }),
                    buffer: self.notice_layer.as_ref().unwrap().buffer.clone(),
                    source: Some(RectF {
                        x: 0.0,
                        y: source_y,
                        w: rect.w,
                        h: height,
                    }),
                    loc: (f64::from(rect.x), f64::from(rect.y + y + dy)).into(),
                    size: Some((rect.w.round() as i32, height.round() as i32).into()),
                },
                1.0,
            ));
        }
        self.present_notice_stack(&mut frame, rect, theme.cache_key(), progress);
        frame
    }
}
