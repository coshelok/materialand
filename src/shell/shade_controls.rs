//! Android control center. Keep volume and brightness on a small independent
//! raster so dragging either thumb doesn't redraw the tiles or the clock.
use super::android_shade::shade_brightness_rect;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelHit {
    Mute,
    Volume(u8),
}

pub(super) const LEVEL_GAP: f32 = 14.;
const MUTE_GAP: f32 = 8.;

// Keep the clock, status and retry action clear of both scrollable rails.
pub(super) fn level_dimensions() -> (f32, f32) {
    let d = config::design();
    (
        d.shade.brightness_y.max(96.),
        d.shade.brightness_height.clamp(40., 96.),
    )
}

/// Shared origin for drawing the compact tool and expanding its detail page.
/// The label below the disc is part of the tap target only.
pub(super) fn tool_rect(r: RectF) -> RectF {
    let side = (r.h - 36.).min(r.w - 6.).clamp(1., 110.);
    RectF {
        x: r.x + (r.w - side) / 2.,
        y: r.y + (r.h - side - 30.) / 2.,
        w: side,
        h: side,
    }
}

pub(super) fn tool_label(
    fonts: &mut Fonts,
    action: Option<QuickAction>,
    label: &str,
    width: f32,
) -> (TextStyle, String) {
    let mut style = if width >= 143. {
        TextStyle::title_medium()
    } else {
        material::label()
    };
    let name = if action == Some(QuickAction::ReduceMotion)
        && fonts.text_width_styled(style, label) > width
    {
        ui("Motion", "Движение")
    } else {
        label
    };
    // Let long translated names fit a three-column row before ellipsizing.
    let measured = fonts.text_width_styled(style, name);
    if measured > width {
        style.size = (style.size * width / measured)
            .floor()
            .max(12.)
            .min(style.size);
    }
    (style, fit_text(fonts, style, name, width))
}

pub fn shade_header_button(r: RectF, index: usize) -> RectF {
    let side = config::design()
        .shade
        .header_button_width
        .max(40.)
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
    let cap = r.h.min(r.w / 3.);
    let mute = RectF {
        y: r.y + (r.h - cap) / 2.,
        w: cap,
        h: cap,
        ..r
    };
    if mute.contains_rounded(pos, cap / 2.) {
        return Some(LevelHit::Mute);
    }
    let track = RectF {
        x: r.x + cap + MUTE_GAP,
        w: (r.w - cap - MUTE_GAP).max(0.),
        ..r
    };
    track
        .contains_rounded(pos, r.h / 2.)
        .then(|| LevelHit::Volume(shade_volume_value(w, h, pos.x as f32)))
}

struct Level<'a> {
    glyph: &'a str,
    absent: &'a str,
    loading: bool,
    percent: Option<u16>,
    value: f32,
    alternate: bool,
    muted: bool,
    error: bool,
}

// A rail has a round outer cap and a much tighter radius next to the handle.
// Drawing the halves separately leaves real space for the handle at both ends.
const THUMB_CLEARANCE: f32 = 9.;
fn track_segment(s: &mut Surface, r: RectF, left: bool, color: Color) {
    if r.w <= 0. || r.h <= 0. {
        return;
    }
    let outer = (r.h / 2.).min(r.w * 0.8);
    let inner = 5f32.min(r.w - outer).min(r.h / 2.);
    let (a, b) = if left { (outer, inner) } else { (inner, outer) };
    let (x, y, right, bottom) = (r.x, r.y, r.right(), r.bottom());
    // Quarter-circle control points, matching round_rect_path.
    let inset = 1. - 0.552_284_8;
    let (i, j) = (a * inset, b * inset);
    let mut path = PathBuilder::new();
    path.move_to(x + a, y);
    path.line_to(right - b, y);
    path.cubic_to(right - j, y, right, y + j, right, y + b);
    path.line_to(right, bottom - b);
    path.cubic_to(right, bottom - j, right - j, bottom, right - b, bottom);
    path.line_to(x + a, bottom);
    path.cubic_to(x + i, bottom, x, bottom - i, x, bottom - a);
    path.line_to(x, y + a);
    path.cubic_to(x, y + i, x + i, y, x + a, y);
    path.close();
    if let Some(path) = path.finish() {
        s.fill_path(&path, color);
    }
}

impl Level<'_> {
    fn paint(&self, s: &mut Surface, fonts: &mut Fonts, t: &Theme, r: RectF) {
        let cy = r.y + r.h / 2.;
        let cap = r.h.min(r.w / 3.);
        let cx = r.x + cap / 2.;
        let track_x = if self.alternate {
            r.x + cap + MUTE_GAP
        } else {
            r.x
        };
        let Some(percent) = self.percent else {
            // An unavailable device has no thumb, track endpoint or implied
            // value. This row still explains why dragging has no effect.
            s.fill_round_rect(
                track_x,
                r.y,
                r.right() - track_x,
                r.h,
                r.h / 2.,
                t.surface_container_high,
            );
            if self.alternate {
                s.circle(cx, cy, cap / 2., t.surface_container_high);
            }
            fonts.draw_icon_centered(s, cx, cy, self.glyph, 26., t.on_surface_variant);
            let inset = if self.alternate {
                track_x + 18.
            } else {
                r.x + cap
            };
            let style = if r.w < 300. {
                material::label()
            } else {
                material::body()
            };
            let width = r.right() - inset;
            let badge = width > 250.;
            let label = fit_text(
                fonts,
                style,
                self.absent,
                (width - if badge { 58. } else { 16. }).max(1.),
            );
            fonts.draw_text_role(
                s,
                inset,
                cy - style.line_height / 2.,
                style,
                &label,
                t.on_surface_variant,
            );
            if badge {
                fonts.draw_icon_centered(
                    s,
                    r.right() - cap / 2.,
                    cy,
                    if self.error {
                        "error_outline"
                    } else if self.loading {
                        "hourglass_empty"
                    } else {
                        "block"
                    },
                    20.,
                    if self.error {
                        t.error
                    } else {
                        t.on_surface_variant
                    },
                );
            }
            return;
        };

        let (active, icon_ink, track, track_ink) = if self.muted {
            (
                t.on_surface_variant,
                t.on_surface_variant,
                t.surface_container_highest,
                t.on_surface,
            )
        } else if self.alternate {
            (
                t.tertiary,
                t.on_tertiary,
                Theme::mix(t.surface_container_highest, t.tertiary, 0.11),
                t.on_surface,
            )
        } else {
            (
                t.primary,
                t.on_primary,
                Theme::mix(t.surface_container_highest, t.primary, 0.11),
                t.on_surface,
            )
        };
        let (start, range) = rail(r);
        let from = r.x + start;
        let thumb = from + range * self.value.clamp(0., 1.);
        let left = if self.alternate {
            from - THUMB_CLEARANCE
        } else {
            track_x
        };
        let right = thumb + THUMB_CLEARANCE;
        track_segment(
            s,
            RectF {
                x: left,
                w: thumb - THUMB_CLEARANCE - left,
                ..r
            },
            true,
            active,
        );
        track_segment(
            s,
            RectF {
                x: right,
                w: r.right() - right,
                ..r
            },
            false,
            track,
        );
        // Keep the visual handle on the exact value sampled by level().
        let half = (r.h / 2. - 2.).min(28.);
        s.fill_round_rect(thumb - 3., cy - half, 6., half * 2., 3., active);
        if self.alternate {
            s.circle(cx, cy, cap / 2., if self.muted { track } else { active });
        }
        fonts.draw_icon_centered(s, cx, cy, self.glyph, 26., icon_ink);
        if self.error {
            fonts.draw_icon_centered(s, r.right() - 34., cy, "error_outline", 21., t.error);
        } else if r.w > 205. {
            let style = TextStyle::title_medium();
            let text = format!("{percent}%");
            let label = fit_text(fonts, style, &text, (r.right() - right - 14.).min(56.));
            fonts.draw_text_centered(s, (r.right() - 35., cy), style, &label, track_ink);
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
                glyph: "brightness_7",
                loading: false,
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
                loading: self.sound.loading,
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

fn luminance(c: Color) -> f32 {
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.red()) + 0.7152 * linear(c.green()) + 0.0722 * linear(c.blue())
}

fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Interpolating two opposite inks can make labels disappear halfway
/// through a toggle. Prefer a legible endpoint, reserving pure black or
/// white for the narrow band where neither role has enough contrast.
fn tile_ink(bg: f32, off: Color, on: Color) -> Color {
    let a = contrast(bg, luminance(off));
    let b = contrast(bg, luminance(on));
    if a.max(b) >= 4.5 {
        if a >= b {
            off
        } else {
            on
        }
    } else if contrast(bg, 0.) > contrast(bg, 1.) {
        Color::BLACK
    } else {
        Color::WHITE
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
        let style = TextStyle {
            kind: crate::graphics::text::FontKind::Bold,
            ..TextStyle::headline_small()
        };
        fonts.draw_text_role(
            s,
            28.,
            44. - style.line_height / 2.,
            style,
            title,
            Color::WHITE,
        );
        let x = fonts.text_width_styled(style, title) + 42.;
        let count = self
            .notifications
            .items
            .iter()
            .map(|n| if n.collapsed { n.group_size.max(1) } else { 1 })
            .sum::<usize>();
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
            fonts.draw_icon_centered(s, r.w - 46., 44., "notifications_paused", 25., Color::WHITE);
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
        let pencil = root && edit_tiles_button(r, split).is_some();
        let buttons = if root && split { 2 } else { 3 } + usize::from(pencil);
        let available = (shade_header_button(r, buttons - 1).x - pad - 36.).max(1.);
        let title = if self.appearance_page && available < 160. {
            ui("Style", "Стиль")
        } else if self.appearance_page {
            ui("Wallpaper & style", "Обои и стиль")
        } else if self.notifications_open {
            ui("Notifications", "Уведомления")
        } else {
            match self.connection_page {
                Some(QuickAction::Wifi) => "Wi-Fi",
                Some(QuickAction::Bluetooth) => "Bluetooth",
                Some(QuickAction::Sound) if available < 160. => ui("Audio", "Звук"),
                Some(QuickAction::Sound) => ui("Audio output", "Аудиовыход"),
                _ => self.clock.as_str(),
            }
        };
        let style = if root && available >= 148. {
            TextStyle {
                size: d.shade.clock_size,
                line_height: d.shade.clock_line_height,
                tracking: -0.035 * d.shade.clock_size,
                kind: crate::graphics::text::FontKind::Clock,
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
            let caption = TextStyle {
                size: 16.,
                line_height: 21.,
                ..material::label()
            };
            let text = fit_text(
                fonts,
                caption,
                &text,
                rect.w - 56. - if retry { 96. } else { 0. },
            );
            fonts.draw_text_role(s, x, pad + 70., caption, &text, ink);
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
                _ if pencil && i == buttons - 1 => {
                    ("edit", t.surface_container_highest, t.on_surface)
                }
                _ if root => ("notifications", t.surface_container_highest, t.on_surface),
                _ => ("arrow_back", t.surface_container_highest, t.on_surface),
            };
            let (cx, cy) = (b.x + b.w / 2., b.y + b.h / 2.);
            s.circle(cx, cy, (b.w / 2. - 4.).max(1.), bg);
            fonts.draw_icon_centered(s, cx, cy, glyph, 24f32.min(b.w * 0.52), fg);
            if i == 2 && root && !split && !self.notifications.items.is_empty() {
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
        let pending = match action {
            Some(Wifi) => self.system_status.wifi.busy,
            Some(Bluetooth) => self.system_status.bluetooth.busy,
            Some(Sound) => self.sound.pending.is_some() || self.sound.loading,
            _ => false,
        };
        let failed = action == Some(Sound) && self.sound.error.is_some();
        let glyph = if pending {
            "hourglass_empty"
        } else if failed {
            "error_outline"
        } else {
            glyph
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
            Some(Sound) if pending => ui("Updating…", "Обновление…"),
            Some(Sound) if failed => ui("Check audio", "Проверьте звук"),
            Some(Sound) => match current {
                Some(out) if !out.description.trim().is_empty() => &out.description,
                Some(out) => &out.name,
                None => ui("No device", "Нет устройства"),
            },
            None => ui("Color palette", "Палитра цветов"),
            _ if disabled => ui("Unavailable", "Недоступно"),
            Some(Quiet) if self.notifications.quiet => ui("On", "Вкл."),
            Some(ReduceMotion) if self.reduce_motion => ui("On", "Вкл."),
            Some(NightLight) if self.night_light_on => ui("On", "Вкл."),
            Some(DarkMode) if t.is_dark => ui("On", "Вкл."),
            _ => ui("Off", "Выкл."),
        };
        let amount = if disabled { 0. } else { enabled };
        let (accent, accent_on) = match action {
            Some(NightLight | Quiet) => (t.tertiary, t.on_tertiary),
            _ => (t.primary, t.on_primary),
        };
        let bg = Theme::mix(t.surface_container_high, accent, amount);
        let (on, sub) = if disabled {
            (t.on_surface_variant, t.on_surface_variant)
        } else if amount <= 0. {
            (t.on_surface, t.on_surface_variant)
        } else if amount >= 1. {
            (accent_on, accent_on)
        } else {
            let l = luminance(bg);
            (
                tile_ink(l, t.on_surface, accent_on),
                tile_ink(l, t.on_surface_variant, accent_on),
            )
        };
        let tool = action.is_none_or(|a| config::design().android.compact_tiles.contains(&a));
        let face = if tool { tool_rect(r) } else { r };
        let w = face.w * scale;
        let h = face.h * scale;
        let x = face.x + (face.w - w) / 2.;
        let y = face.y + (face.h - h) / 2.;
        let cy = y + h / 2.;
        // The same spring drives shape, color and the icon. Reversing the
        // toggle while the radio is updating preserves the current pose.
        // The press seals the corners a little before the checked-state
        // spring takes over. Releasing early reuses the same scale spring.
        let squeeze = (1. - scale).max(0.);
        let radius = h.min(w) * (0.50 - amount * 0.27 - squeeze).max(0.12);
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
            let size = (face.w * 0.43).min(36.) * scale * (1. + 0.08 * amount);
            fonts.draw_icon_centered(s, x + w / 2., cy, glyph, size, ink);
            // A compact tile has just one line. Keep its name visible, with
            // an availability badge instead of replacing it by a generic label.
            if disabled && face.w >= 40. {
                let bx = x + w * 0.78;
                let by = y + h * 0.78;
                s.circle(bx, by, 11., t.surface_container_low);
                fonts.draw_icon_centered(s, bx, by, "block", 18., t.on_surface_variant);
            }
            let (style, text) = tool_label(fonts, action, label, r.w - 2.);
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
            let tx = x + if narrow { 51. } else { 82. } * scale;
            let radio = matches!(action, Some(Wifi | Bluetooth));
            if radio && !narrow {
                s.circle(
                    cx,
                    cy,
                    (h * 0.40).min(28. * scale),
                    Theme::with_alpha(on, 0.12),
                );
            }
            fonts.draw_icon_centered(s, cx, cy, glyph, if narrow { 24. } else { 32. } * scale, on);
            let title = if narrow {
                TextStyle::title_medium()
            } else {
                TextStyle {
                    kind: crate::graphics::text::FontKind::Bold,
                    tracking: -0.15,
                    ..material::title()
                }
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
                        cy - 20.,
                        40.,
                        40.,
                        20.,
                        Theme::with_alpha(on, 0.14),
                    );
                }
                fonts.draw_icon_centered(s, arrow, cy, "chevron_right", 24., on);
            }
        }
        let tile = action.map_or(ShadeTile::Style, ShadeTile::Control);
        let on = if action.is_none() {
            t.on_tertiary_container
        } else {
            on
        };
        if self.focus_tile == Some(tile) && w > 6. && h > 6. {
            s.stroke_round_rect(
                x + 3.,
                y + 3.,
                w - 6.,
                h - 6.,
                (radius - 3.).max(0.),
                3.,
                on,
            );
        }
        if self.hover_tile == Some(tile)
            && (key.is_none() || self.press_tile != action)
            && !disabled
        {
            s.fill_round_rect(
                x,
                y,
                w,
                h,
                radius,
                t.state_layer(on, config::design().state.hover),
            );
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
    fn android_shade_sliders_keep_gaps_and_header_free() {
        if !config::android_test() {
            return;
        }
        let mut d = (*config::design()).clone();
        d.shade.brightness_height = 30.;
        d.shade.brightness_y = 32.;
        d.shade.header_height = 80.;
        config::install_design(d);
        for (w, h) in [(320., 640.), (720., 420.), (1920., 1080.)] {
            let panel = quick_settings_rect(w, h);
            let r = shade_brightness_rect(w, h);
            let v = volume_rect(w, h);
            assert!(r.y >= panel.y + 96. && r.h >= 40.);
            assert!(v.bottom() <= panel.y + quick_tiles_top());
            assert!(shade_brightness_hit(w, h, (r.x.into(), r.y.into()).into()).is_none());
            let hit =
                |x: f32| shade_volume_hit(w, h, ((v.x + x) as f64, (v.y + v.h / 2.) as f64).into());
            assert_eq!(hit(v.h / 2.), Some(LevelHit::Mute));
            assert_eq!(hit(v.h + MUTE_GAP / 2.), None);
            assert_eq!(hit(v.h + MUTE_GAP + 1.), Some(LevelHit::Volume(0)));
            assert_eq!(hit(v.w - 1.), Some(LevelHit::Volume(100)));
        }
    }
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
            if dx.abs() < panel.w {
                let (crop, opacity) = frame
                    .pieces
                    .iter()
                    .find(|(layer, _)| {
                        layer.loc.x as f32 == panel.x + dx
                            && layer.source.is_some_and(|r| r.w == panel.w)
                    })
                    .unwrap();
                assert!(*opacity < 1. && *opacity > 0.);
                assert!(crop.rounded.is_none());
                assert_eq!(crop.source.unwrap().x, 0.);
            }
        }
    }

    #[test]
    fn android_shade_press_only_invalidates_the_affected_tile() {
        if !config::android_test() {
            return;
        }
        let spec = ThemeSpec::default();
        let mut shell = Shell::new_pending_icons(vec![], spec);
        let mut fonts = Fonts::load().unwrap();
        shell.set_reduce_motion(true);
        shell.set_quick_settings_open(true);
        shell.set_reduce_motion(false);
        // Isolate the press from the Reduce Motion switch transitioning off.
        shell.switches[quick_action_index(QuickAction::ReduceMotion)].finish();
        let mut paint = |s: &mut Shell| {
            let frame = s.render_quick_settings(
                &spec.light(),
                &mut fonts,
                1920.,
                1080.,
                1.,
                0.6,
                spec.variant,
                None,
            );
            let keys = s
                .desktop_tiles
                .each_ref()
                .map(|tile| tile.as_ref().map(|(key, _)| *key));
            let cache = s.qs_layer.as_ref().unwrap().surface.pixmap.data().as_ptr();
            (keys, cache, frame)
        };
        let (before, panel, _) = paint(&mut shell);
        let i = quick_action_index(QuickAction::Wifi);
        shell.press_tile = Some(QuickAction::Wifi);
        shell.press_begin(PressKey::Tile(i), (120., 50.), 200., 0.92);
        for _ in 0..4 {
            shell.tick(1. / 144.);
            let (after, same, frame) = paint(&mut shell);
            assert_eq!(panel, same);
            for (j, key) in before.iter().enumerate() {
                assert_eq!(*key == after[j], i != j);
            }
            let tile = quick_setting_tile_rect(1920., 1080., QuickAction::Wifi).unwrap();
            assert!(frame
                .pieces
                .iter()
                .any(|(l, _)| (l.loc.x as f32 - tile.x).abs() < 0.01
                    && (l.loc.y as f32 - tile.y).abs() < 0.01
                    && l.source.is_some_and(|r| r.w == tile.w && r.h == tile.h)));
        }
    }

    #[test]
    fn android_shade_tracks_leave_a_gap_at_the_actual_thumb_and_no_phantom_volume() {
        if !config::android_test() {
            return;
        }
        let mut fonts = Fonts::load().unwrap();
        let spec = ThemeSpec::default();
        for t in [spec.light(), spec.dark()] {
            for w in [272., 672.] {
                let r = RectF {
                    x: 0.,
                    y: 0.,
                    w,
                    h: 58.,
                };
                for percent in [0u16, 1, 14, 43, 78, 99, 100] {
                    let value = percent as f32 / 100.;
                    let mut s = Surface::new(w as u32, r.h as u32);
                    Level {
                        glyph: "volume_up",
                        absent: "",
                        loading: false,
                        percent: Some(percent),
                        value,
                        alternate: true,
                        muted: false,
                        error: false,
                    }
                    .paint(&mut s, &mut fonts, &t, r);
                    let (start, range) = rail(r);
                    let thumb = start + value * range;
                    assert!((level(r, thumb) - value).abs() < 0.0001);
                    let alpha = |x: f32| s.pixmap.pixel(x as u32, 29).unwrap().alpha();
                    assert_eq!(alpha(thumb), 255);
                    assert_eq!(alpha(thumb - 6.), 0);
                    assert_eq!(alpha(thumb + 6.), 0);
                    if percent == 0 {
                        assert!((66..thumb as u32 - 3).all(|x| alpha(x as f32) == 0));
                    }
                }
            }
        }
    }

    #[test]
    fn android_shade_compact_controls_keep_native_pixels_and_shared_hits() {
        if !config::android_test() {
            return;
        }
        let mut d = (*config::design()).clone();
        for columns in 1..=3 {
            d.android.tile_columns = columns;
            config::install_design(d.clone());
            for (w, h) in [
                (320., 640.),
                (717., 411.),
                (913., 640.),
                (1366., 768.),
                (1920., 1080.),
            ] {
                let panel = quick_settings_rect(w, h);
                for bounds in [panel, notification_panel(w, h)] {
                    assert!([bounds.x, bounds.y, bounds.w, bounds.h]
                        .iter()
                        .all(|v| v.fract() == 0.));
                    assert!(bounds.right() <= w && bounds.bottom() <= h);
                }
                let mut slots = vec![];
                for &action in &d.android.tiles {
                    let r = quick_setting_tile(panel, action).unwrap();
                    assert!([r.x, r.y, r.w, r.h].iter().all(|v| v.fract() == 0.));
                    assert!(r.x >= panel.x && r.right() <= panel.right() && r.h > 0. && r.w > 0.);
                    let center = ((r.x + r.w / 2.) as f64, (r.y + r.h / 2.) as f64).into();
                    assert_eq!(quick_settings_hit(w, h, center), Some(action));
                    slots.push(r);
                }
                slots.push(shade_style_button(panel));
                for (i, a) in slots.iter().enumerate() {
                    for b in &slots[..i] {
                        assert!(
                            a.x >= b.right()
                                || b.x >= a.right()
                                || a.y >= b.bottom()
                                || b.y >= a.bottom()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn android_shade_ink_stays_legible_during_light_and_dark_tile_reversals() {
        if !config::android_test() {
            return;
        }
        for variant in VARIANTS {
            let spec = ThemeSpec {
                variant,
                ..Default::default()
            };
            for t in [spec.light(), spec.dark()] {
                for (accent, ink) in [(t.primary, t.on_primary), (t.tertiary, t.on_tertiary)] {
                    for i in 1..100 {
                        let bg = luminance(Theme::mix(
                            t.surface_container_high,
                            accent,
                            i as f32 / 100.,
                        ));
                        for neutral in [t.on_surface, t.on_surface_variant] {
                            let actual = tile_ink(bg, neutral, ink);
                            assert!(contrast(bg, luminance(actual)) >= 4.5);
                        }
                    }
                }
            }
        }
    }
}
