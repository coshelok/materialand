//! The title changes frequently. Resizing the body only changes the side strips.
use super::{decoration_frame::Frame, *};

type Controls = [(bool, bool); 3];

fn keys(
    layout: &DecorLayout,
    theme: &Theme,
    params: DecorParams<'_>,
    controls: Controls,
) -> (u64, u64, u64) {
    // All coordinates used by the painter are local. Dragging a window must
    // move the existing buffers without allocating or uploading pixels.
    let shared = KeyHash::new()
        .u64(theme.cache_key())
        .f32(layout.frame.w)
        .bool(params.maximized || params.split);
    let shadow = shared.f32(layout.frame.h).finish();
    // With a very short client the bottom corners can reach the titlebar.
    let base = shared
        .f32(layout.content.h.min(layout.titlebar.h))
        .bool(params.focused);
    let mut title = base
        .bool(params.maximized)
        .u64(params.meta.title.len() as u64)
        .str(&params.meta.title)
        .str(&params.meta.app_id);
    for (hovered, pressed) in controls {
        title = title.bool(hovered).bool(pressed);
    }
    (title.finish(), shadow, base.finish())
}

impl Shell {
    pub fn render_decoration(
        &mut self,
        theme: &Theme,
        fonts: &mut Fonts,
        window: &Window,
        window_geom: Rectangle<i32, Logical>,
        params: DecorParams,
    ) -> Vec<(MemoryRenderBuffer, Point<f64, Logical>)> {
        let layout = decor_layout(window_geom);
        let Some(frame) = Frame::new(&layout, params.maximized || params.split) else {
            return Vec::new();
        };
        let controls = [
            DecorButton::Minimize,
            DecorButton::Maximize,
            DecorButton::Close,
        ]
        .map(|button| self.decoration_controls.visual(window, button));
        let (title_key, shadow_key, base_key) = keys(&layout, theme, params, controls);
        let epoch = self.frame_epoch;
        if self
            .decor_cache
            .get(window)
            .is_none_or(|entry| entry.title_key != title_key)
        {
            let previous = self.decor_cache.remove(window);
            let mut shadows = None;
            let mut backdrop = None;
            if let Some(old) = previous {
                if old.base_key == base_key {
                    backdrop = Some(old.backdrop);
                }
                if old.shadow_key == shadow_key {
                    shadows = Some(old.edges);
                }
            }
            // Keep the clean, untitled strip so a changing terminal title or
            // control hover only costs a small copy plus glyphs, never a blur.
            let backdrop = backdrop.unwrap_or_else(|| frame.titlebar(theme, params.focused));
            let title = self
                .paint_titlebar(theme, fonts, &layout, &backdrop, params, controls)
                .to_memory_buffer();
            self.decor_cache.insert(
                window.clone(),
                DecorEntry {
                    title_key,
                    title,
                    shadow_key,
                    base_key,
                    backdrop,
                    edges: shadows.unwrap_or_else(|| frame.shadows(theme)),
                    epoch,
                },
            );
        }
        let entry = self.decor_cache.get_mut(window).expect("decoration cached");
        if entry.shadow_key != shadow_key {
            entry.edges = frame.shadows(theme);
            entry.shadow_key = shadow_key;
        }
        entry.epoch = epoch;
        let origin = Point::from((f64::from(layout.frame.x), f64::from(layout.frame.y)));
        let mut pieces = Vec::with_capacity(1 + entry.edges.len());
        pieces.push((entry.title.clone(), origin + frame.header.loc.to_f64()));
        pieces.extend(
            entry
                .edges
                .iter()
                .map(|(buffer, offset)| (buffer.clone(), origin + offset.to_f64())),
        );
        pieces
    }

    pub(super) fn paint_titlebar(
        &self,
        theme: &Theme,
        fonts: &mut Fonts,
        layout: &DecorLayout,
        backdrop: &Surface,
        params: DecorParams,
        controls: Controls,
    ) -> Surface {
        let design = config::design();
        let style = &design.window;
        let mut surface = backdrop.duplicate();
        let padding = (surface.width() as f32 - layout.frame.w) / 2.;
        let mid_y = padding + layout.titlebar.h / 2.;
        let radius = style.control_radius.min(layout.hit_radius);
        let mut available = layout.frame.w;
        let maximize = if params.maximized {
            "filter_none"
        } else {
            "crop_square"
        };
        for ((center, glyph, size), (hovered, pressed)) in [
            (layout.minimize, "remove", style.control_icon),
            (layout.maximize, maximize, style.maximize_icon),
            (Some(layout.close), "close", style.control_icon),
        ]
        .into_iter()
        .zip(controls)
        {
            let Some((x, _)) = center else { continue };
            let x = x - layout.frame.x;
            available = available.min(x - layout.hit_radius - 8.);
            let cx = padding + x;
            let (fill, tint) = if glyph == "close" && (hovered || pressed) {
                (theme.error_container, theme.on_error_container)
            } else {
                (theme.surface_container_highest, theme.on_surface_variant)
            };
            surface.circle(cx, mid_y, radius, fill);
            fonts.draw_icon_centered(&mut surface, cx, mid_y, glyph, size.min(radius * 1.5), tint);
            state_layer_overlay(&mut surface, theme, cx, mid_y, radius, hovered, pressed);
        }
        let on = if params.focused {
            theme.on_surface
        } else {
            Theme::with_alpha(theme.on_surface, style.inactive_title_alpha)
        };
        let icon_size = style.app_icon_size.min(layout.titlebar.h);
        if style.app_icon_x + icon_size / 2. <= available {
            let icon = self.window_icon(params.meta);
            let cx = padding + style.app_icon_x;
            if !icon.paint(&mut surface, (cx, mid_y), icon_size) {
                fonts.draw_icon_centered(
                    &mut surface,
                    cx,
                    mid_y,
                    config::icon_for_key(icon.key),
                    icon_size,
                    on,
                );
            }
        }
        let title_style = if params.focused {
            TextStyle::focused_title()
        } else {
            TextStyle::title_small()
        };
        let right = available.min(layout.frame.w - style.title_right_padding);
        let title = fit_text(
            fonts,
            title_style,
            &params.meta.title,
            right - style.title_x,
        );
        fonts.draw_text_role(
            &mut surface,
            padding + style.title_x,
            mid_y - title_style.line_height / 2.,
            title_style,
            &title,
            on,
        );
        surface
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn narrow_titles_never_overpaint_the_close_control() {
        let spec = ThemeSpec::default();
        let shell = Shell::new(vec![], spec);
        let mut fonts = Fonts::load().unwrap();
        let layout = decor_layout(Rectangle::new((0, 44).into(), (96, 160).into()));
        let frame = Frame::new(&layout, false).unwrap();
        for theme in [spec.light(), spec.dark()] {
            let base = frame.titlebar(&theme, true);
            let mut paint = |title: &str| {
                let meta = WindowMeta {
                    title: title.into(),
                    app_id: "editor".into(),
                };
                shell.paint_titlebar(
                    &theme,
                    &mut fonts,
                    &layout,
                    &base,
                    DecorParams {
                        meta: &meta,
                        focused: true,
                        maximized: false,
                        split: false,
                    },
                    [(false, false), (false, false), (true, false)],
                )
            };
            let empty = paint("");
            let long = paint(&"очень длинный заголовок ".repeat(512));
            assert_eq!(empty.pixmap.data(), long.pixmap.data());
            let x = (frame.padding + layout.close.0 - layout.frame.x + 9.) as u32;
            let y = (frame.padding + layout.close.1 - layout.frame.y) as u32;
            assert_ne!(base.pixmap.pixel(x, y), long.pixmap.pixel(x, y));
        }
    }
    #[test]
    fn move_reuses_all_strips_and_title_changes_leave_the_shadows_alone() {
        let theme = ThemeSpec::default().light();
        let mut meta = WindowMeta {
            title: "Terminal".into(),
            app_id: "terminal".into(),
        };
        let signature = |origin: (i32, i32), size: (i32, i32), meta: &WindowMeta, hover: bool| {
            let layout = decor_layout(Rectangle::new(origin.into(), size.into()));
            keys(
                &layout,
                &theme,
                DecorParams {
                    meta,
                    focused: true,
                    maximized: false,
                    split: false,
                },
                [(false, false), (false, false), (hover, false)],
            )
        };
        let size = (1200, 800);
        let first = signature((1, 44), size, &meta, false);
        assert_eq!(first, signature((112, 95), size, &meta, false));
        let resize = signature((1, 44), (1200, 620), &meta, false);
        assert_eq!(resize.0, first.0);
        assert_ne!(resize.1, first.1);
        let hover = signature((1, 44), size, &meta, true);
        assert_eq!(hover.1, first.1);
        assert_ne!(hover.0, first.0);
        assert_eq!(hover.2, first.2);
        meta.title = "Downloading 32%".into();
        let update = signature((1, 44), size, &meta, false);
        assert_eq!(update.1, first.1);
        assert_ne!(update.0, first.0);
        assert_eq!(update.2, first.2);
    }
}
