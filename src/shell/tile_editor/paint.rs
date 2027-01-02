use super::{layout::*, *};

fn spec(a: QuickAction) -> (&'static str, &'static str) {
    let (glyph, name, _) = quick_settings::tiles().find(|t| t.2 == a).unwrap();
    (glyph, name)
}

fn cached(
    texture: &mut Texture,
    key: u64,
    r: RectF,
    paint: impl FnOnce(&mut Surface),
) -> MemoryRenderBuffer {
    if texture.as_ref().is_none_or(|(k, _)| *k != key) {
        let mut s = Surface::new(r.w as u32, r.h as u32);
        paint(&mut s);
        *texture = Some((key, s.to_memory_buffer()));
    }
    texture.as_ref().unwrap().1.clone()
}

impl Shell {
    pub(in crate::shell) fn append_tile_editor(
        &mut self,
        frame: &mut OverlayFrame,
        fonts: &mut Fonts,
        t: &Theme,
        w: f32,
        h: f32,
    ) {
        let Some(e) = self.tile_editor.as_mut() else {
            return;
        };
        let panel = quick_settings_rect(w, h);
        if e.panel != panel || Some(e.pencil) != edit_tiles_button(panel, shade_split(w)) {
            self.tile_editor = None;
            return;
        }
        let p = e.progress.value().clamp(0., 1.);
        if p == 1. {
            // Only the scrim remains behind a fully opaque edit surface.
            frame.pieces.truncate(1);
        }
        let clip = e.clip();
        let mut add = |buffer, r: RectF, opacity: f32| {
            frame.pieces.push((
                LayerFrame {
                    rounded: Some(clip),
                    buffer,
                    source: None,
                    loc: (f64::from(r.x), f64::from(r.y)).into(),
                    size: Some((r.w as i32, r.h as i32).into()),
                },
                opacity * crate::motion::smooth_opacity(p / 0.55),
            ));
        };
        let toolbar = RectF {
            y: panel.bottom() - FOOTER,
            h: FOOTER,
            ..panel
        };
        let pixel = RectF {
            w: 1.,
            h: 1.,
            ..panel
        };
        let header = RectF { h: 96., ..panel };
        let fill = cached(&mut e.background, t.cache_key(), pixel, |s| {
            s.clear(t.surface_container_low)
        });
        add(fill, panel, 1.);
        add(e.chrome(fonts, t, header, false), header, 1.);
        add(e.chrome(fonts, t, toolbar, true), toolbar, 1.);
        if !e.grid.hidden.is_empty() {
            let r = RectF {
                y: toolbar.y - 138.,
                h: 40.,
                ..panel
            };
            let heading = cached(&mut e.heading, t.cache_key(), r, |s| {
                fonts.draw_text_role(
                    s,
                    32.,
                    4.,
                    material::title(),
                    ui("Add tiles", "Добавить плитки"),
                    t.primary,
                );
            });
            // Wait for the bottom row to free the caption's baseline.
            let clearance = e
                .tiles
                .iter()
                .map(|&a| quick_action_index(a))
                .chain(std::iter::once(STYLE))
                .map(|i| {
                    let rect = e.poses[i].rect(e.grid.slots[i]);
                    (r.y + 6. - rect.bottom()) / 10.
                })
                .fold(1., f32::min);
            add(heading, r, clearance.max(0.));
        }
        for pose in &e.poses {
            if let Some((buffer, r)) = &pose.outgoing {
                add(
                    buffer.clone(),
                    *r,
                    1. - crate::motion::smooth_opacity(pose.fade.value() / 0.48),
                );
            }
        }
        let held = e.touch.as_ref().and_then(|press| match press.hit {
            Hit::Tile(a) => Some(a),
            _ => None,
        });
        // Paint the lifted tile last, independent of the draft's order.
        for a in QuickAction::ANDROID
            .into_iter()
            .map(Some)
            .filter(|&a| a != held)
            .chain(std::iter::once(None))
            .chain(held.map(Some))
        {
            let i = a.map_or(STYLE, quick_action_index);
            let slot = e.grid.slots[i];
            let dest = e.poses[i].rect(slot);
            let small = a.is_none_or(|a| e.compact.contains(&a) || !e.tiles.contains(&a));
            let hidden = a.is_some_and(|a| !e.tiles.contains(&a));
            let active = a.is_some() && e.selected == a;
            let hover = a.is_some_and(|a| e.hover == Hit::Tile(a) || e.hover == Hit::Remove(a));
            let raised = a.is_some() && held == a && e.touch.as_ref().is_some_and(|t| t.dragging);
            let removable = a.is_some() && e.tiles.len() > 1 && !raised;
            let grip = active && !hidden && !raised && a.is_some_and(QuickAction::supports_compact);
            let resizing = grip
                && a.is_some_and(|a| {
                    e.hover == Hit::Handle(a)
                        || e.touch.as_ref().is_some_and(|t| t.hit == Hit::Handle(a))
                });
            let key = KeyHash::new()
                .u64(t.cache_key())
                .f32(slot.w)
                .f32(slot.h)
                .bool(active)
                .bool(hidden)
                .bool(hover)
                .bool(small)
                .bool(raised)
                .bool(removable)
                .bool(resizing)
                .finish();
            let buffer = cached(&mut e.poses[i].texture, key, slot, |s| {
                let (glyph, name) = a.map_or(("palette", ui("Style", "Стиль")), spec);
                let (bg, fg) = if raised {
                    (t.primary, t.on_primary)
                } else if active {
                    (t.primary_container, t.on_primary_container)
                } else if a.is_none() {
                    (t.tertiary_container, t.on_tertiary_container)
                } else {
                    (t.surface_container_highest, t.on_surface)
                };
                let bg = if hover { Theme::mix(bg, fg, 0.08) } else { bg };
                let r = RectF {
                    x: 0.,
                    y: 0.,
                    ..slot
                };
                let (cx, cy) = center(r);
                let size = (r.h - 10.).min(118.);
                if disc(r, small) {
                    let side = (r.h - 32.).min(r.w - 8.).clamp(30., 102.);
                    let top = if r.h < 68. { (r.h - side) * 0.5 } else { 4. };
                    let radius = if active { side * 0.31 } else { side / 2. };
                    s.fill_round_rect(cx - side / 2., top, side, side, radius, bg);
                    fonts.draw_icon_centered(
                        s,
                        cx,
                        top + side / 2.,
                        glyph,
                        (side * 0.43).clamp(22., 34.),
                        fg,
                    );
                    if active {
                        s.stroke_round_rect(
                            cx - side / 2. - 2.,
                            top - 2.,
                            side + 4.,
                            side + 4.,
                            radius + 2.,
                            2.5,
                            t.primary,
                        );
                    }
                    if r.h >= 68. {
                        let (label, text) = shade_controls::tool_label(fonts, a, name, r.w - 6.);
                        fonts.draw_text_centered(
                            s,
                            (cx, top + side + 15.),
                            label,
                            &text,
                            t.on_surface,
                        );
                    }
                } else {
                    let radius = if active {
                        (size * 0.3).min(32.)
                    } else {
                        size / 2.
                    };
                    s.fill_round_rect(4., cy - size / 2., r.w - 8., size, radius, bg);
                    if active {
                        s.stroke_round_rect(
                            2.,
                            cy - size / 2. - 2.,
                            r.w - 4.,
                            size + 4.,
                            radius + 2.,
                            2.5,
                            t.primary,
                        );
                    }
                    let style = if r.w < 260. {
                        TextStyle::title_medium()
                    } else {
                        material::title()
                    };
                    let x = if r.w < 260. { 32. } else { 46. };
                    fonts.draw_icon_centered(s, x, cy, glyph, 30., fg);
                    let title = fit_text(fonts, style, name, r.w - x - 60.);
                    fonts.draw_text_role(
                        s,
                        x + 28.,
                        cy - style.line_height / 2.,
                        style,
                        &title,
                        fg,
                    );
                }
                if let Some((x, y)) = handle(r, small).filter(|_| grip) {
                    let w = if resizing { 7. } else { 4. };
                    let h = if small { 24. } else { 34. };
                    s.fill_round_rect(x - w * 0.5, y - h * 0.5, w, h, w * 0.5, t.primary);
                }
                if hidden || removable || a.is_none() {
                    let (x, y) = badge(r, small);
                    let (icon, bg, fg) = if hidden {
                        ("add", t.primary, t.on_primary)
                    } else if a.is_none() {
                        ("lock", t.surface_container_highest, t.on_surface_variant)
                    } else {
                        ("remove", t.on_surface, t.surface)
                    };
                    s.circle(x, y, 18., t.surface_container_low);
                    s.circle(x, y, 14., bg);
                    fonts.draw_icon_centered(
                        s,
                        x,
                        y,
                        icon,
                        if a.is_none() { 16. } else { 20. },
                        fg,
                    );
                }
            });
            add(
                buffer,
                dest,
                crate::motion::smooth_opacity((e.poses[i].fade.value() - 0.68) / 0.32),
            );
        }
    }
}

impl Editor {
    fn chrome(
        &mut self,
        fonts: &mut Fonts,
        t: &Theme,
        area: RectF,
        footer: bool,
    ) -> MemoryRenderBuffer {
        let panel = RectF {
            x: 0.,
            y: 0.,
            ..area
        };
        let selected = self.selected.filter(|a| self.tiles.contains(a));
        let index = selected.and_then(|a| self.tiles.iter().position(|&b| b == a));
        let pressed = self.touch.as_ref().map(|t| t.hit);
        let layer = if footer {
            &mut self.toolbar
        } else {
            &mut self.header
        };
        let mut key = KeyHash::new().u64(t.cache_key());
        if footer {
            key = key
                .u32(index.unwrap_or(8) as u32)
                .u32(self.tiles.len() as u32)
                .u32(selected.map_or(8, quick_action_index) as u32)
                .bool(selected.is_some_and(|a| self.compact.contains(&a)));
        }
        let mut buttons = vec![];
        if !footer {
            buttons.push((Hit::Cancel, "close", "", true));
            buttons.push((Hit::Done, "check", ui("Done", "Готово"), true));
        } else if let (Some(a), Some(i)) = (selected, index) {
            if a.supports_compact() {
                let (icon, label) = if self.compact.contains(&a) {
                    ("width_wide", ui("Expand", "Расширить"))
                } else {
                    ("width_normal", ui("Shrink", "Сжать"))
                };
                buttons.push((Hit::Resize(a), icon, label, true));
            }
            buttons.push((Hit::Move(-1), "arrow_back", "", i != 0));
            buttons.push((Hit::Move(1), "arrow_forward", "", i + 1 < self.tiles.len()));
        }
        for &(hit, _, _, _) in &buttons {
            key = key.bool(pressed == Some(hit)).bool(self.hover == hit);
        }
        cached(layer, key.finish(), area, |s| {
            if !footer {
                let style = TextStyle::headline_small();
                let title = fit_text(
                    fonts,
                    style,
                    ui("Edit tiles", "Изменить плитки"),
                    panel.w - 260.,
                );
                fonts.draw_text_role(
                    s,
                    90.,
                    48. - style.line_height / 2.,
                    style,
                    &title,
                    t.on_surface,
                );
            } else if let (Some(a), Some(i)) = (selected, index) {
                let name = fit_text(fonts, material::title(), spec(a).1, panel.w - 380.);
                fonts.draw_text_role(s, 32., 20., material::title(), &name, t.on_surface);
                let number = format!("{} {} {}", i + 1, ui("of", "из"), self.tiles.len());
                fonts.draw_text_role(s, 32., 49., material::body(), &number, t.on_surface_variant);
            } else {
                let hint = ui(
                    "Drag to reorder or tap a tile to edit it",
                    "Перетащите плитку или нажмите, чтобы настроить",
                );
                let hint = fit_text(fonts, material::body(), hint, panel.w - 72.);
                fonts.draw_text_centered(
                    s,
                    center(panel),
                    material::body(),
                    &hint,
                    t.on_surface_variant,
                );
            }
            for (hit, icon, label, enabled) in buttons {
                let r = button(panel, hit);
                let (bg, fg) = match hit {
                    Hit::Done => (t.primary, t.on_primary),
                    Hit::Resize(_) => (t.secondary_container, t.on_secondary_container),
                    _ => (t.surface_container_highest, t.on_surface),
                };
                let (bg, fg) = if !enabled {
                    (t.surface_container, Theme::with_alpha(fg, 0.38))
                } else if pressed == Some(hit) {
                    (Theme::mix(bg, fg, 0.16), fg)
                } else if self.hover == hit {
                    (Theme::mix(bg, fg, 0.08), fg)
                } else {
                    (bg, fg)
                };
                s.fill_round_rect(r.x, r.y, r.w, r.h, 28., bg);
                let (x, y) = center(r);
                fonts.draw_icon_centered(
                    s,
                    if label.is_empty() { x } else { r.x + 29. },
                    y,
                    icon,
                    24.,
                    fg,
                );
                if !label.is_empty() {
                    let label = fit_text(fonts, TextStyle::title_medium(), label, r.w - 58.);
                    fonts.draw_text_centered(
                        s,
                        (x + 15., y),
                        TextStyle::title_medium(),
                        &label,
                        fg,
                    );
                }
            }
        })
    }
}
