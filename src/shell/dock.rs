//! Cached dock artwork. The compositor transforms each tile from its natural
//! size, independently of the shelf, running indicators and state layers.
use super::*;

const CACHE_LIMIT: usize = 80;
const ART_PAD: f32 = 8.;

fn put(
    frame: &mut OverlayFrame,
    buffer: MemoryRenderBuffer,
    source: RectF,
    target: RectF,
    alpha: f32,
) {
    if alpha <= 0.001 || target.w < 0.5 || target.h < 0.5 {
        return;
    }
    frame.pieces.push((
        LayerFrame {
            rounded: None,
            buffer,
            source: Some(source),
            loc: (f64::from(target.x), f64::from(target.y)).into(),
            size: Some((target.w.round() as i32, target.h.round() as i32).into()),
        },
        alpha,
    ));
}

fn local(width: f32, height: f32) -> RectF {
    RectF {
        x: 0.,
        y: 0.,
        w: width,
        h: height,
    }
}

fn centered(cx: f32, cy: f32, diameter: f32) -> RectF {
    RectF {
        x: cx - diameter / 2.,
        y: cy - diameter / 2.,
        w: diameter,
        h: diameter,
    }
}

impl Shell {
    fn dock_texture(
        &mut self,
        key: u64,
        paint: impl FnOnce(&Self) -> Surface,
    ) -> MemoryRenderBuffer {
        if let Some(piece) = self.dock_cache.iter().find(|p| p.key == key) {
            return piece.buffer.clone();
        }
        let surface = paint(self);
        let buffer = surface.to_memory_buffer();
        self.dock_cache.insert(
            0,
            Piece {
                key,
                surface,
                buffer: buffer.clone(),
            },
        );
        self.dock_cache.truncate(CACHE_LIMIT);
        buffer
    }

    fn dock_background(&mut self, frame: &mut OverlayFrame, t: &Theme, rect: RectF, opacity: f32) {
        if opacity <= 0.001 {
            return;
        }
        // Keep both semicircles and their shadows at 1:1. Only the straight
        // eight-pixel middle strip changes width as the collection reflows.
        let pad = floating_dock_padding();
        let cap = (rect.h / 2.).ceil();
        let mid = 8.;
        let key = KeyHash::new().u64(t.cache_key()).u32(0).finish();
        let texture = self.dock_texture(key, |_| {
            floating_dock::surface(t, 2. * cap + mid, rect.h, 1.)
        });
        let height = rect.h.ceil() + pad * 2.;
        let edge = pad + cap;
        let width = rect.w.round() + 2. * pad;
        let x = (rect.x - pad).round();
        let y = (rect.y - pad).round();
        if width <= 2. * edge || smart_dock() {
            put(
                frame,
                texture,
                local(2. * edge + mid, height),
                RectF {
                    x,
                    y,
                    w: width,
                    h: height,
                },
                opacity,
            );
            return;
        }
        for (src, dst, from, to) in [
            (0., 0., edge, edge),
            (edge, edge, mid, width - 2. * edge),
            (edge + mid, width - edge, edge, edge),
        ] {
            put(
                frame,
                texture.clone(),
                RectF {
                    x: src,
                    ..local(from, height)
                },
                RectF {
                    x: x + dst,
                    y,
                    w: to,
                    h: height,
                },
                opacity,
            );
        }
    }

    fn dock_art(&self, theme: &Theme, fonts: &mut Fonts, item: &DockItem, active: bool) -> Surface {
        let design = config::design();
        let side = design.dock.icon_size;
        let extent = side.ceil() as u32 + 2 * ART_PAD as u32;
        let mut s = Surface::new(extent, extent);
        let c = extent as f32 * 0.5;
        let r = side * 0.5;
        if android_mode() {
            s.shadow_round_rect(
                c - r,
                c - r + 2.,
                side,
                side,
                r,
                5.,
                Theme::with_alpha(theme.shadow, 0.25),
            );
            match item {
                DockItem::Launcher => {
                    s.circle(c, c, r, theme.primary_container);
                    for i in -1..=1 {
                        for j in -1..=1 {
                            s.circle(
                                c + i as f32 * r * 0.36,
                                c + j as f32 * r * 0.36,
                                r * 0.095,
                                theme.on_primary_container,
                            );
                        }
                    }
                }
                DockItem::Launch(app) => {
                    self.draw_adaptive(&mut s, fonts, theme, &app.icon, (c, c), side, true)
                }
                DockItem::Focus { key, .. } => {
                    self.draw_adaptive(&mut s, fonts, theme, key, (c, c), side, true)
                }
            }
            return s;
        }

        if tablet_mode() {
            s.circle(c, c, r, theme.surface_container_high);
        }
        if matches!(item, DockItem::Launcher) {
            s.circle(c, c, r, theme.primary_container);
            fonts.draw_icon_centered(
                &mut s,
                c,
                c,
                "apps",
                design.dock.glyph_size,
                theme.on_primary_container,
            );
            return s;
        }
        let k = match item {
            DockItem::Launch(app) => &app.icon,
            DockItem::Focus { key, .. } => key,
            DockItem::Launcher => unreachable!(),
        };
        let (fill, on) = app_colors(theme, k);
        if self.app_icons.get(k).is_none() {
            s.circle(c, c, r, fill);
        }
        if active {
            s.fill_round_rect(
                c - r,
                c - r,
                side,
                side,
                if tablet_mode() { r } else { design.shape.large },
                theme.primary_container,
            );
        }
        let artwork = side * if tablet_mode() { 0.82 } else { 1. };
        if !self.app_icon(k).paint(&mut s, (c, c), artwork) {
            fonts.draw_icon_centered(
                &mut s,
                c,
                c,
                config::icon_for_key(k),
                design.dock.glyph_size,
                if active {
                    theme.on_primary_container
                } else {
                    on
                },
            );
        }
        s
    }

    pub fn render_dock(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        win_w: f32,
        win_h: f32,
        items: &[DockItem],
        focused: Option<&Window>,
    ) -> OverlayFrame {
        let design = config::design();
        let d = &design.dock;
        let rect = self.dock_rect(win_w, win_h, items.len());
        let background = if tablet_home_shelf(win_w, win_h) {
            self.taskbar_surface.value().clamp(0., 1.)
        } else {
            1.
        };
        let mut frame = OverlayFrame {
            pieces: Vec::with_capacity(4 + items.len() * 2),
        };
        self.dock_background(&mut frame, theme, rect, background);
        let extent = d.icon_size.ceil() + 2. * ART_PAD;
        let theme_key = theme.cache_key();
        for (i, item) in items.iter().enumerate() {
            let at = self.dock_item_rect(win_w, win_h, items.len(), i);
            if at.w < 0.5 {
                continue;
            }
            let (cx, cy) = (at.x + at.w / 2., at.y + at.h / 2.);
            let (icon, running, active) = match item {
                DockItem::Launcher => ("", false, false),
                DockItem::Launch(app) => (app.icon.as_str(), false, false),
                DockItem::Focus { window, key, .. } => {
                    (key.as_str(), true, focused == Some(window))
                }
            };
            let mut key = KeyHash::new()
                .u64(theme_key)
                .u32(1)
                .bool(matches!(item, DockItem::Launcher))
                .str(icon)
                .bool(active && !android_mode());
            match config::icon_for_key(icon) {
                "schedule" => key = key.str(&self.clock),
                "calendar_month" => key = key.u32(self.calendar.now.day),
                _ => {}
            }
            let art = self.dock_texture(key.finish(), |shell| {
                shell.dock_art(theme, fonts, item, active)
            });
            let press = PressKey::Dock(i);
            let diameter = at.w / d.icon_size * extent * self.press_scale(press);
            let index = frame.pieces.len();
            put(
                &mut frame,
                art,
                local(extent, extent),
                centered(cx, cy, diameter),
                1.,
            );
            if frame.pieces.len() > index {
                if let Some(value) = item
                    .application()
                    .and_then(|app| self.notice_dots.scale(app))
                {
                    let icon = centered(extent / 2., extent / 2., d.icon_size);
                    self.notice_dots
                        .append(&mut frame.pieces, index, icon, value, theme);
                }
            }
            if running {
                let w = if active {
                    d.indicator_active_width
                } else {
                    d.indicator_width
                };
                let h = d.indicator_height;
                let key = KeyHash::new().u64(theme_key).u32(2).bool(active).finish();
                let dot = self.dock_texture(key, |_| {
                    let mut s = Surface::new(w.ceil().max(1.) as u32, h.ceil().max(1.) as u32);
                    let color = if tablet_mode() {
                        theme.primary
                    } else {
                        theme.on_primary_fixed_variant
                    };
                    s.fill_round_rect(0., 0., w, h, d.indicator_radius, color);
                    s
                });
                put(
                    &mut frame,
                    dot,
                    local(w.ceil(), h.ceil()),
                    RectF {
                        x: cx - w / 2.,
                        y: rect.bottom() - d.indicator_bottom,
                        w,
                        h,
                    },
                    (at.w / w.max(1.)).min(1.),
                );
            }
            let feedback = at.w + 2. * d.feedback_padding;
            let layer = if self.press_dock == Some(i) {
                design.state.pressed
            } else if self.hover_dock == Some(i) {
                design.state.hover
            } else {
                0.
            };
            let ripple = self.ripple_draw(press);
            if layer > 0. || ripple.is_some() {
                let key = KeyHash::new().u64(theme_key).u32(3).finish();
                let size = (d.icon_size + 2. * d.feedback_padding).ceil().max(1.);
                let circle = self.dock_texture(key, |_| {
                    let mut s = Surface::new(size as u32, size as u32);
                    s.circle(
                        size / 2.,
                        size / 2.,
                        size / 2.,
                        floating_dock::foreground(theme),
                    );
                    s
                });
                put(
                    &mut frame,
                    circle.clone(),
                    local(size, size),
                    centered(cx, cy, feedback),
                    layer,
                );
                if let Some((_, _, r, alpha)) = ripple {
                    // The ripple is centered in the moving slot.
                    put(
                        &mut frame,
                        circle,
                        local(size, size),
                        centered(cx, cy, feedback.min(r * 2.)),
                        alpha,
                    );
                }
            }
        }
        frame
    }
}
