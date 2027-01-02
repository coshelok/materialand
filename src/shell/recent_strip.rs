//! Android Recents uses two small, independently cached controls. Its live
//! thumbnail never passes through a software surface the size of the client.
use super::*;
use crate::desktop::{
    overview::{Carousel, OverviewAction},
    split::Side,
};

#[derive(Clone, Copy, Default)]
pub(crate) struct TaskBadge {
    pub focused: bool,
    pub pressed: bool,
    pub minimized: bool,
}

pub(crate) struct RecentInfo<'a> {
    pub app: Option<&'a WindowMeta>,
    pub pressed: Option<OverviewAction>,
    pub index: usize,
    pub count: usize,
    pub split: Option<Side>,
    pub notice: Option<&'a str>,
}

impl Shell {
    /// Only the small options button is rasterized. It moves with the
    /// visible client contour throughout a pan, dismissal or reversal.
    pub(crate) fn task_badge(
        &mut self,
        t: &Theme,
        fonts: &mut Fonts,
        window: &Window,
        meta: &WindowMeta,
        rect: RectF,
        state: TaskBadge,
    ) -> LayerFrame {
        let icon = self.window_icon(meta).key;
        let key = KeyHash::new()
            .u64(t.cache_key())
            .str("recent task")
            .str(icon)
            .str(&meta.title)
            .f32(rect.h)
            .bool(state.focused)
            .bool(state.pressed)
            .bool(state.minimized)
            .finish();
        let cached = self
            .overview_cards
            .get(window)
            .and_then(|pieces| pieces.iter().find(|p| p.key == key));
        let buffer = if let Some(piece) = cached {
            piece.buffer.clone()
        } else {
            let s = self.paint_task_badge(t, fonts, meta, rect, state);
            let buffer = s.to_memory_buffer();
            let cache = self.overview_cards.entry(window.clone()).or_default();
            cache.push(Piece {
                key,
                surface: s,
                buffer: buffer.clone(),
            });
            if cache.len() > 3 {
                cache.remove(0);
            }
            buffer
        };
        LayerFrame {
            buffer,
            source: None,
            rounded: None,
            loc: (f64::from(rect.x), f64::from(rect.y)).into(),
            size: None,
        }
    }

    pub(super) fn paint_task_badge(
        &self,
        t: &Theme,
        fonts: &mut Fonts,
        meta: &WindowMeta,
        rect: RectF,
        state: TaskBadge,
    ) -> Surface {
        let TaskBadge {
            focused,
            pressed,
            minimized,
        } = state;
        let icon = self.window_icon(meta).key;
        let mut s = Surface::new(rect.w as u32, rect.h as u32);
        let (bg, fg) = if pressed {
            (t.primary, t.on_primary)
        } else if focused {
            (t.primary_container, t.on_primary_container)
        } else {
            (t.surface_container_highest, t.on_surface)
        };
        let cy = rect.h / 2.;
        let radius = if pressed { 16. } else { cy };
        s.fill_round_rect(0., 0., rect.w, rect.h, radius, bg);
        s.stroke_round_rect(
            0.75,
            0.75,
            rect.w - 1.5,
            rect.h - 1.5,
            radius - 0.75,
            1.5,
            Theme::with_alpha(fg, 0.16),
        );
        self.adaptive_icon(&mut s, fonts, t, icon, (cy, cy), rect.h - 10.);
        if rect.w >= 150. {
            let style = TextStyle::title_medium();
            let title = if meta.title.trim().is_empty() {
                &meta.app_id
            } else {
                &meta.title
            };
            let extra = if minimized {
                fonts.draw_icon_centered(&mut s, rect.w - 50., cy, "minimize", 18., fg);
                18.
            } else {
                0.
            };
            let title = fit_text(fonts, style, title, rect.w - rect.h - 50. - extra);
            fonts.draw_text_role(
                &mut s,
                rect.h + 4.,
                cy - style.line_height / 2.,
                style,
                &title,
                fg,
            );
        }
        fonts.draw_icon_centered(&mut s, rect.w - cy * 0.92, cy, "expand_more", 23., fg);
        s
    }

    pub(crate) fn recent_background(
        &mut self,
        t: &Theme,
        target: RectF,
        radius: f32,
        focus: bool,
    ) -> LayerFrame {
        let key = KeyHash::new().u64(t.cache_key()).bool(focus).finish();
        if !self.recent_backdrop.select(key) {
            let mut s = Surface::new(1, 1);
            s.clear(if focus {
                t.primary
            } else {
                t.surface_container_low
            });
            let buffer = s.to_memory_buffer();
            self.recent_backdrop.store(CachedLayer {
                key,
                surface: s,
                buffer,
            });
        }
        LayerFrame {
            buffer: self.recent_backdrop.as_ref().unwrap().buffer.clone(),
            loc: (f64::from(target.x), f64::from(target.y)).into(),
            size: Some(
                (
                    target.w.round().max(1.) as i32,
                    target.h.round().max(1.) as i32,
                )
                    .into(),
            ),
            source: None,
            rounded: Some(RoundedClip {
                rect: target,
                radius,
            }),
        }
    }

    pub(crate) fn recent_controls(
        &mut self,
        t: &Theme,
        fonts: &mut Fonts,
        layout: Carousel,
        info: RecentInfo<'_>,
    ) -> OverlayFrame {
        let mut frame = OverlayFrame { pieces: vec![] };
        let identity = if info.count == 0 {
            layout.empty()
        } else {
            layout.identity
        };
        let title = info.app.map_or("", |meta| {
            if meta.title.trim().is_empty() {
                &meta.app_id
            } else {
                &meta.title
            }
        });
        let key = KeyHash::new()
            .u64(t.cache_key())
            .f32(identity.w)
            .f32(identity.h)
            .u32(info.index as u32)
            .u32(info.count as u32)
            .bool(info.split.is_some())
            .bool(info.pressed == Some(OverviewAction::AllApps))
            .bool(info.split == Some(Side::Right))
            .str(title)
            .str(info.notice.unwrap_or(""))
            .str(info.app.map_or("", |m| self.window_icon(m).key))
            .finish();
        let show_header = info.count == 0 || info.split.is_some() || info.notice.is_some();
        if show_header && !self.overview_header.select(key) {
            let mut s = Surface::new(identity.w.ceil() as u32, identity.h.ceil() as u32);
            if info.count == 0 {
                self.empty_recents(
                    &mut s,
                    t,
                    fonts,
                    layout,
                    info.pressed == Some(OverviewAction::AllApps),
                );
            } else {
                self.recent_identity(&mut s, t, fonts, identity, &info, title);
            }
            let buffer = s.to_memory_buffer();
            self.overview_header.store(CachedLayer {
                key,
                surface: s,
                buffer,
            });
        }
        let piece = |layer: &LayerCache, r: RectF| {
            (
                LayerFrame {
                    source: None,
                    rounded: None,
                    buffer: layer.as_ref().unwrap().buffer.clone(),
                    loc: (f64::from(r.x), f64::from(r.y)).into(),
                    size: Some((r.w.round() as i32, r.h.round() as i32).into()),
                },
                1.,
            )
        };
        if show_header {
            frame.pieces.push(piece(&self.overview_header, identity));
        }
        if info.count == 0 {
            return frame;
        }
        let r = layout.actions;
        let key = KeyHash::new()
            .u64(t.cache_key())
            .bool(info.split.is_some())
            .bool(info.index > 0)
            .bool(info.index + 1 < info.count)
            .bool(info.count > 1)
            .u32(info.pressed.map_or(u32::MAX, |a| a as u32))
            .f32(r.w)
            .f32(r.h)
            .finish();
        if !self.recent_actions.select(key) {
            let mut s = Surface::new(r.w.ceil() as u32, r.h.ceil() as u32);
            for (action, button) in layout.buttons(info.split.is_some()) {
                if info.count == 1
                    && matches!(action, OverviewAction::Previous | OverviewAction::Next)
                {
                    continue;
                }
                let b = RectF {
                    x: button.x - r.x,
                    y: button.y - r.y,
                    ..button
                };
                use OverviewAction::*;
                let (glyph, text, enabled) = match action {
                    Previous => ("chevron_left", "", info.index > 0),
                    Next => ("chevron_right", "", info.index + 1 < info.count),
                    Split => ("splitscreen", ui("Split screen", "Разделить"), true),
                    SwapSides => ("swap_horiz", ui("Swap sides", "Поменять"), true),
                    CancelSplit => ("close", ui("Cancel", "Отмена"), true),
                    Close => ("close", ui("Close", "Закрыть"), true),
                    _ => continue,
                };
                let pressed = info.pressed == Some(action) && enabled;
                let (fill, ink) = if pressed {
                    (t.primary, t.on_primary)
                } else if !enabled {
                    (
                        Theme::with_alpha(t.surface_container_high, 0.44),
                        Theme::with_alpha(t.on_surface, 0.46),
                    )
                } else if matches!(action, Split | SwapSides) {
                    (t.primary_container, t.on_primary_container)
                } else {
                    (t.surface_container_high, t.on_surface)
                };
                s.fill_round_rect(
                    b.x,
                    b.y,
                    b.w,
                    b.h,
                    if pressed { 16. } else { b.h / 2. },
                    fill,
                );
                let cy = b.y + b.h / 2.;
                let style = TextStyle::title_medium();
                let width = fonts.text_width_styled(style, text);
                if text.is_empty() || b.w < width + 52. {
                    fonts.draw_icon_centered(
                        &mut s,
                        b.x + b.w / 2.,
                        cy,
                        glyph,
                        26f32.min(b.w * 0.68),
                        ink,
                    );
                } else {
                    let x = b.x + (b.w - width - 32.) / 2.;
                    fonts.draw_icon_centered(&mut s, x + 11., cy, glyph, 22., ink);
                    fonts.draw_text_role(
                        &mut s,
                        x + 32.,
                        cy - style.line_height / 2.,
                        style,
                        text,
                        ink,
                    );
                }
            }
            let buffer = s.to_memory_buffer();
            self.recent_actions.store(CachedLayer {
                key,
                surface: s,
                buffer,
            });
        }
        frame.pieces.push(piece(&self.recent_actions, r));
        frame
    }

    fn recent_identity(
        &self,
        s: &mut Surface,
        t: &Theme,
        fonts: &mut Fonts,
        r: RectF,
        info: &RecentInfo<'_>,
        title: &str,
    ) {
        let size = if r.h >= 72. { 46. } else { 34. };
        let pill = size + 12.;
        let padding = 6.;
        let cy = r.h / 2.;
        let style = if r.w < 430. || r.h < 70. {
            TextStyle::title_medium()
        } else {
            material::title()
        };
        let subtitle = if info.count < 2 && info.split.is_some() {
            Some(ui(
                "Open another app to split the screen",
                "Откройте второе приложение",
            ))
        } else {
            info.split.map(|side| match side {
                Side::Left => ui("Choose a window for the right", "Выберите окно справа"),
                Side::Right => ui("Choose a window for the left", "Выберите окно слева"),
            })
        };
        let text = info.notice.or(subtitle).unwrap_or(title);
        let counter = format!("{} / {}", info.index + 1, info.count);
        let count_w = if info.count > 1 {
            fonts.text_width_styled(material::label(), &counter) + 26.
        } else {
            0.
        };
        let start = padding + size + 14.;
        let text = fit_text(fonts, style, text, (r.w - start - count_w - 30.).max(1.));
        let width = (start + fonts.text_width_styled(style, &text) + count_w + 30.).min(r.w);
        let left = (r.w - width) / 2.;
        let right = left + width;
        let bg = if info.notice.is_some() {
            t.error_container
        } else {
            t.surface_container
        };
        let ink = if info.notice.is_some() {
            t.on_error_container
        } else {
            t.on_surface
        };
        s.fill_round_rect(left, cy - pill / 2., width, pill, pill / 2., bg);
        let center = (left + padding + size / 2., cy);
        if let Some(app) = info.app {
            self.adaptive_icon(s, fonts, t, self.window_icon(app).key, center, size);
        }
        fonts.draw_text_role(
            s,
            left + start,
            cy - style.line_height / 2.,
            style,
            &text,
            ink,
        );
        if count_w == 0. {
            return;
        }
        let y = cy - 15.;
        s.fill_round_rect(
            right - count_w - 12.,
            y,
            count_w,
            30.,
            15.,
            t.secondary_container,
        );
        fonts.draw_text_centered(
            s,
            (right - 12. - count_w / 2., cy),
            material::label(),
            &counter,
            t.on_secondary_container,
        );
    }

    fn empty_recents(
        &self,
        s: &mut Surface,
        t: &Theme,
        fonts: &mut Fonts,
        layout: Carousel,
        pressed: bool,
    ) {
        let r = layout.empty();
        let b = layout.open_apps();
        let style = if r.w >= 390. {
            TextStyle::headline_small()
        } else {
            TextStyle::title_medium()
        };
        if r.h >= 200. {
            s.fill_path(
                &crate::graphics::canvas::scallop(r.w / 2., 48., 44.),
                t.secondary_container,
            );
            fonts.draw_icon_centered(
                s,
                r.w / 2.,
                48.,
                "view_carousel",
                42.,
                t.on_secondary_container,
            );
        }
        let label = fit_text(
            fonts,
            style,
            ui("No recent apps", "Недавних приложений нет"),
            r.w - 24.,
        );
        let y = b.y - r.y - 33.;
        fonts.draw_text_centered(
            s,
            (r.w / 2., y + 1.),
            style,
            &label,
            Theme::with_alpha(t.scrim, 0.4),
        );
        fonts.draw_text_centered(s, (r.w / 2., y), style, &label, Color::WHITE);
        let x = b.x - r.x;
        let y = b.y - r.y;
        let (bg, fg) = if pressed {
            (t.primary_container, t.on_primary_container)
        } else {
            (t.primary, t.on_primary)
        };
        s.fill_round_rect(x, y, b.w, b.h, if pressed { 16. } else { b.h / 2. }, bg);
        fonts.draw_text_centered(
            s,
            (r.w / 2., y + b.h / 2.),
            material::body(),
            ui("All apps", "Все приложения"),
            fg,
        );
    }
}
