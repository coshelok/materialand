//! Cached app icons, fixed search and spring-driven home pages.
use super::*;
use crate::shell::placement::CardPlacement;

/// Tie each cached layer to the point where the rising sheet reaches it.
/// The middle of a row leads its edges. A reversed pull retraces the same path.
fn drawer_depth(progress: f32, sheet: RectF, x: f32, y: f32) -> f32 {
    let reach = ((sheet.bottom() - y) / sheet.h).clamp(0., 1.);
    let edge = (2. * (x - sheet.x) / sheet.w - 1.).abs().min(1.);
    let start = 0.20 * reach + 0.08 * edge;
    crate::motion::smooth_opacity((progress - start) / (0.20 + 0.52 * reach))
}

impl Shell {
    pub fn render_home(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
    ) -> OverlayFrame {
        let design = crate::config::design();
        self.home.last_size = (w, h);
        let progress = self.launcher_progress().clamp(0., 1.);
        let visibility = self.home_visibility.value().clamp(0., 1.);
        let android = design.navigation.mode == "android";
        if android && (progress >= 1. || visibility == 0.) {
            return OverlayFrame { pieces: Vec::new() };
        }
        let theme = &self.wallpaper_foreground(*theme);
        let layout = home_layout(w, h);
        let pages = self.home_pages(w, h) + usize::from(self.dragged_identity.is_some());
        let gap = design.home.page_dot_gap;
        let available = (layout.next.x - layout.previous.right() - 2. * gap).max(gap);
        let visible = pages.min((available / gap).floor().max(1.) as usize);
        let left = w / 2. - (visible - 1) as f32 * gap / 2.;
        let dot_y = layout.previous.y + design.home.nav_height / 2.;
        let theme_key = theme.cache_key();
        // The Android shelf and page controls are fixed. Avoid a mostly
        // transparent output-sized texture and keep time out of its key.
        let mut fixed = layout;
        if android && self.dragged_identity.is_none() && !self.home.remove_target {
            let top = (layout.grid.bottom() - 12.).max(layout.area.y);
            fixed.area.h = (layout.area.bottom() - top).max(1.);
            fixed.area.y = top;
        }
        let mut key = KeyHash::new().u64(theme_key);
        if !android {
            key = key.str(&self.calendar.now.date_text()).str(&self.clock);
        }
        let key = key
            .u32(w as u32)
            .u32(h as u32)
            .u32(visible as u32)
            .bool(pages > 1)
            .bool(self.manual_widgets())
            .bool(self.placing_widgets())
            .bool(self.dragged_identity.is_some())
            .bool(self.home.remove_target)
            .str(self.shortcut_error.as_deref().unwrap_or(""))
            .finish();
        if !self.home.cache.select(key) {
            let mut s = Surface::new(fixed.area.w.ceil() as u32, fixed.area.h.ceil() as u32);
            self.paint_home_widgets(&mut s, fonts, theme, fixed);
            if pages > 1 {
                if !android {
                    for (r, icon) in [
                        (layout.previous, "chevron_left"),
                        (layout.next, "chevron_right"),
                    ] {
                        fonts.draw_icon_centered(
                            &mut s,
                            r.x - layout.area.x + r.w / 2.0,
                            r.y - fixed.area.y + r.h / 2.0,
                            icon,
                            design.home.nav_icon_size,
                            theme.on_surface_variant,
                        );
                    }
                }
                for i in 0..visible {
                    s.circle(
                        left - layout.area.x + i as f32 * gap,
                        dot_y - fixed.area.y,
                        design.home.page_dot_radius,
                        if android {
                            Theme::with_alpha(theme.on_surface, 0.40)
                        } else {
                            theme.outline_variant
                        },
                    );
                }
            }
            if let Some(error) = &self.shortcut_error {
                let text = fit_text(fonts, TextStyle::body_small(), error, layout.area.w - 32.0);
                fonts.draw_text_role(
                    &mut s,
                    16.0,
                    fixed.area.h - 24.0,
                    TextStyle::body_small(),
                    &text,
                    theme.error,
                );
            }
            let buffer = s.to_memory_buffer();
            self.home.cache.store(CachedLayer {
                key,
                surface: s,
                buffer,
            });
        }
        let layer = self.home.cache.as_ref().expect("home layer");
        let mut frame = OverlayFrame::single(
            layer.buffer.clone(),
            (f64::from(fixed.area.x), f64::from(fixed.area.y)).into(),
            android.then(|| (fixed.area.w.ceil() as i32, fixed.area.h.ceil() as i32).into()),
            1.0,
        );
        if pages > 1 {
            // The dot follows fractional progress. Crossing the halfway
            // mark must not invalidate the entire wallpaper-sized layer.
            let position = self.home.position.value().clamp(0., (pages - 1) as f32);
            let start = (position - (visible / 2) as f32).clamp(0., (pages - visible) as f32);
            let (leading, trailing) = if android {
                self.page_arrows(&mut frame, layout, pages, theme, fonts);
                pager::span(position - start, gap)
            } else {
                ((position - start) * gap, (position - start) * gap)
            };
            let x = left + leading;
            let radius = design
                .home
                .page_dot_radius
                .min(design.home.nav_height * 0.5);
            let side = (radius * 2.).ceil().max(1.) as u32;
            let width = side + (trailing - leading).round() as u32;
            let c = side as f32 * 0.5;
            let key = KeyHash::new()
                .u64(theme_key)
                .f32(radius)
                .u32(width)
                .finish();
            if !self.home.page_dot.select(key) {
                let mut surface = Surface::new(width, side);
                surface.fill_round_rect(
                    0.,
                    0.,
                    width as f32,
                    side as f32,
                    radius,
                    theme.on_surface,
                );
                self.home.page_dot.store(CachedLayer {
                    key,
                    buffer: surface.to_memory_buffer(),
                    surface,
                });
            }
            frame.pieces.push((
                LayerFrame {
                    buffer: self.home.page_dot.as_ref().unwrap().buffer.clone(),
                    source: None,
                    loc: (f64::from(x - c), f64::from(dot_y - c)).into(),
                    size: Some((width as i32, side as i32).into()),
                    rounded: None,
                },
                1.,
            ));
        }
        if android {
            frame.pieces[0].0.source = Some(RectF {
                x: 0.,
                y: 0.,
                w: fixed.area.w.ceil(),
                h: fixed.area.h.ceil(),
            });
        }
        let viewport = layout::page_view(layout.grid);
        let placement = CardPlacement {
            source: viewport,
            target: viewport,
        };
        let cells = self.home.cells(layout);
        // Keep the moving target out of the full workspace raster. A swap
        // and a free drop share the same visual footprint and hit geometry.
        if let (Some(slot), Some(dragged)) = (self.home.drop_hint, self.dragged_identity.as_ref()) {
            let cell = layout.cell_at_slot(slot);
            let tile = layout.tile(cell, self.home.page as f32, 0.);
            let swap = cells.iter().any(|(id, c)| id != dragged && *c == cell);
            let key = KeyHash::new()
                .u64(theme.cache_key())
                .bool(swap)
                .f32(tile.w)
                .finish();
            if !self.home.drop_cache.select(key) {
                let side = tile.w.ceil() as u32;
                let mut surface = Surface::new(side, side);
                let ink = if swap { theme.tertiary } else { theme.primary };
                surface.fill_round_rect(
                    0.,
                    0.,
                    tile.w,
                    tile.h,
                    design.shape.large,
                    Theme::with_alpha(theme.surface_container_high, 0.84),
                );
                surface.stroke_round_rect(
                    2.,
                    2.,
                    tile.w - 4.,
                    tile.h - 4.,
                    design.shape.large,
                    3.,
                    ink,
                );
                fonts.draw_icon_centered(
                    &mut surface,
                    tile.w - 20.,
                    20.,
                    if swap { "swap_horiz" } else { "add" },
                    24.,
                    ink,
                );
                let buffer = surface.to_memory_buffer();
                self.home.drop_cache.store(CachedLayer {
                    key,
                    surface,
                    buffer,
                });
            }
            let buffer = self.home.drop_cache.as_ref().unwrap().buffer.clone();
            if let Some(layer) = LayerFrame::clipped(buffer, tile, layout.grid, placement) {
                frame.pieces.push((layer, 1.));
            }
        }
        let mut marked = Vec::new();
        for i in self.home_icon_order() {
            let app = self.home.apps[i].clone();
            let mut rect = self.home_tile_in(layout, &cells, i);
            if android {
                let width = self.home.caption_width();
                rect.x -= (width - rect.w) * 0.5;
                rect.w = width;
            }
            if rect.right() <= viewport.x
                || rect.x >= viewport.right()
                || rect.bottom() <= layout.grid.y
                || rect.y >= layout.grid.bottom()
            {
                continue;
            }
            let scale = self.press_scale(PressKey::Home(i));
            let dot = self.notice_dots.scale(&app);
            let local = RectF {
                x: 0.,
                y: 0.,
                ..rect
            };
            let pressed = self.home.pressed == Some(HomeHit::App(i));
            let buffer = self.app_tile(
                fonts,
                theme,
                &app,
                if android { 1. } else { scale },
                !android && pressed,
                true,
            );
            if android && (pressed || (1. - scale).abs() > 0.001) {
                // Split one cached texture at the caption. The app squashes
                // around its own center while the baseline stays stationary.
                let split = rect.y + design.apps.label_y.min(rect.h);
                let icon = RectF {
                    h: (split - viewport.y).min(viewport.h),
                    ..viewport
                };
                let label = RectF {
                    y: split.max(viewport.y),
                    h: viewport.bottom() - split.max(viewport.y),
                    ..viewport
                };
                if let Some(mut layer) = LayerFrame::clipped(buffer.clone(), rect, icon, placement)
                {
                    let cx = rect.x + rect.w * 0.5;
                    let cy = rect.y + design.apps.icon_center_y;
                    let loc = &mut layer.loc;
                    loc.x += (f64::from(cx) - loc.x) * f64::from(1. - scale);
                    loc.y += (f64::from(cy) - loc.y) * f64::from(1. - scale);
                    if let Some(size) = &mut layer.size {
                        size.w = (size.w as f32 * scale).round().max(1.) as i32;
                        size.h = (size.h as f32 * scale).round().max(1.) as i32;
                    }
                    if let Some(value) = dot {
                        marked.push((frame.pieces.len(), app_icon_rect(local), value));
                    }
                    frame.pieces.push((layer, if pressed { 0.88 } else { 1. }));
                }
                if design.home.show_labels {
                    if let Some(layer) = LayerFrame::clipped(buffer, rect, label, placement) {
                        frame.pieces.push((layer, 1.));
                    }
                }
                continue;
            }
            if let Some(layer) = LayerFrame::clipped(buffer, rect, viewport, placement) {
                if let Some(value) = dot {
                    marked.push((frame.pieces.len(), app_icon_rect(local), value));
                }
                frame.pieces.push((layer, 1.0));
            }
        }
        let first_card = frame.pieces.len();
        if self.manual_widgets() {
            self.append_board(&mut frame, layout, fonts, theme);
        } else {
            self.append_widgets(&mut frame, layout, fonts, theme);
        }
        if android {
            self.append_search(&mut frame, fonts, theme, w, h);
        }
        let add_dots = |mut frame: OverlayFrame| {
            for (index, rect, scale) in marked {
                self.notice_dots
                    .append(&mut frame.pieces, index, rect, scale, theme);
            }
            frame
        };
        if !tablet_mode() || (progress == 0. && visibility == 1.) {
            return add_dots(frame);
        }
        let sheet = launcher_card(w, h);
        let fade = crate::motion::smooth_opacity(progress);
        for (index, (layer, opacity)) in frame.pieces.iter_mut().enumerate() {
            *opacity *= visibility;
            if progress == 0. || self.reduce_motion {
                *opacity *= 1. - fade;
                continue;
            }
            let size = layer.size.unwrap_or_else(|| {
                debug_assert_eq!(index, 0);
                (layout.area.w.ceil() as i32, layout.area.h.ceil() as i32).into()
            });
            let (cx, cy) = (
                layer.loc.x as f32 + size.w as f32 / 2.,
                layer.loc.y as f32 + size.h as f32 / 2.,
            );
            let (depth, shrink) = if android {
                // Search leads the bottom row. Cards recede slightly while
                // shortcuts tuck in around their own centers.
                let (x, y, shrink) = if index == 0 {
                    (cx, cy, 0.)
                } else if index < first_card {
                    (cx, cy, 0.24)
                } else {
                    (cx, cy, 0.06)
                };
                let depth = drawer_depth(progress, sheet, x, y);
                *opacity *= 1. - depth;
                (depth, shrink)
            } else {
                *opacity *= 1. - fade;
                (progress, 0.)
            };
            if depth == 0. {
                continue;
            }
            let scale = 1. - (0.04 + shrink) * depth;
            let scaled = Size::from((
                (size.w as f32 * scale).round().max(1.) as i32,
                (size.h as f32 * scale).round().max(1.) as i32,
            ));
            layer.loc.x +=
                f64::from((w / 2. - cx) * 0.04 * depth + (size.w - scaled.w) as f32 / 2.);
            layer.loc.y +=
                f64::from(((h / 2. - cy) * 0.04 - 24.) * depth + (size.h - scaled.h) as f32 / 2.);
            layer.size = Some(scaled);
        }
        add_dots(frame)
    }
}
