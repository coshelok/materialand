//! A focus dial with direct duration and playback controls.
use super::*;
use std::f32::consts::TAU;

pub(super) const WIDTH: f32 = 392.;

fn buttons(timer: &FocusTimer) -> [(FocusAction, RectF, f32); 5] {
    use FocusAction::*;
    let preset = |i: usize| {
        let n = FocusTimer::PRESETS[i];
        let r = RectF {
            x: 196. + i as f32 * 60.,
            y: 51.,
            w: 54.,
            h: 46.,
        };
        (Preset(n), r, if n == timer.minutes() { 14. } else { 23. })
    };
    [
        preset(0),
        preset(1),
        preset(2),
        (
            Toggle,
            RectF {
                x: 196.,
                y: 116.,
                w: 104.,
                h: 62.,
            },
            if timer.running() { 20. } else { 31. },
        ),
        (
            Reset,
            RectF {
                x: 308.,
                y: 116.,
                w: 62.,
                h: 62.,
            },
            31.,
        ),
    ]
}

fn enabled(timer: &FocusTimer, action: FocusAction) -> bool {
    match action {
        FocusAction::Toggle => true,
        FocusAction::Reset => timer.engaged() || timer.finished(),
        FocusAction::Preset(_) => !timer.running(),
    }
}

pub(super) fn hit(timer: &FocusTimer, p: Point<f64, Logical>) -> Option<FocusAction> {
    buttons(timer).into_iter().find_map(|(action, r, radius)| {
        (enabled(timer, action) && r.contains_rounded(p, radius)).then_some(action)
    })
}

fn ring(s: &mut Surface, t: &Theme, fraction: f32) {
    // Follow the same fluted contour for the track and the live segment.
    let point = |f: f32| {
        let a = TAU * f;
        let r = 76. + 2.8 * (a * 12.).cos();
        (100. + r * a.sin(), 100. - r * a.cos())
    };
    for (end, color) in [
        (1., Theme::with_alpha(t.on_primary_container, 0.13)),
        (fraction, t.primary),
    ] {
        if end <= 0. {
            continue;
        }
        let mut path = PathBuilder::new();
        let (x, y) = point(0.);
        path.move_to(x, y);
        let steps = (end * 360.).ceil() as usize;
        for i in 1..=steps {
            let (x, y) = point(end * i as f32 / steps as f32);
            path.line_to(x, y);
        }
        if let Some(path) = path.finish() {
            s.stroke_path(&path, 9., color);
        }
        s.circle(x, y, 4.5, color);
        let (x, y) = point(end);
        s.circle(x, y, 4.5, color);
    }
    if fraction > 0. && fraction < 1. {
        let (x, y) = point(fraction);
        s.circle(x, y, 9., t.primary);
        s.circle(x, y, 4., t.on_primary);
    }
}

pub(super) fn paint(
    s: &mut Surface,
    fonts: &mut Fonts,
    t: &Theme,
    timer: &FocusTimer,
    pressed: Option<FocusAction>,
) {
    s.fill_round_rect(0., 0., WIDTH, 200., 42., t.primary_container);
    let secs = timer.remaining();
    let ink = t.on_primary_container;
    ring(s, t, secs as f32 / (60 * timer.minutes()) as f32);
    let title = if timer.finished() {
        ui("Done", "Готово")
    } else if timer.engaged() && !timer.running() {
        ui("Paused", "Пауза")
    } else {
        ui("Focus", "Фокус")
    };
    let label = TextStyle::title_medium();
    fonts.draw_text_centered(s, (100., 77.), label, title, ink);
    let digits = TextStyle {
        size: 40.,
        line_height: 48.,
        ..label
    };
    fonts.draw_text_centered(
        s,
        (100., 112.),
        digits,
        &format!("{:02}:{:02}", secs / 60, secs % 60),
        ink,
    );
    fonts.draw_text_centered(s, (283., 32.), label, ui("Minutes", "Минуты"), ink);
    for (action, r, radius) in buttons(timer) {
        let selected = action == FocusAction::Preset(timer.minutes());
        let (bg, fg) = if action == FocusAction::Toggle {
            (t.primary, t.on_primary)
        } else if selected {
            (ink, t.primary_container)
        } else if enabled(timer, action) {
            (Theme::with_alpha(ink, 0.1), ink)
        } else {
            (Theme::with_alpha(ink, 0.05), Theme::with_alpha(ink, 0.44))
        };
        s.fill_round_rect(r.x, r.y, r.w, r.h, radius, bg);
        if pressed == Some(action) {
            s.fill_round_rect(
                r.x,
                r.y,
                r.w,
                r.h,
                radius,
                t.state_layer(fg, config::design().state.pressed),
            );
        }
        let (x, y) = (r.x + r.w / 2., r.y + r.h / 2.);
        match action {
            FocusAction::Preset(n) => fonts.draw_text_centered(
                s,
                (x, y),
                TextStyle {
                    size: 19.,
                    line_height: 26.,
                    ..label
                },
                &n.to_string(),
                fg,
            ),
            FocusAction::Toggle => fonts.draw_icon_centered(
                s,
                x,
                y,
                if timer.running() {
                    "pause"
                } else {
                    "play_arrow"
                },
                36.,
                fg,
            ),
            FocusAction::Reset => fonts.draw_icon_centered(s, x, y, "replay", 28., fg),
        }
    }
}
