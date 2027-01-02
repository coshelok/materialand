//! Launcher layer and GPU animation.
use super::*;
impl Shell {
    pub(crate) fn scrim_buffer(&mut self, theme: &Theme) -> MemoryRenderBuffer {
        let key = theme.cache_key();
        if let Some((k, buf)) = &self.scrim_cache {
            if *k == key {
                return buf.clone();
            }
        }
        let mut s = Surface::new(1, 1);
        s.clear(theme.scrim);
        let buf = s.to_memory_buffer();
        self.scrim_cache = Some((key, buf.clone()));
        buf
    }
    pub fn render_launcher(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        win_w: f32,
        win_h: f32,
        progress: f32,
        mask: Option<CircleMask>,
    ) -> OverlayFrame {
        let design = crate::config::design();
        let p = progress.clamp(0.0, 1.0);
        let content_alpha = if tablet_mode() && design.launcher.fullscreen {
            1.0
        } else {
            p
        };
        let card = launcher_card(win_w, win_h);
        let pad = design.launcher.shadow_spread + design.launcher.shadow_extra_padding;
        // Top-left of the content layer in screen space.
        let ox = card.x - pad;
        let oy = card.y - pad;

        // Content layer: laid out at its final geometry, cached across frames.
        let header_key = self.launcher_header_key(win_w, win_h, theme);
        let layer_key = KeyHash::new()
            .u64(header_key)
            .str(&self.launcher_query)
            .bool(self.search_results().is_empty())
            .finish();
        if (!android_mode() || mask.is_some()) && !self.launcher_layer.select(layer_key) {
            let mut layer = Surface::new(
                (card.w + 2.0 * pad).ceil() as u32,
                (card.h + 2.0 * pad).ceil() as u32,
            );
            self.paint_launcher_layer(&mut layer, fonts, theme, win_w, win_h);
            let buffer = layer.to_memory_buffer();
            self.launcher_layer.store(CachedLayer {
                key: layer_key,
                surface: layer,
                buffer,
            });
        }

        // Container transform: the card morphs from the control that opened it
        // into its final rectangle while it fades in.
        let placement = self.launcher_placement(win_w, win_h, progress);
        let anim = placement.target;
        let sx = (anim.w / card.w).clamp(0.01, design.motion.overshoot_limit);
        let sy = (anim.h / card.h).clamp(0.01, design.motion.overshoot_limit);

        let layout = self.result_layout(win_w, win_h);
        let viewport = layout.viewport;
        let filtered = self.search_results();
        let scroll = self.launcher_scroll();
        let visible = layout.visible(scroll, filtered.len());
        let selected = if layout.grid {
            self.launcher_selection
        } else {
            Some(self.selected_result(win_w, win_h))
        };
        if let Some(mask) = mask {
            // Radial reveal: the circular clip is applied on the CPU, so the
            // card and the press pieces are composited into one surface first.
            let cached = self.launcher_layer.as_ref().expect("just cached");
            let mut content = cached.surface.duplicate();
            let mut grid = Surface::new(viewport.w.ceil() as u32, viewport.h.ceil() as u32);
            for slot in visible {
                let r = layout.rect(slot, scroll);
                let mut tile = Surface::new(r.w.ceil() as u32, r.h.ceil() as u32);
                self.draw_result(
                    &mut tile,
                    fonts,
                    theme,
                    filtered[slot],
                    self.highlight(slot, selected),
                    layout.for_result(&filtered, slot),
                    1.,
                );
                grid.blit(
                    &tile,
                    SkTransform::from_translate(r.x - viewport.x, r.y - viewport.y),
                    1.,
                    None,
                );
            }
            content.blit(
                &grid,
                SkTransform::from_translate(viewport.x - ox, viewport.y - oy),
                1.0,
                None,
            );

            for (press, (px, py)) in self.launcher_press_surfaces(fonts, theme, win_w, win_h) {
                content.blit(
                    &press,
                    SkTransform::from_translate(px - ox, py - oy),
                    1.0,
                    None,
                );
            }
            let mut s = Surface::new(win_w as u32, win_h as u32);
            s.clear(Theme::with_alpha(
                theme.scrim,
                design.launcher.scrim_alpha
                    * crate::motion::smooth_opacity(if android_mode() { p * 1.7 } else { p }),
            ));
            let transform = SkTransform::from_scale(sx, sy)
                .post_translate(anim.x - pad * sx, anim.y - pad * sy);
            s.blit(&content, transform, content_alpha, None);
            let (buffer, loc) = masked_from(
                &s,
                Some(mask),
                &s.to_memory_buffer(),
                Point::from((0.0, 0.0)),
            );
            return OverlayFrame::single(buffer, loc, None, 1.0);
        }

        // GPU path: a stretched 1x1 scrim, the scaled card layer, then one
        // small overlay per pressed tile.
        let mut pieces: Vec<(LayerFrame, f32)> = Vec::with_capacity(2);
        if p > 0.001 {
            pieces.push((
                LayerFrame {
                    rounded: None,
                    source: None,
                    buffer: self.scrim_buffer(theme),
                    loc: Point::from((0.0, 0.0)),
                    size: Some(Size::from((win_w.round() as i32, win_h.round() as i32))),
                },
                design.launcher.scrim_alpha
                    * crate::motion::smooth_opacity(if android_mode() { p * 1.7 } else { p }),
            ));
        }
        if android_mode() {
            let start = pieces.len();
            self.drawer_surfaces(
                &mut pieces,
                theme,
                fonts,
                (win_w, win_h),
                placement,
                header_key,
            );
            if !design.launcher.fullscreen {
                for (_, alpha) in &mut pieces[start..] {
                    *alpha *= content_alpha;
                }
            }
        } else {
            let layer = self.launcher_layer.as_ref().expect("just cached");
            let layer_w = layer.surface.width() as f32;
            let layer_h = layer.surface.pixmap.height() as f32;
            pieces.push((
                LayerFrame {
                    rounded: None,
                    source: None,
                    buffer: layer.buffer.clone(),
                    loc: Point::from(((anim.x - pad * sx) as f64, (anim.y - pad * sy) as f64)),
                    size: Some(Size::from((
                        (layer_w * sx).round() as i32,
                        (layer_h * sy).round() as i32,
                    ))),
                },
                content_alpha,
            ));
        }
        for slot in visible {
            let tile = layout.rect(slot, scroll);
            if tile.bottom() <= viewport.y {
                continue;
            }
            let reveal = if android_mode() && p < 1. {
                layout.row_reveal(tile, p)
            } else {
                1.
            };
            if reveal <= 0.001 {
                continue;
            }
            // Feedback replaces one tile before the common crop and reveal.
            // Drawing over the sheet a second time used to restore the full
            // size and opacity of whichever row was pressed mid-gesture.
            let row = layout.for_result(&filtered, slot);
            let buffer =
                if let Some(tile) = self.pressed_result(fonts, theme, row, slot, filtered[slot]) {
                    tile.to_memory_buffer()
                } else {
                    self.result_tile(
                        fonts,
                        theme,
                        filtered[slot],
                        self.highlight(slot, selected),
                        row,
                    )
                };
            if let Some(mut layer) = LayerFrame::clipped(buffer, tile, viewport, placement) {
                let mut alpha = content_alpha;
                if android_mode() && p < 1. {
                    // Scale cached rows inside their own hit boxes. No raster
                    // work on a drag, and no separate timeline on reversal.
                    alpha *= reveal;
                    let size = layer.size.as_mut().unwrap();
                    let shrink = layout.row_shrink(reveal);
                    let dx = (size.w as f32 * shrink / 2.).round() as i32;
                    let dy = (size.h as f32 * shrink / 2.).round() as i32;
                    size.w = (size.w - 2 * dx).max(1);
                    size.h = (size.h - 2 * dy).max(1);
                    layer.loc.x += f64::from(dx);
                    layer.loc.y += f64::from(dy * 2);
                }
                let index = pieces.len();
                pieces.push((layer, alpha));
                if let SearchItem::App(i) = filtered[slot] {
                    if let Some(value) = self.notice_dots.scale(&self.apps[i]) {
                        let icon = row.icon(RectF {
                            x: 0.,
                            y: 0.,
                            ..tile
                        });
                        let k = self.press_scale(PressKey::Launcher(slot));
                        let pad = (1. - k) * icon.w / 2.;
                        let icon = RectF {
                            x: icon.x + pad,
                            y: icon.y + pad,
                            w: icon.w * k,
                            h: icon.h * k,
                        };
                        self.notice_dots
                            .append(&mut pieces, index, icon, value, theme);
                    }
                }
            }
        }
        let max = layout.scroll_max(filtered.len());
        if max > 0.0 && self.alphabet_rect(win_w, win_h).is_none() {
            let thumb = (viewport.h * viewport.h / (viewport.h + max))
                .max(design.launcher.scrollbar_min_height)
                .min(viewport.h);
            let width = design.launcher.scrollbar_width;
            let key = KeyHash::new()
                .u64(theme.cache_key())
                .f32(width)
                .f32(thumb)
                .finish();
            if !self.launcher_scrollbar.select(key) {
                let mut surface = Surface::new(width.ceil() as u32, thumb.ceil() as u32);
                surface.fill_round_rect(
                    0.0,
                    0.0,
                    width,
                    thumb,
                    width / 2.0,
                    Theme::with_alpha(theme.on_surface_variant, design.launcher.scrollbar_alpha),
                );
                let buffer = surface.to_memory_buffer();
                self.launcher_scrollbar.store(CachedLayer {
                    key,
                    surface,
                    buffer,
                });
            }
            let r = self
                .launcher_placement(win_w, win_h, progress)
                .map_rect(RectF {
                    x: if android_mode() && !layout.grid {
                        (viewport.right() + 8.).min(card.right() - width - 2.)
                    } else {
                        card.right() - design.launcher.scrollbar_right
                    },
                    y: viewport.y
                        + (viewport.h - thumb) * (self.launcher_scroll() / max).clamp(0.0, 1.0),
                    w: width,
                    h: thumb,
                });
            pieces.push((
                LayerFrame {
                    rounded: None,
                    buffer: self.launcher_scrollbar.as_ref().unwrap().buffer.clone(),
                    source: None,
                    loc: (f64::from(r.x), f64::from(r.y)).into(),
                    size: Some((r.w.ceil() as i32, r.h.ceil() as i32).into()),
                },
                content_alpha,
            ));
        }
        if android_mode() && self.press_search == Some(LauncherHit::Alphabet) {
            if let Some((bubble, alpha)) =
                self.alphabet_bubble(theme, fonts, win_w, win_h, placement)
            {
                pieces.push((bubble, alpha * content_alpha));
            }
        }
        if android_mode() && design.launcher.fullscreen {
            pieces.extend(self.drawer_navigation_fade(theme, card, p));
        }
        let compact_android = android_mode() && !design.launcher.fullscreen;
        if compact_android || (!android_mode() && tablet_mode() && design.launcher.fullscreen) {
            let scrim_count = usize::from(p > 0.001);
            for (piece, _) in pieces.iter_mut().skip(scrim_count) {
                piece.rounded = Some(RoundedClip {
                    rect: anim,
                    radius: sheet_radius() * if compact_android { sx.min(sy) } else { 1. },
                });
            }
        }
        OverlayFrame { pieces }
    }
    fn launcher_header_key(&self, win_w: f32, win_h: f32, theme: &Theme) -> u64 {
        KeyHash::new()
            .i32(win_w.round() as i32)
            .i32(win_h.round() as i32)
            .u64(theme.cache_key())
            .u64(self.scope() as u64)
            .u64(match self.press_search {
                Some(LauncherHit::Scope(scope)) => scope as u64 + 1,
                Some(LauncherHit::Clear) => 5,
                Some(LauncherHit::Dismiss) => 6,
                Some(LauncherHit::Settings) => 7,
                _ => 0,
            })
            .bool(self.launcher_query.is_empty())
            .bool(self.launcher_query.trim().is_empty())
            .finish()
    }
    pub(super) fn paint_launcher_layer(
        &self,
        layer: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        win_w: f32,
        win_h: f32,
    ) {
        let design = crate::config::design();
        let card = launcher_card(win_w, win_h);
        // The elevation shadow is baked in: it scales with the container, so
        // it must not be redrawn on every animation frame.
        let pad = design.launcher.shadow_spread + design.launcher.shadow_extra_padding;
        let ox = card.x - pad;
        let oy = card.y - pad;
        let fullscreen = tablet_mode() && design.launcher.fullscreen;
        if android_mode() && fullscreen {
            layer.clear(theme.surface_container_low);
            self.paint_search_header(layer, fonts, theme, (win_w, win_h), (ox, oy));
            return;
        }
        if !fullscreen {
            layer.shadow_round_rect(
                pad,
                pad,
                card.w,
                card.h,
                design.shape.extra_extra_large,
                design.launcher.shadow_spread,
                theme.shadow,
            );
        }
        layer.fill_round_rect(
            pad,
            pad,
            card.w,
            card.h,
            design.shape.extra_extra_large,
            theme.surface_container_low,
        );
        if !fullscreen && !android_mode() {
            layer.fill_round_rect(
                pad + card.w / 2.0 - design.launcher.handle_width / 2.0,
                pad + design.launcher.handle_y,
                design.launcher.handle_width,
                design.launcher.handle_height,
                design.launcher.handle_height / 2.0,
                theme.surface_container_highest,
            );
        }

        self.paint_search_header(layer, fonts, theme, (win_w, win_h), (ox, oy));
    }
    fn pressed_result(
        &self,
        fonts: &mut Fonts,
        theme: &Theme,
        row: ResultLayout,
        slot: usize,
        item: SearchItem,
    ) -> Option<Surface> {
        if self.press.is_empty() {
            return None;
        }
        let key = PressKey::Launcher(slot);
        let anim = self.press.get(&key)?;
        if !anim.pressed && anim.ripple.is_none() && anim.scale.settled() {
            return None;
        }
        let rect = row.rect(slot, 0.);
        let mut s = Surface::new(rect.w.ceil() as u32, rect.h.ceil() as u32);
        self.draw_result(
            &mut s,
            fonts,
            theme,
            item,
            search_paint::Highlight::Selected,
            row,
            anim.scale.value(),
        );
        if anim.ripple.is_some() {
            let clip = if android_mode() && !row.grid {
                row.row_path()
            } else {
                round_rect_path(0., 0., rect.w, rect.h, config::design().shape.large)
            };
            self.draw_ripple(&mut s, key, &clip, theme.on_surface);
        }
        Some(s)
    }
    pub(super) fn launcher_press_surfaces(
        &self,
        fonts: &mut Fonts,
        theme: &Theme,
        win_w: f32,
        win_h: f32,
    ) -> Vec<(Surface, (f32, f32))> {
        let mut out = Vec::new();
        if self.press.is_empty() {
            return out;
        }
        let layout = self.result_layout(win_w, win_h);
        let viewport = layout.viewport;
        let filtered = self.search_results();
        for slot in layout.visible(self.launcher_scroll(), filtered.len()) {
            let row = layout.for_result(&filtered, slot);
            let Some(s) = self.pressed_result(fonts, theme, row, slot, filtered[slot]) else {
                continue;
            };
            let rect = row.rect(slot, self.launcher_scroll());
            let (tx, ty) = (rect.x, rect.y);
            let left = (viewport.x - tx).max(0.0).ceil();
            let top = (viewport.y - ty).max(0.0).ceil();
            let right = (viewport.right() - tx).min(rect.w).floor();
            let bottom = (viewport.bottom() - ty).min(rect.h).floor();
            if right <= left || bottom <= top {
                continue;
            }
            let mut cropped = Surface::new((right - left) as u32, (bottom - top) as u32);
            // The radial CPU fallback overlays its pressed state on top
            // of an already painted tile. Cover the idle icon underneath.
            cropped.clear(theme.surface_container_low);
            cropped.blit(&s, SkTransform::from_translate(-left, -top), 1.0, None);
            out.push((cropped, (tx + left, ty + top)));
        }
        out
    }
}
