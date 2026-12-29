//! Android control center. Keep volume and brightness on a small independent
//! raster so dragging either thumb doesn't redraw the tiles or the clock.
use super::android_shade::shade_brightness_rect;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelHit {
    Mute,
    Volume(u8),
}

const LEVEL_GAP: f32 = 14.;
pub fn shade_header_button(r: RectF, index: usize) -> RectF {
    let side = config::design()
        .shade
        .header_button_width
        .min((r.w / 6.).max(1.));
    RectF {
        x: r.right() - 18. - (index + 1) as f32 * side,
        y: r.y + 44. - side / 2.,
        w: side,
        h: side,
    }
}

fn volume_rect(w: f32, h: f32) -> RectF {
    let r = shade_brightness_rect(w, h);
    RectF {
        y: r.bottom() + LEVEL_GAP,
        ..r
    }
}

/// Only the middle of the rail changes value. Both end caps are reachable
/// even near the edge of the display. The audio pictogram has its own target.
fn rail(r: RectF) -> (f32, f32) {
    let start = (r.h + 24.).min(r.w * 0.38);
    let end = (r.w - 76.).max(r.w * 0.62);
    (start, (end - start).max(1.))
}
pub(super) fn level(r: RectF, x: f32) -> f32 {
    let (left, range) = rail(r);
    ((x - r.x - left) / range).clamp(0., 1.)
}
pub fn shade_volume_value(w: f32, h: f32, x: f32) -> u8 {
    (level(volume_rect(w, h), x) * 100.).round() as u8
}
pub fn shade_volume_hit(w: f32, h: f32, pos: Point<f64, Logical>) -> Option<LevelHit> {
    let r = volume_rect(w, h);
    if !r.contains_rounded(pos, r.h / 2.) {
        return None;
    }
    if pos.x < f64::from(r.x + r.h.min(r.w / 3.)) {
        Some(LevelHit::Mute)
    } else {
        Some(LevelHit::Volume(shade_volume_value(w, h, pos.x as f32)))
    }
}

struct Level<'a> {
    glyph: &'a str,
    absent: &'a str,
    percent: Option<u16>,
    value: f32,
    alternate: bool,
    muted: bool,
    error: bool,
}

impl Level<'_> {
    fn paint(&self, s: &mut Surface, fonts: &mut Fonts, t: &Theme, r: RectF) {
        let cy = r.y + r.h / 2.;
        let (start, range) = rail(r);
        let available = self.percent.is_some();
        let (fill, ink) = if !available || self.muted {
            (t.surface_container_highest, t.on_surface_variant)
        } else if self.alternate {
            (t.tertiary, t.on_tertiary)
        } else {
            (t.primary, t.on_primary)
        };
        let cap = r.h.min(r.w / 3.);
        let cx = r.x + cap / 2.;
        let track = t.surface_container_highest;
        let start_x = if self.alternate { cap + 8. } else { 0. };
        let track_x = r.x + start_x;
        s.fill_round_rect(track_x, r.y, r.w - start_x, r.h, r.h / 2., track);
        if self.alternate {
            s.circle(cx, cy, cap / 2., if available { fill } else { track });
        }
        let icon_ink = if available { ink } else { t.on_surface_variant };
        if let Some(percent) = self.percent {
            let from = r.x + start;
            let thumb = from + range * self.value.clamp(0., 1.);
            let active = if self.muted {
                t.on_surface_variant
            } else {
                fill
            };
            // Keep the leading edge semicircular and the thumb flat, even
            // at zero. The center of the handle is the exact pointer value.
            let left = if self.alternate { from - 10. } else { track_x };
            let width = (thumb - left).max(0.);
            let radius = (width / 2.).min(r.h / 2.);
            s.fill_round_rect(left, r.y, width, r.h, radius, active);
            s.fill_round_rect(left + radius, r.y, width - radius, r.h, 0., active);
            s.fill_round_rect(thumb - 7., cy - 28., 14., 56., 7., t.surface_container_low);
            s.fill_round_rect(thumb - 3., cy - 23., 6., 46., 3., active);
            fonts.draw_icon_centered(s, cx, cy, self.glyph, 26., icon_ink);
            if self.error {
                fonts.draw_icon_centered(s, r.right() - 34., cy, "error_outline", 21., t.error);
            } else if r.w > 205. {
                fonts.draw_text_centered(
                    s,
                    (r.right() - 35., cy),
                    material::label(),
                    &format!("{percent}%"),
                    t.on_surface,
                );
            }
        } else {
            fonts.draw_icon_centered(s, cx, cy, self.glyph, 26., icon_ink);
            let label = fit_text(
                fonts,
                material::body(),
                self.absent,
                (r.w - cap - 18.).max(1.),
            );
            fonts.draw_text_role(
                s,
                r.x + cap,
                cy - material::body().line_height / 2.,
                material::body(),
                &label,
                t.on_surface_variant,
            );
        }
    }
}

impl Shell {
    pub(super) fn render_levels(
        &mut self,
        t: &Theme,
        fonts: &mut Fonts,
        w: f32,
        h: f32,
        brightness: f32,
    ) -> LayerFrame {
        let r = shade_brightness_rect(w, h);
        let volume = volume_rect(w, h);
        let height = volume.bottom() - r.y;
        let muted = self.sound.volume.is_some_and(|v| v.muted);
        let value = self
            .volume_preview
            .map(u16::from)
            .or_else(|| self.sound.volume.map(|v| v.percent));
        let key = KeyHash::new()
            .u64(t.cache_key())
            .f32(r.w)
            .f32(height)
            .bool(self.brightness_available)
            .bool(self.brightness_error)
            .f32(brightness)
            .bool(value.is_some())
            .u32(u32::from(value.unwrap_or_default()))
            .bool(muted)
            .bool(self.sound.error.is_some())
            .bool(self.sound.loading)
            .finish();
        if !self.shade_levels.select(key) {
            let mut s = Surface::new(r.w.ceil() as u32, height.ceil() as u32);
            let row = RectF { x: 0., y: 0., ..r };
            Level {
                glyph: "brightness_6",
                absent: ui("Brightness unavailable", "Яркость недоступна"),
                percent: self
                    .brightness_available
                    .then_some((brightness * 100.).round() as u16),
                value: (brightness - BRIGHTNESS_MIN) / (BRIGHTNESS_MAX - BRIGHTNESS_MIN),
                alternate: false,
                muted: false,
                error: self.brightness_error,
            }
            .paint(&mut s, fonts, t, row);
            Level {
                glyph: if muted {
                    "volume_off"
                } else if value == Some(0) {
                    "volume_mute"
                } else {
                    "volume_up"
                },
                absent: if self.sound.loading {
                    ui("Finding audio devices…", "Поиск аудиоустройств…")
                } else {
                    ui("Volume unavailable", "Громкость недоступна")
                },
                percent: value,
                value: f32::from(value.unwrap_or_default()) / 100.,
                alternate: true,
                muted,
                error: self.sound.error.is_some(),
            }
            .paint(
                &mut s,
                fonts,
                t,
                RectF {
                    y: volume.y - r.y,
                    ..row
                },
            );
            let buffer = s.to_memory_buffer();
            self.shade_levels.store(CachedLayer {
                key,
                surface: s,
                buffer,
            });
        }
        LayerFrame {
            rounded: Some(RoundedClip {
                rect: quick_settings_rect(w, h),
                radius: sheet_radius(),
            }),
            buffer: self.shade_levels.as_ref().unwrap().buffer.clone(),
            source: Some(RectF {
                x: 0.,
                y: 0.,
                w: r.w,
                h: height,
            }),
            loc: (f64::from(r.x), f64::from(r.y)).into(),
            size: Some((r.w.round() as i32, height.round() as i32).into()),
        }
    }
}

fn radio_status(r: &crate::system::Radio) -> &str {
    if !r.available {
        ui("Unavailable", "Недоступно")
    } else if r.busy {
        ui("Updating…", "Обновление…")
    } else if !r.enabled {
        ui("Off", "Выкл.")
    } else {
        match r.label.as_str() {
            "" | "On" => ui("On", "Вкл."),
            "Not connected" => ui("Not connected", "Нет подключения"),
            _ => &r.label,
        }
    }
}

impl Shell {
    pub(super) fn paint_notice_header(
        &self,
        s: &mut Surface,
        fonts: &mut Fonts,
        t: &Theme,
        r: RectF,
    ) {
        let title = ui("Notifications", "Уведомления");
        let style = TextStyle::headline_small();
        fonts.draw_text_role(
            s,
            28.,
            44. - style.line_height / 2.,
            style,
            title,
            t.on_surface,
        );
        let x = fonts.text_width_styled(style, title) + 42.;
        let count = self.notifications.items.len();
        if count > 0 {
            let label = count.to_string();
            let width = (fonts.text_width_styled(material::label(), &label) + 20.).max(32.);
            s.fill_round_rect(x, 28., width, 32., 16., t.secondary_container);
            fonts.draw_text_centered(
                s,
                (x + width / 2., 44.),
                material::label(),
                &label,
                t.on_secondary_container,
            );
        }
        if self.notifications.quiet {
            fonts.draw_icon_centered(s, r.w - 46., 44., "notifications_paused", 25., t.primary);
        }
    }

    pub(super) fn paint_control_header(
        &self,
        s: &mut Surface,
        fonts: &mut Fonts,
        t: &Theme,
        rect: RectF,
        split: bool,
    ) {
        let d = config::design();
        let pad = d.shadow.padding;
        let r = RectF {
            x: pad,
            y: pad,
            ..rect
        };
        let root =
            !self.notifications_open && !self.appearance_page && self.connection_page.is_none();
        let buttons = if root && split { 2 } else { 3 };
        let available = (shade_header_button(r, buttons - 1).x - pad - 36.).max(1.);
        let title = if self.appearance_page {
            ui("Wallpaper & style", "Обои и стиль")
        } else if self.notifications_open {
            ui("Notifications", "Уведомления")
        } else {
            match self.connection_page {
                Some(QuickAction::Wifi) => "Wi-Fi",
                Some(QuickAction::Bluetooth) => "Bluetooth",
                Some(QuickAction::Sound) => ui("Audio output", "Аудиовыход"),
                _ => self.clock.as_str(),
            }
        };
        let style = if root && available >= 148. {
            TextStyle {
                size: d.shade.clock_size,
                line_height: d.shade.clock_line_height,
                ..TextStyle::headline_small()
            }
        } else if available < 160. {
            material::title()
        } else {
            TextStyle::headline_small()
        };
        let title = fit_text(fonts, style, title, available);
        let x = pad + 28.;
        fonts.draw_text_role(
            s,
            x,
            pad + 44. - style.line_height / 2.,
            style,
            &title,
            t.on_surface,
        );
        if root || self.appearance_error.is_some() {
            let date = android::date(&self.calendar.now);
            let mut text = if let Some(error) = self.appearance_error.as_ref() {
                error.clone()
            } else {
                date
            };
            let ink = if self.appearance_error.is_some() {
                t.error
            } else {
                t.on_surface_variant
            };
            if self.appearance_error.is_none() && r.w > 485. {
                if let Some(b) = self.system_status.battery.as_ref() {
                    let state = if b.charging {
                        ui("charging", "заряжается")
                    } else if b.plugged {
                        ui("plugged in", "питание от сети")
                    } else {
                        ui("battery", "заряд")
                    };
                    if android::russian() && !b.plugged && !b.charging {
                        text.push_str(&format!("    ·    Заряд {}%", b.percent));
                    } else {
                        text.push_str(&format!("    ·    {}% {state}", b.percent));
                    }
                }
            }
            let retry = self.appearance_error.is_some();
            let text = fit_text(
                fonts,
                material::label(),
                &text,
                rect.w - 56. - if retry { 96. } else { 0. },
            );
            fonts.draw_text_role(s, x, pad + 72., material::label(), &text, ink);
            if retry {
                fonts.draw_text_role(
                    s,
                    r.right() - 108.,
                    pad + 72.,
                    material::label(),
                    ui("Retry", "Повторить"),
                    t.primary,
                );
            }
        }
        for i in 0..buttons {
            let b = shade_header_button(r, i);
            let (glyph, bg, fg) = match i {
                0 => (
                    "power_settings_new",
                    t.primary_container,
                    t.on_primary_container,
                ),
                1 => ("settings", t.surface_container_highest, t.on_surface),
                _ if root => ("notifications", t.surface_container_highest, t.on_surface),
                _ => ("arrow_back", t.surface_container_highest, t.on_surface),
            };
            let (cx, cy) = (b.x + b.w / 2., b.y + b.h / 2.);
            s.circle(cx, cy, (b.w / 2. - 4.).max(1.), bg);
            fonts.draw_icon_centered(s, cx, cy, glyph, 24f32.min(b.w * 0.52), fg);
            if i == 2 && root && !self.notifications.items.is_empty() {
                s.circle(b.right() - 10., b.y + 10., 5., t.primary);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_control_tile(
        &self,
        s: &mut Surface,
        fonts: &mut Fonts,
        t: &Theme,
        r: RectF,
        action: Option<QuickAction>,
        label: &str,
        glyph: &str,
    ) {
        use QuickAction::*;
        let key = action.map(|a| PressKey::Tile(quick_action_index(a)));
        let scale = key.map_or(1., |k| self.press_scale(k));
        let current = self
            .sound
            .outputs
            .iter()
            .find(|o| o.name == self.sound.current);
        let details = matches!(action, Some(Wifi | Bluetooth | Sound));
        let enabled = match action {
            Some(DarkMode) => f32::from(u8::from(t.is_dark)),
            Some(a @ (Wifi | Bluetooth | NightLight | Quiet | ReduceMotion)) => {
                self.switch_spring(a).clamp(0., 1.)
            }
            _ => 0.,
        };
        let disabled = match action {
            Some(Wifi) => !self.system_status.wifi.available,
            Some(Bluetooth) => !self.system_status.bluetooth.available,
            Some(NightLight) => !self.night_light_available,
            _ => false,
        };
        let connected;
        let status = match action {
            Some(Bluetooth)
                if android::russian()
                    && self.system_status.bluetooth.enabled
                    && !self.system_status.bluetooth.busy
                    && self.system_status.bluetooth.available
                    && self.system_status.bluetooth.label.ends_with(" connected") =>
            {
                let active = self.system_status.devices.iter().filter(|d| d.connected);
                connected = match active.clone().count() {
                    1 => active.into_iter().next().unwrap().name.clone(),
                    0 => ui("On", "Вкл.").into(),
                    n => format!("Подключено устройств — {n}"),
                };
                &connected
            }
            Some(Wifi) => radio_status(&self.system_status.wifi),
            Some(Bluetooth) => radio_status(&self.system_status.bluetooth),
            Some(Sound) => match current {
                Some(out) if !out.description.trim().is_empty() => &out.description,
                Some(out) => &out.name,
                None if self.sound.loading => ui("Loading…", "Загрузка…"),
                None => ui("No device", "Нет устройства"),
            },
            None => ui("Color palette", "Палитра цветов"),
            _ if disabled => ui("Unavailable", "Недоступно"),
            _ if enabled > 0.5 => ui("On", "Вкл."),
            _ => ui("Off", "Выкл."),
        };
        let amount = if disabled { 0. } else { enabled };
        let (accent, accent_on) = match action {
            Some(Bluetooth) => (t.primary, t.on_primary),
            Some(NightLight | Quiet) => (t.tertiary, t.on_tertiary),
            _ => (t.primary, t.on_primary),
        };
        let bg = Theme::mix(t.surface_container_high, accent, amount);
        let on = Theme::mix(
            if disabled {
                t.on_surface_variant
            } else {
                t.on_surface
            },
            accent_on,
            amount,
        );
        let sub = Theme::mix(t.on_surface_variant, accent_on, amount);
        let tool = matches!(action, Some(NightLight | Quiet | ReduceMotion) | None);
        let side = (r.h - 36.).min(r.w - 6.).clamp(1., 110.);
        let w = if tool { side } else { r.w } * scale;
        let h = if tool { side } else { r.h } * scale;
        let x = r.x + (r.w - w) / 2.;
        let y = r.y + (r.h - h - if tool { 30. } else { 0. }) / 2.;
        let cy = y + h / 2.;
        // The same spring drives shape, color and the icon. Reversing the
        // toggle while the radio is updating preserves the current pose.
        let radius = h.min(w) * (0.50 - amount * 0.27);
        let bg = if action.is_none() {
            t.tertiary_container
        } else {
            bg
        };
        s.fill_round_rect(x, y, w, h, radius, bg);
        if tool {
            let ink = if action.is_none() {
                t.on_tertiary_container
            } else {
                on
            };
            let size = (side * 0.43).min(36.) * scale * (1. + 0.08 * amount);
            fonts.draw_icon_centered(s, x + w / 2., cy, glyph, size, ink);
            let style = if r.w >= 145. {
                TextStyle::title_medium()
            } else {
                material::label()
            };
            let label = if disabled {
                ui("Unavailable", "Недоступно")
            } else if r.w < 134. && action == Some(ReduceMotion) {
                ui("Motion", "Движение")
            } else {
                label
            };
            let text = fit_text(fonts, style, label, r.w - 2.);
            fonts.draw_text_centered(
                s,
                (r.x + r.w / 2., r.bottom() - 14.),
                style,
                &text,
                if disabled {
                    t.on_surface_variant
                } else {
                    t.on_surface
                },
            );
        } else {
            let narrow = r.w < 256.;
            let cx = x + if narrow { 29. } else { 43. } * scale;
            let tx = x + if narrow { 51. } else { 74. } * scale;
            fonts.draw_icon_centered(s, cx, cy, glyph, if narrow { 24. } else { 32. } * scale, on);
            let title = if narrow {
                TextStyle::title_medium()
            } else {
                material::title()
            };
            let body = if narrow {
                material::label()
            } else {
                material::body()
            };
            let max = (x + w - tx - if details { 52. } else { 18. }).max(1.);
            let ty = cy - (title.line_height + body.line_height) / 2.;
            let title_text = fit_text(fonts, title, label, max);
            fonts.draw_text_role(s, tx, ty, title, &title_text, on);
            let status = fit_text(fonts, body, status, max);
            fonts.draw_text_role(s, tx, ty + title.line_height, body, &status, sub);
            if details {
                let split = action != Some(Sound);
                let arrow = x + w - 27.;
                if split {
                    s.fill_round_rect(
                        arrow - 20.,
                        cy - 25.,
                        40.,
                        50.,
                        20.,
                        Theme::with_alpha(on, 0.14),
                    );
                }
                fonts.draw_icon_centered(s, arrow, cy, "chevron_right", 24., on);
            }
        }
        if let Some(key) = key {
            if self.press_tile == action {
                s.fill_round_rect(
                    x,
                    y,
                    w,
                    h,
                    radius,
                    t.state_layer(on, config::design().state.pressed),
                );
            }
            self.draw_ripple(s, key, &round_rect_path(x, y, w, h, radius), on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeSpec;
    #[test]
    fn android_volume_preview_and_notice_drag_reuse_both_columns() {
        if !config::android_test() {
            return;
        }
        let spec = ThemeSpec::default();
        let mut shell = Shell::new_pending_icons(vec![], spec);
        let mut fonts = Fonts::load().unwrap();
        shell.set_reduce_motion(true);
        shell.set_quick_settings_open(true);
        shell
            .notifications
            .items
            .push(crate::notifications::Notice {
                id: 3,
                app: "Mail".into(),
                ..Default::default()
            });
        let t = spec.dark();
        let mut render = |s: &mut Shell, v| {
            s.render_quick_settings(&t, &mut fonts, 1920., 1080., 1., v, spec.variant, None)
        };
        render(&mut shell, 0.65);
        let address =
            |cache: &LayerCache| cache.as_ref().unwrap().surface.pixmap.data().as_ptr() as usize;
        let quick = address(&shell.qs_layer);
        let notices = address(&shell.notice_layer);
        let levels = address(&shell.shade_levels);
        let strip = &shell.shade_levels.as_ref().unwrap().surface;
        assert!(strip.width() <= 672 && strip.pixmap.height() <= 130);
        shell.volume_preview = Some(54);
        render(&mut shell, 0.72);
        assert_ne!(levels, address(&shell.shade_levels));
        let updated = address(&shell.shade_levels);
        let panel = notification_panel(1920., 1080.);
        for dx in [-135., -1., 138., 728.] {
            shell.notice_drag = Some((3, shell.notifications.revision, dx));
            let frame = render(&mut shell, 0.72);
            assert_eq!(quick, address(&shell.qs_layer));
            assert_eq!(notices, address(&shell.notice_layer));
            assert_eq!(updated, address(&shell.shade_levels));
            if dx < panel.w {
                let (crop, opacity) = frame
                    .pieces
                    .iter()
                    .find(|(layer, _)| layer.source.is_some_and(|r| r.w == panel.w - dx.abs()))
                    .unwrap();
                assert!(*opacity < 1. && *opacity > 0.);
                assert_eq!(crop.loc.x as f32, panel.x + dx.max(0.));
                assert_eq!(crop.source.unwrap().x, (-dx).max(0.));
            }
        }
    }
}
