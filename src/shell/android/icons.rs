//! A common adaptive container for installed icons and category artwork.
//! Preserve the logo and alpha channel of a real application, including SVGs.
use super::*;
use tiny_skia::{FillRule, GradientStop, LinearGradient, Paint, SpreadMode};

use super::color as ink;

fn fallback_icon(key: &str) -> &'static str {
    match key.to_ascii_lowercase().as_str() {
        "telegram" | "telegram-desktop" | "org.telegram.desktop" => "send",
        "discord" | "com.discordapp.discord" => "forum",
        _ => config::icon_for_key(key),
    }
}

fn fallback_tones(icon: &str, key: &str) -> (u32, u32) {
    match icon {
        "public" => (0x4bdddb, 0x2457eb),
        "folder" => (0xffda58, 0xff9632),
        "terminal" => (0x3c4b65, 0x101a2d),
        "code" => (0x57b8ff, 0x394ee3),
        "music_note" => (0xff8c71, 0xe52376),
        "photo" => (0xfffbef, 0xfcf1ff),
        "settings" => (0x9caec6, 0x455b7a),
        "schedule" => (0x4ca3fa, 0x363bbe),
        "description" | "edit" => (0xffd64b, 0xf48422),
        "calculate" => (0x53cfb3, 0x127481),
        "mail" => (0x63b0ff, 0x3048cd),
        "calendar_month" => (0xf9fcff, 0xd5e9ff),
        "movie" | "mic" => (0xff8699, 0xc5244d),
        "person" | "chat" | "send" | "forum" => (0x76cdff, 0x1862ed),
        "photo_camera" => (0x726681, 0x1d1b32),
        "download" | "map" => (0x7ad696, 0x008878),
        "palette" => (0xec8de0, 0x7842cf),
        _ => {
            let colors = [
                (0x8c94ff, 0x5545be),
                (0x6ab7e5, 0x1a69bf),
                (0x5bc3ba, 0x077764),
                (0xed9b70, 0xb5395e),
                (0xdb84d8, 0x86329b),
            ];
            colors[(KeyHash::default().str(key).finish() % colors.len() as u64) as usize]
        }
    }
}

/// Only the plate changes silhouette. Installed artwork keeps its aspect
/// ratio and its own alpha, even if the application has no symbolic variant.
fn plate(shape: &str, x: f32, y: f32, r: f32) -> Path {
    match shape {
        "circle" => PathBuilder::from_circle(x, y, r).unwrap(),
        "rounded_square" => round_rect_path(x - r, y - r, 2. * r, 2. * r, r * 0.44),
        _ => {
            let mut p = PathBuilder::new();
            let c = r * 0.84;
            p.move_to(x, y - r);
            p.cubic_to(x + c, y - r, x + r, y - c, x + r, y);
            p.cubic_to(x + r, y + c, x + c, y + r, x, y + r);
            p.cubic_to(x - c, y + r, x - r, y + c, x - r, y);
            p.cubic_to(x - r, y - c, x - c, y - r, x, y - r);
            p.close();
            p.finish().unwrap()
        }
    }
}

impl Shell {
    pub(in crate::shell) fn status_symbol(
        &self,
        s: &mut Surface,
        fonts: &mut Fonts,
        key: &str,
        center: (f32, f32),
        side: f32,
        ink: Color,
    ) {
        if self
            .app_icons
            .symbolic(key)
            .or_else(|| self.app_icons.get(key))
            .is_some_and(|image| artwork::draw_symbol(s, image, center, side * 0.88, ink))
        {
            return;
        }
        let glyph = match fallback_icon(key) {
            "apps" => "notifications",
            other => other,
        };
        fonts.draw_icon_centered(s, center.0, center.1, glyph, side, ink);
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::shell) fn adaptive_icon(
        &self,
        s: &mut Surface,
        fonts: &mut Fonts,
        t: &Theme,
        key: &str,
        center: (f32, f32),
        diameter: f32,
    ) {
        self.draw_adaptive(s, fonts, t, key, center, diameter, false);
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::shell) fn draw_adaptive(
        &self,
        s: &mut Surface,
        fonts: &mut Fonts,
        t: &Theme,
        key: &str,
        center: (f32, f32),
        diameter: f32,
        home: bool,
    ) {
        let (x, y) = center;
        let r = 0.5 * diameter;
        if r < 0.5 {
            return;
        }
        let icon = fallback_icon(key);
        let design = config::design();
        let tones = (home && design.apps.themed_icons).then_some(if t.is_dark {
            (t.on_primary, t.primary)
        } else {
            (t.primary_fixed, t.on_primary_fixed_variant)
        });
        let path = plate(&design.apps.icon_shape, x, y, r);
        if tones.is_some()
            && self
                .app_icons
                .symbolic(key)
                .is_some_and(|image| artwork::draw(s, image, &path, center, diameter, tones))
        {
            return;
        }
        if self
            .app_icons
            .get(key)
            .is_some_and(|image| artwork::draw(s, image, &path, center, diameter, tones))
        {
            return;
        }
        if let Some((plate, ink)) = tones {
            s.fill_path(&path, plate);
            fonts.draw_icon_centered(s, x, y, icon, r * 1.14, ink);
            return;
        }
        let (top, base) = fallback_tones(icon, key);
        let shader = LinearGradient::new(
            tiny_skia::Point::from_xy(x - r * 0.5, y - r),
            tiny_skia::Point::from_xy(x + r * 0.45, y + r),
            vec![
                GradientStop::new(0., ink(top)),
                GradientStop::new(1., ink(base)),
            ],
            SpreadMode::Pad,
            SkTransform::identity(),
        )
        .unwrap();
        s.pixmap.fill_path(
            &path,
            &Paint {
                shader,
                anti_alias: true,
                ..Default::default()
            },
            FillRule::Winding,
            SkTransform::identity(),
            None,
        );
        let white = Color::WHITE;
        let rect = |s: &mut Surface, dx: f32, dy: f32, w: f32, h: f32, radius: f32, c: Color| {
            s.fill_round_rect(x + r * dx, y + r * dy, r * w, r * h, r * radius, c)
        };
        match icon {
            "photo" => {
                for (i, c) in [
                    0xf36158, 0xf69a33, 0xf9bf2f, 0x4bb673, 0x28b7ce, 0x417bf4, 0x8d66dc, 0xd64b9d,
                ]
                .into_iter()
                .enumerate()
                {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    s.circle(
                        x + r * a.cos() * 0.43,
                        y + r * a.sin() * 0.43,
                        r * 0.245,
                        ink(c),
                    );
                }
                s.circle(x, y, r * 0.24, white);
            }
            "folder" => {
                rect(s, -0.62, -0.49, 0.65, 0.46, 0.12, ink(0xb46719));
                rect(s, -0.62, -0.345, 1.24, 0.8, 0.13, ink(0xd67b22));
                rect(s, -0.53, -0.25, 1.06, 0.49, 0.06, ink(0xffe6a7));
                rect(s, -0.62, -0.12, 1.24, 0.62, 0.12, white);
            }
            "terminal" => {
                let mut p = PathBuilder::new();
                p.move_to(x - 0.48 * r, y - 0.34 * r);
                p.line_to(x - 0.125 * r, y);
                p.line_to(x - 0.48 * r, y + 0.34 * r);
                s.stroke_path(&p.finish().unwrap(), 0.14 * r, ink(0x80f6d2));
                rect(s, 0., 0.265, 0.53, 0.125, 0.05, white);
            }
            "schedule" => {
                let (hour, minute) = self.clock_turns();
                s.circle(x, y, r * 0.76, white);
                for (turn, len, weight, c) in [
                    (hour, 0.38, 0.135, ink(0x243b62)),
                    (minute, 0.59, 0.093, ink(0x3274eb)),
                ] {
                    let (u, v) = (turn * std::f32::consts::TAU).sin_cos();
                    let (ex, ey) = (x + r * len * u, y - r * len * v);
                    let mut p = PathBuilder::new();
                    p.move_to(x, y);
                    p.line_to(ex, ey);
                    s.stroke_path(&p.finish().unwrap(), r * weight, c);
                    s.circle(ex, ey, r * weight * 0.5, c);
                }
                s.circle(x, y, r * 0.104, ink(0xff8167));
            }
            "calendar_month" => {
                rect(s, -0.57, -0.55, 1.14, 1.15, 0.16, white);
                rect(s, -0.57, -0.55, 1.14, 0.36, 0.1, ink(0xef5350));
                rect(s, -0.57, -0.32, 1.14, 0.13, 0., ink(0xef5350));
                for dx in [-0.31, 0.31] {
                    rect(s, dx - 0.049, -0.64, 0.098, 0.26, 0.046, ink(0x304968));
                }
                fonts.draw_text_centered(
                    s,
                    (x, y + r * 0.19),
                    TextStyle {
                        size: r * 0.76,
                        line_height: r,
                        ..TextStyle::title_medium()
                    },
                    &self.calendar.now.day.to_string(),
                    ink(0x243b62),
                );
            }
            "description" => {
                rect(s, -0.51, -0.59, 1.02, 1.19, 0.12, white);
                for i in 0..4 {
                    rect(
                        s,
                        -0.34,
                        -0.325 + 0.2 * i as f32,
                        if i == 3 { 0.42 } else { 0.68 },
                        0.075,
                        0.036,
                        ink(if i == 0 { 0xe77725 } else { 0x8393ae }),
                    );
                }
            }
            "mail" => {
                rect(s, -0.62, -0.43, 1.24, 0.86, 0.12, white);
                let mut p = PathBuilder::new();
                p.move_to(x - r * 0.61, y - r * 0.28);
                p.line_to(x, y + r * 0.12);
                p.line_to(x + r * 0.61, y - r * 0.28);
                s.stroke_path(&p.finish().unwrap(), 0.098 * r, ink(0x7197f1));
            }
            "public" => {
                s.circle(x, y, r * 0.60, white);
                let mut p = PathBuilder::new();
                for (i, (dx, dy)) in [(0.51, -0.49), (0.14, 0.12), (-0.49, 0.5), (-0.135, -0.13)]
                    .into_iter()
                    .enumerate()
                {
                    if i == 0 {
                        p.move_to(x + r * dx, y + r * dy);
                    } else {
                        p.line_to(x + r * dx, y + r * dy);
                    }
                }
                p.close();
                s.fill_path(&p.finish().unwrap(), ink(0x165ca7));
                s.circle(x, y, r * 0.075, white);
            }
            "settings" => {
                fonts.draw_icon_centered(s, x, y, icon, 1.38 * r, white);
                s.circle(x, y, 0.24 * r, ink(0x254872));
                s.circle(x, y, 0.14 * r, ink(0xa6ecff));
            }
            _ => fonts.draw_icon_centered(s, x, y, icon, 1.26 * r, white),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn messenger_fallbacks_are_distinct_without_changing_app_roles() {
        assert_eq!(fallback_icon("org.telegram.desktop"), "send");
        assert_eq!(fallback_icon("discord"), "forum");
        assert_eq!(config::icon_for_key("org.telegram.desktop"), "chat");
        assert_eq!(config::icon_for_key("discord"), "chat");
    }
}
