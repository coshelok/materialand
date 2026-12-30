//! Android power tiles and the second, explicit confirmation step.
use super::*;

fn colors(t: &Theme, action: PowerAction) -> (Color, Color, Color, Color) {
    match action {
        PowerAction::PowerOff => (t.error_container, t.on_error_container, t.error, t.on_error),
        PowerAction::Restart => (
            t.primary_container,
            t.on_primary_container,
            t.primary,
            t.on_primary,
        ),
        PowerAction::Logout => (
            t.tertiary_container,
            t.on_tertiary_container,
            t.tertiary,
            t.on_tertiary,
        ),
    }
}

fn emblem(
    s: &mut Surface,
    fonts: &mut Fonts,
    action: PowerAction,
    center: (f32, f32),
    r: f32,
    bg: Color,
    fg: Color,
) {
    let (x, y) = center;
    match action {
        PowerAction::PowerOff => s.circle(x, y, r, bg),
        PowerAction::Logout => s.fill_round_rect(x - r, y - r, 2. * r, 2. * r, 0.68 * r, bg),
        PowerAction::Restart => {
            // A fluted edge echoes the clock face, with ten broad lobes.
            let mut path = PathBuilder::new();
            for i in 0..240 {
                let a = std::f32::consts::TAU * i as f32 / 240.;
                let radius = r * (1. + 0.06 * (10. * a).cos());
                let (px, py) = (x + radius * a.cos(), y + radius * a.sin());
                if i == 0 {
                    path.move_to(px, py);
                } else {
                    path.line_to(px, py);
                }
            }
            path.close();
            if let Some(path) = path.finish() {
                s.fill_path(&path, bg);
            }
        }
    }
    fonts.draw_icon_centered(s, x, y, action.icon(), r * 1.18, fg);
}

impl Shell {
    pub(super) fn paint_android_power(
        &self,
        s: &mut Surface,
        fonts: &mut Fonts,
        t: &Theme,
        card: RectF,
    ) {
        let d = config::design();
        let k = (card.h / 400.).min(card.w / 600.);
        let cx = card.x + card.w / 2.;
        s.shadow_round_rect(
            card.x,
            card.y,
            card.w,
            card.h,
            44. * k,
            d.shadow.spread,
            t.shadow,
        );
        s.fill_round_rect(
            card.x,
            card.y,
            card.w,
            card.h,
            44. * k,
            t.surface_container_low,
        );
        let y = |v: f32| card.y + card.h * v / 400.;
        let text = |s: &mut Surface, fonts: &mut Fonts, cy, title: bool, label: &str| {
            let (style, ink) = if title {
                (
                    TextStyle {
                        size: (32. * k).max(17.),
                        line_height: 40.,
                        ..TextStyle::title_medium()
                    },
                    t.on_surface,
                )
            } else {
                (material::body(), t.on_surface_variant)
            };
            let name = fit_text(fonts, style, label, card.w - 48. * k);
            fonts.draw_text_centered(s, (cx, y(cy)), style, &name, ink);
        };
        let buttons = if let Some(action) = self.power_confirm {
            let (fill, ink, _, _) = colors(t, action);
            emblem(s, fonts, action, (cx, y(102.)), 64. * k, fill, ink);
            let question = match action {
                PowerAction::PowerOff => ui("Power off this computer?", "Выключить компьютер?"),
                PowerAction::Restart => ui("Restart this computer?", "Перезагрузить компьютер?"),
                PowerAction::Logout if self.power_direct => ui("Log out?", "Выйти из сеанса?"),
                PowerAction::Logout => {
                    ui("Close the desktop window?", "Закрыть окно рабочего стола?")
                }
            };
            text(s, fonts, 211., true, question);
            let warning = if self.power_direct {
                ui(
                    "Unsaved changes may be lost.",
                    "Несохранённые изменения могут быть потеряны.",
                )
            } else {
                ui(
                    "Save your work in this window before closing it.",
                    "Сохраните изменения в приложениях этого окна.",
                )
            };
            text(s, fonts, 257., false, warning);
            POWER_BACK..=POWER_CONFIRM
        } else {
            text(
                s,
                fonts,
                if self.power_direct { 54. } else { 40. },
                true,
                ui("Power", "Питание"),
            );
            if !self.power_direct {
                text(
                    s,
                    fonts,
                    76.,
                    false,
                    ui(
                        "Power off and restart are unavailable in windowed mode.",
                        "В оконном режиме нельзя выключить или перезапустить ПК.",
                    ),
                );
            }
            0..=POWER_CANCEL
        };
        for i in buttons {
            let key = PressKey::Power(i);
            let scale = self.press_scale(key);
            let mut r = android_button(card, i);
            let (x, cy) = (r.x + r.w / 2., r.y + r.h / 2.);
            r.w *= scale;
            r.h *= scale;
            r.x = x - r.w / 2.;
            r.y = cy - r.h / 2.;
            let radius = android_radius(i, r);
            let disabled = !self.power_direct && i < 2;
            let (bg, ink, badge, glyph) = if disabled {
                (
                    t.surface_container_high,
                    t.on_surface_variant,
                    t.surface_container_highest,
                    Theme::with_alpha(t.on_surface, 0.38),
                )
            } else if let Some(&action) = POWER_ACTIONS.get(i) {
                colors(t, action)
            } else if i == POWER_CONFIRM {
                (t.error, t.on_error, t.error, t.on_error)
            } else {
                (
                    t.surface_container_high,
                    t.on_surface,
                    t.primary,
                    t.on_primary,
                )
            };
            s.fill_round_rect(r.x, r.y, r.w, r.h, radius, bg);
            if !disabled {
                if self.power_selection == Some(i) {
                    s.stroke_round_rect(
                        r.x - 3.,
                        r.y - 3.,
                        r.w + 6.,
                        r.h + 6.,
                        radius + 3.,
                        3.,
                        t.primary,
                    );
                }
                let opacity = if self.press_power == Some(i) {
                    d.state.pressed
                } else if self.hover_power == Some(i) {
                    d.state.hover
                } else {
                    0.
                };
                if opacity > 0. {
                    s.fill_round_rect(r.x, r.y, r.w, r.h, radius, t.state_layer(ink, opacity));
                }
                self.draw_ripple(s, key, &round_rect_path(r.x, r.y, r.w, r.h, radius), ink);
            }
            let style = TextStyle {
                size: (19. * k).max(13.) * scale,
                line_height: 24.,
                ..TextStyle::title_medium()
            };
            if let Some(&action) = POWER_ACTIONS.get(i) {
                let name = fit_text(
                    fonts,
                    style,
                    android_label(action, self.power_direct),
                    r.w - 20. * k,
                );
                emblem(
                    s,
                    fonts,
                    action,
                    (x, r.y + r.h * 0.39),
                    r.w.min(r.h) * 0.245,
                    badge,
                    glyph,
                );
                fonts.draw_text_centered(s, (x, r.y + r.h * 0.77), style, &name, ink);
            } else {
                let label = match (i, self.power_confirm) {
                    (POWER_SETTINGS, _) => ui("Power settings", "Настройки питания"),
                    (POWER_CONFIRM, Some(action)) => android_label(action, self.power_direct),
                    _ => ui("Cancel", "Отмена"),
                };
                let gap = if i == POWER_SETTINGS && r.w > 220. {
                    34.
                } else {
                    0.
                };
                let name = fit_text(fonts, style, label, r.w - gap - 24. * k);
                if gap > 0. {
                    let width = fonts.text_width_styled(style, &name);
                    fonts.draw_icon_centered(
                        s,
                        x - width / 2. - 6.,
                        cy,
                        "settings",
                        24. * scale,
                        t.primary,
                    );
                }
                fonts.draw_text_centered(s, (x + gap / 2., cy), style, &name, ink);
            }
        }
    }
}
