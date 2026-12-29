//! Home transport controls use the same local coordinates for paint and input.
use super::*;
use crate::system::media::{Command, Player};

fn controls(p: &Player) -> [(Command, RectF, f32); 3] {
    let button = |x, w| RectF {
        x,
        y: 116.,
        w,
        h: 62.,
    };
    [
        (Command::Previous, button(22., 84.), 31.),
        (
            Command::PlayPause,
            button(114., 132.),
            if p.playing { 20. } else { 31. },
        ),
        (Command::Next, button(254., 84.), 31.),
    ]
}

pub(super) fn hit(p: &Player, pos: Point<f64, Logical>) -> Option<Command> {
    controls(p)
        .into_iter()
        .zip(p.enabled)
        .find_map(|((cmd, r, radius), enabled)| {
            (enabled && r.contains_rounded(pos, radius)).then_some(cmd)
        })
}

// Two reflections across the grooves and a small equalizer on the record label.
fn record(s: &mut Surface, t: &Theme, playing: bool) {
    let (x, y) = (62., 62.);
    s.circle(x, y, 40., t.tertiary);
    for sign in [-1., 1.] {
        let mut glint = PathBuilder::new();
        glint.move_to(x, y);
        glint.line_to(x + sign * 12., y - sign * 38.);
        glint.quad_to(
            x + sign * 25.,
            y - sign * 34.,
            x + sign * 32.,
            y - sign * 24.,
        );
        glint.close();
        s.fill_path(
            &glint.finish().unwrap(),
            Theme::with_alpha(t.on_tertiary, 0.22),
        );
    }
    for r in [25., 30., 35.] {
        s.stroke_round_rect(
            x - r,
            y - r,
            2. * r,
            2. * r,
            r,
            1.5,
            Theme::with_alpha(t.on_tertiary, 0.32),
        );
    }
    s.circle(x, y, 20., t.on_tertiary);
    for (i, h) in [7., 16., 24., 12., 8.].into_iter().enumerate() {
        let height = if playing { h } else { 4. };
        s.fill_round_rect(
            x - 14. + i as f32 * 6.,
            y - height / 2.,
            4.,
            height,
            2.,
            t.tertiary,
        );
    }
}

pub(super) fn paint(
    s: &mut Surface,
    fonts: &mut Fonts,
    t: &Theme,
    p: &Player,
    pressed: Option<Command>,
) {
    s.fill_round_rect(0., 0., 360., 200., 42., t.tertiary_container);
    record(s, t, p.playing);
    let ink = t.on_tertiary_container;
    let title = TextStyle {
        size: 24.,
        line_height: 32.,
        ..TextStyle::title_medium()
    };
    let subtitle = if p.failed {
        ui("Command failed", "Ошибка управления")
    } else {
        p.artist.as_str()
    };
    for (text, style, y, color) in [
        (p.title.as_str(), title, 30., ink),
        (
            subtitle,
            material::body(),
            65.,
            Theme::with_alpha(ink, 0.84),
        ),
    ] {
        let label = fit_text(fonts, style, text, 216.);
        fonts.draw_text_role(s, 122., y, style, &label, color);
    }
    for ((cmd, r, radius), enabled) in controls(p).into_iter().zip(p.enabled) {
        let (icon, size) = match cmd {
            Command::Previous => ("skip_previous", 30.),
            Command::Next => ("skip_next", 30.),
            Command::PlayPause => (if p.playing { "pause" } else { "play_arrow" }, 36.),
        };
        let (fill, glyph) = if !enabled {
            (Theme::with_alpha(ink, 0.05), Theme::with_alpha(ink, 0.38))
        } else if cmd == Command::PlayPause {
            (t.tertiary, t.on_tertiary)
        } else {
            (Theme::with_alpha(ink, 0.1), ink)
        };
        s.fill_round_rect(r.x, r.y, r.w, r.h, radius, fill);
        if enabled && pressed == Some(cmd) {
            s.fill_round_rect(
                r.x,
                r.y,
                r.w,
                r.h,
                radius,
                t.state_layer(glyph, config::design().state.pressed),
            );
        }
        fonts.draw_icon_centered(s, r.x + r.w / 2., r.y + r.h / 2., icon, size, glyph);
    }
}
