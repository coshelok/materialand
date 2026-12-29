//! Search header and result rows, drawn at native size before the sheet transform.
use super::*;
use crate::app::settings::TARGETS;
use unicode_segmentation::UnicodeSegmentation;

fn setting_icon(id: &str) -> &'static str {
    match id {
        "appearance" | "palette" | "seed" | "variant" => "palette",
        "color-mode" => "brightness_6",
        "taskbar" | "tray" => "view_sidebar",
        "desktop" | "layout" => "apps",
        "windows" => "web_asset",
        "input" => "keyboard",
        "motion" | "reduce-motion" => "animation",
        "notifications" => "notifications",
        "displays" => "desktop_windows",
        "sound" => "volume_up",
        "network" => "wifi",
        "bluetooth" => "bluetooth",
        "power" => "power_settings_new",
        "clock" => "schedule",
        "date" => "calendar_today",
        "tiles" => "widgets",
        "history" => "history",
        _ => "tune",
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Highlight {
    Idle,
    Hovered,
    Selected,
}

impl Shell {
    pub(super) fn highlight(&self, slot: usize, selected: Option<usize>) -> Highlight {
        if selected == Some(slot) {
            Highlight::Selected
        } else if self.hover_result == Some(slot) {
            Highlight::Hovered
        } else {
            Highlight::Idle
        }
    }
    pub(super) fn paint_search_header(
        &self,
        layer: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        win: (f32, f32),
        offset: (f32, f32),
    ) {
        let (w, h) = win;
        let (ox, oy) = offset;
        let d = &config::design().launcher;
        let sp = search_rect(w, h);
        if android_mode() {
            let cx = w / 2. - ox;
            layer.fill_round_rect(cx - 24., 7., 48., 4., 2., theme.outline_variant);
            for (hit, r) in android::drawer_buttons(w, h) {
                let (x, y) = (r.x - ox + r.w / 2., r.y - oy + r.h / 2.);
                layer.circle(
                    x,
                    y,
                    r.w / 2.,
                    if self.press_search == Some(hit) {
                        theme.secondary_container
                    } else {
                        theme.surface_container_high
                    },
                );
                fonts.draw_icon_centered(
                    layer,
                    x,
                    y,
                    if hit == LauncherHit::Dismiss {
                        "arrow_downward"
                    } else {
                        "settings"
                    },
                    26.,
                    theme.on_surface,
                );
            }
        }
        let x = sp.x - ox;
        let cy = sp.y - oy + sp.h / 2.;
        layer.fill_round_rect(
            x,
            sp.y - oy,
            sp.w,
            sp.h,
            sp.h / 2.,
            if android_mode() {
                Theme::mix(theme.surface_container_high, theme.primary_container, 0.38)
            } else {
                theme.surface_container_high
            },
        );
        fonts.draw_icon_centered(
            layer,
            x + d.search_icon_x,
            cy,
            "search",
            d.search_icon_size,
            theme.primary,
        );
        let start = x + d.search_label_x;
        let mut end = x + sp.w - d.search_icon_x;
        let style = if tablet_mode() {
            material::title()
        } else {
            TextStyle::body_large()
        };
        let mut hint = match self.scope() {
            Scope::Windows => ui("Search open windows", "Поиск по открытым окнам"),
            Scope::Settings => ui("Search settings", "Поиск в настройках"),
            _ => ui(
                "Search apps, windows and settings",
                "Поиск приложений, окон и настроек",
            ),
        };
        if let Some(clear) = self.clear_rect(w, h) {
            end = clear.x - ox - 8.;
            let cx = clear.x - ox + clear.w / 2.;
            layer.circle(
                cx,
                cy,
                16.,
                if self.press_search == Some(LauncherHit::Clear) {
                    theme.secondary_container
                } else {
                    theme.surface_container_highest
                },
            );
            fonts.draw_icon_centered(layer, cx, cy, "close", 18., theme.on_surface);
        }
        let width = (end - start - 6.).max(0.);
        let empty = self.launcher_query.is_empty();
        if empty && fonts.text_width_styled(style, hint) > width {
            hint = ui("Search", "Поиск");
        }
        let mut text = if empty { hint } else { &self.launcher_query };
        // Always show the insertion end of a long query.
        if !empty {
            let mut used = 0.;
            for (i, g) in text.grapheme_indices(true).rev() {
                used += fonts.text_width_styled(style, g) + style.tracking;
                if used > width {
                    text = &text[i + g.len()..];
                    break;
                }
            }
        }
        if width > 0. {
            fonts.draw_text_role(
                layer,
                start,
                cy - style.line_height / 2.,
                style,
                text,
                if empty {
                    theme.on_surface_variant
                } else {
                    theme.on_surface
                },
            );
            if !empty {
                let cursor = start + fonts.text_width_styled(style, text) + 2.;
                layer.fill_round_rect(cursor, cy - 11., 2., 22., 1., theme.primary);
            }
        }
        for (index, (scope, r)) in self.scope_rects(w, h).enumerate() {
            let selected = self.scope() == scope;
            let (bg, fg) = if selected {
                (theme.primary, theme.on_primary)
            } else if self.press_search == Some(LauncherHit::Scope(scope)) {
                (theme.secondary_container, theme.on_secondary_container)
            } else {
                (theme.surface_container_high, theme.on_surface_variant)
            };
            let (label, glyph) = scope.label();
            let cx = r.x - ox + r.w / 2.;
            let cy = r.y - oy + r.h / 2.;
            let x = r.x - ox;
            let y = r.y - oy;
            if android_mode() && !selected {
                // Short inside corners connect the inactive segments. The
                // selected scope separates into a complete capsule.
                let radius = r.h / 2.;
                if r.w >= r.h && (index == 0 || index + 1 == self.scopes().len()) {
                    let outer = if index == 0 { x } else { x + r.w - radius * 2. };
                    layer.fill_round_rect(outer, y, radius * 2., r.h, radius, bg);
                    let inner = if index == 0 { x + radius } else { x };
                    layer.fill_round_rect(inner, y, r.w - radius, r.h, 8., bg);
                } else {
                    layer.fill_round_rect(x, y, r.w, r.h, 8., bg);
                }
            } else {
                layer.fill_round_rect(x, y, r.w, r.h, r.h / 2., bg);
            }
            let glyph = if android_mode() && selected {
                "check"
            } else {
                glyph
            };
            let style = if android_mode() {
                TextStyle {
                    size: 16.,
                    line_height: 22.,
                    ..TextStyle::title_small()
                }
            } else {
                material::label()
            };
            let label_w = fonts.text_width_styled(style, label);
            if label_w + 42. <= r.w {
                fonts.draw_icon_centered(layer, cx - label_w / 2. - 4., cy, glyph, 20., fg);
                fonts.draw_text_centered(layer, (cx + 13., cy), style, label, fg);
            } else if label_w + 8. <= r.w {
                fonts.draw_text_centered(layer, (cx, cy), style, label, fg);
            } else {
                fonts.draw_icon_centered(layer, cx, cy, glyph, 20., fg);
            }
        }
        let viewport = self.result_layout(w, h).viewport;
        if !android_mode() && self.search_results().is_empty() && viewport.h >= 40. {
            self.paint_empty_search(
                layer,
                fonts,
                theme,
                RectF {
                    x: viewport.x - ox,
                    y: viewport.y - oy,
                    ..viewport
                },
            );
        }
    }
    pub(super) fn paint_empty_search(
        &self,
        layer: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        viewport: RectF,
    ) {
        let (title, subtitle) = match (self.launcher_query.trim().is_empty(), self.scope()) {
            (true, Scope::Windows) => (
                ui("No open windows", "Нет открытых окон"),
                ui(
                    "Start an app to see it here",
                    "Откройте приложение, чтобы увидеть его здесь",
                ),
            ),
            (true, _) => (ui("No apps found", "Приложения не найдены"), ""),
            (false, Scope::All) => (
                ui("No results", "Ничего не найдено"),
                ui(
                    "Try a shorter name or another keyword",
                    "Сократите запрос или попробуйте другое слово",
                ),
            ),
            _ => (
                ui("No results here", "Здесь ничего нет"),
                ui(
                    "Choose All to search everywhere",
                    "Выберите «Все», чтобы искать везде",
                ),
            ),
        };
        let cx = viewport.x + viewport.w / 2.;
        let cy = viewport.y + viewport.h / 2.;
        if viewport.h >= 176. {
            layer.circle(cx, cy - 40., 34., theme.secondary_container);
            fonts.draw_icon_centered(
                layer,
                cx,
                cy - 40.,
                "search_off",
                34.,
                theme.on_secondary_container,
            );
        }
        let y = if viewport.h >= 176. {
            cy + 21.
        } else if viewport.h >= 84. {
            cy - 14.
        } else {
            cy
        };
        fonts.draw_text_centered(layer, (cx, y), material::title(), title, theme.on_surface);
        if viewport.h >= 84. {
            let sub = fit_text(fonts, material::label(), subtitle, viewport.w - 12.);
            fonts.draw_text_centered(
                layer,
                (cx, y + 29.),
                material::label(),
                &sub,
                theme.on_surface_variant,
            );
        }
    }

    fn result_label(&self, item: SearchItem) -> (&str, &str, &str) {
        match item {
            SearchItem::App(i) => (
                &self.apps[i].name,
                &self.apps[i].icon,
                ui("App", "Приложение"),
            ),
            SearchItem::Window(i) => {
                let entry = &self.search_windows[i];
                (&entry.title, &entry.icon, ui("Window", "Окно"))
            }
            SearchItem::Setting(i) => (
                android::setting_label(i),
                setting_icon(TARGETS[i].0),
                ui("Settings", "Настройки"),
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_result(
        &self,
        s: &mut Surface,
        fonts: &mut Fonts,
        theme: &Theme,
        item: SearchItem,
        state: Highlight,
        layout: ResultLayout,
        scale: f32,
    ) {
        let selected = state == Highlight::Selected;
        let rect = layout.rect(0, 0.);
        if layout.grid {
            if state != Highlight::Idle {
                s.fill_round_rect(
                    0.,
                    0.,
                    rect.w,
                    rect.h,
                    config::design().shape.large,
                    Theme::with_alpha(theme.primary, if selected { 0.16 } else { 0.08 }),
                );
            }
            let SearchItem::App(i) = item else {
                unreachable!()
            };
            self.draw_launcher_tile(s, fonts, theme, &self.apps[i], (0., 0.), scale, false);
            return;
        }
        let (title, key, kind) = self.result_label(item);
        let (bg, fg) = if selected {
            (theme.secondary_container, theme.on_secondary_container)
        } else {
            (
                if state == Highlight::Hovered {
                    theme.surface_container_highest
                } else {
                    theme.surface_container
                },
                theme.on_surface,
            )
        };
        s.fill_round_rect(0., 0., rect.w, rect.h, 20., bg);
        let icon = layout.icon(rect);
        let cx = icon.x + icon.w / 2. - rect.x;
        let cy = rect.h / 2.;
        let (fill, ink, glyph) = match item {
            SearchItem::App(_) if selected => {
                (theme.primary, theme.on_primary, config::icon_for_key(key))
            }
            SearchItem::App(_) => (
                theme.primary_container,
                theme.on_primary_container,
                config::icon_for_key(key),
            ),
            SearchItem::Window(_) => (
                theme.tertiary_container,
                theme.on_tertiary_container,
                "web_asset",
            ),
            SearchItem::Setting(_) => (theme.surface_container_highest, theme.primary, key),
        };
        if android_mode() && !matches!(item, SearchItem::Setting(_)) {
            self.adaptive_icon(s, fonts, theme, key, (cx, cy), icon.w * scale);
        } else {
            s.circle(cx, cy, icon.w * scale / 2., fill);
            if matches!(item, SearchItem::Setting(_))
                || !self.app_icon(key).paint(s, (cx, cy), 34. * scale)
            {
                fonts.draw_icon_centered(s, cx, cy, glyph, 24. * scale, ink);
            }
        }
        let left = cx + icon.w / 2. + 14.;
        let right = if rect.w >= 240. { 56. } else { 12. };
        let space = rect.w - left - right;
        let style = TextStyle::title_medium();
        let title = fit_text(fonts, style, title, space);
        let mut subtitle = kind.to_string();
        if let SearchItem::Window(i) = item {
            let app = &self.search_windows[i].app;
            if !app.is_empty() && *app != self.search_windows[i].title {
                subtitle = format!("{} · {app}", ui("Window", "Окно"));
            }
        }
        let sub = TextStyle::body_medium();
        let subtitle = fit_text(fonts, sub, &subtitle, space);
        fonts.draw_text_role(
            s,
            left,
            cy - 10. - style.line_height / 2.,
            style,
            &title,
            fg,
        );
        fonts.draw_text_role(
            s,
            left,
            cy + 12. - sub.line_height / 2.,
            sub,
            &subtitle,
            if selected {
                fg
            } else {
                theme.on_surface_variant
            },
        );
        if rect.w >= 240. {
            let x = rect.w - 32.;
            if selected {
                s.fill_round_rect(x - 17., cy - 14., 34., 28., 10., theme.primary);
                fonts.draw_icon_centered(s, x, cy, "keyboard_return", 18., theme.on_primary);
            } else {
                fonts.draw_icon_centered(
                    s,
                    x,
                    cy,
                    "keyboard_arrow_right",
                    20.,
                    theme.on_surface_variant,
                );
            }
        }
    }
    pub(super) fn result_tile(
        &mut self,
        fonts: &mut Fonts,
        theme: &Theme,
        item: SearchItem,
        slot: usize,
        state: Highlight,
        layout: ResultLayout,
    ) -> MemoryRenderBuffer {
        if layout.grid && state == Highlight::Idle {
            let SearchItem::App(i) = item else {
                unreachable!()
            };
            return self.app_tile(fonts, theme, &self.apps[i].clone(), 1., false, false);
        }
        let rect = layout.rect(slot, 0.);
        let (title, icon, kind) = self.result_label(item);
        let mut hash = KeyHash::new()
            .u64(theme.cache_key())
            .f32(rect.w)
            .f32(rect.h)
            .str(title)
            .str(icon)
            .str(kind)
            .u64(state as u64)
            .u32(self.calendar.now.day);
        if let SearchItem::Window(i) = item {
            hash = hash.str(&self.search_windows[i].app);
        }
        let key = hash.finish();
        if let Some(row) = self.search_rows.get(&slot).filter(|row| row.key == key) {
            return row.buffer.clone();
        }
        let mut surface = Surface::new(rect.w.ceil() as u32, rect.h.ceil() as u32);
        self.draw_result(&mut surface, fonts, theme, item, state, layout, 1.);
        let buffer = surface.to_memory_buffer();
        self.search_rows.insert(
            slot,
            Piece {
                key,
                surface,
                buffer: buffer.clone(),
            },
        );
        buffer
    }
}
