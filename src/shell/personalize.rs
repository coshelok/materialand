//! The style sheet paints each wallpaper with the desktop's own renderer.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleChoice {
    Bloom,
    Horizon,
    Tonal,
    Analog,
    Digital,
    Timer(bool),
    Player(bool),
    Dark(bool),
}

impl StyleChoice {
    pub fn edits(self) -> config::AppearanceEdits {
        let mut edits = config::AppearanceEdits::default();
        match self {
            Self::Bloom => edits.wallpaper = Some("bloom"),
            Self::Horizon => edits.wallpaper = Some("horizon"),
            Self::Tonal => edits.wallpaper = Some("tonal"),
            Self::Analog => edits.clock = Some("analog"),
            Self::Digital => edits.clock = Some("digital"),
            Self::Timer(show) => edits.show_timer = Some(show),
            Self::Player(show) => edits.show_player = Some(show),
            Self::Dark(dark) => edits.color_mode = Some(if dark { "dark" } else { "light" }),
        }
        edits
    }
    fn label(self) -> &'static str {
        match self {
            Self::Bloom => ui("Bloom", "Цветение"),
            Self::Horizon => ui("Horizon", "Горизонт"),
            Self::Tonal => ui("Tonal", "Тон"),
            Self::Analog => ui("Analog clock", "Со стрелками"),
            Self::Digital => ui("Digital clock", "Цифровые часы"),
            Self::Timer(_) => ui("Focus timer", "Таймер"),
            Self::Player(_) => ui("Media player", "Плеер"),
            Self::Dark(_) => ui("Dark theme", "Тёмная тема"),
        }
    }
}

pub(super) const STYLE_HEIGHT: f32 = 328.;
fn choices(panel: RectF) -> [(StyleChoice, RectF); 7] {
    use StyleChoice::*;
    let d = config::design();
    let pad = d.quick_settings.padding;
    let gap = 12.;
    let width = (panel.w - 2. * pad).max(1.);
    let picture_w = ((width - 2. * gap) / 3.).max(1.);
    let clock_w = ((width - gap) / 2.).max(1.);
    let slot = |i: f32, w: f32, y: f32, h: f32| RectF {
        x: panel.x + pad + i * (w + gap),
        y: panel.y + 96. + y,
        w,
        h,
    };
    [
        (Bloom, slot(0., picture_w, 24., 146.)),
        (Horizon, slot(1., picture_w, 24., 146.)),
        (Tonal, slot(2., picture_w, 24., 146.)),
        (Digital, slot(0., clock_w, 188., 54.)),
        (Analog, slot(1., clock_w, 188., 54.)),
        (Timer(!d.android.show_timer), slot(0., clock_w, 254., 54.)),
        (Player(!d.android.show_player), slot(1., clock_w, 254., 54.)),
    ]
}

pub fn style_hit(rect: RectF, pos: Point<f64, Logical>) -> Option<StyleChoice> {
    if !android_mode() {
        return None;
    }
    choices(rect)
        .into_iter()
        .find_map(|(choice, r)| r.contains(pos).then_some(choice))
}

impl Shell {
    pub(super) fn paint_styles(
        &mut self,
        body: &mut Surface,
        fonts: &mut Fonts,
        t: &Theme,
        rect: RectF,
        pad: f32,
    ) {
        let d = config::design();
        let key = KeyHash::new().u64(t.cache_key()).f32(rect.w).finish();
        if self.style_previews.as_ref().is_none_or(|(k, _)| *k != key) {
            let mut s = Surface::new(rect.w.ceil() as u32, STYLE_HEIGHT as u32);
            fonts.draw_text_role(
                &mut s,
                d.quick_settings.padding,
                0.,
                TextStyle::title_medium(),
                ui("Wallpaper", "Обои"),
                t.on_surface,
            );
            let area = RectF {
                x: 0.,
                y: -96.,
                ..rect
            };
            for (choice, r) in choices(area) {
                let edit = choice.edits();
                let active = edit.wallpaper == Some(d.android.wallpaper.as_str())
                    || edit.clock == Some(d.android.clock.as_str());
                let (bg, ink) = if active {
                    (t.primary, t.on_primary)
                } else {
                    (t.surface_container_high, t.on_surface)
                };
                let center = r.x + r.w / 2.;
                if edit.wallpaper.is_some() {
                    let h = r.h - 32.;
                    let (pw, ph) = (r.w.ceil() as u32, h.ceil() as u32);
                    let image = match choice {
                        StyleChoice::Bloom => android::bloom(t, pw, ph),
                        StyleChoice::Horizon => android::horizon(t, pw, ph),
                        _ => wallpaper::tonal(t, pw, ph),
                    };
                    let radius = if active { 19. } else { 30. };
                    let clip = round_rect_path(r.x, r.y, r.w, h, radius);
                    s.blit(
                        &image,
                        SkTransform::from_translate(r.x, r.y),
                        1.,
                        Some(&clip),
                    );
                    if active {
                        s.stroke_round_rect(
                            r.x - 3.,
                            r.y - 3.,
                            r.w + 6.,
                            h + 6.,
                            radius + 3.,
                            3.,
                            bg,
                        );
                        let (x, y) = (r.right() - 22., r.y + 22.);
                        s.circle(x, y, 15., bg);
                        fonts.draw_icon_centered(&mut s, x, y, "check", 20., ink);
                    }
                    let name = fit_text(fonts, material::label(), choice.label(), r.w);
                    fonts.draw_text_centered(
                        &mut s,
                        (center, r.bottom() - 11.),
                        material::label(),
                        &name,
                        if active { t.primary } else { t.on_surface },
                    );
                } else if let StyleChoice::Timer(enable) | StyleChoice::Player(enable) = choice {
                    let cy = r.y + r.h / 2.;
                    let enabled = !enable;
                    let (bg, ink, track, knob) = if enabled {
                        (
                            t.secondary_container,
                            t.on_secondary_container,
                            t.primary,
                            t.on_primary,
                        )
                    } else {
                        (
                            t.surface_container_high,
                            t.on_surface_variant,
                            t.outline,
                            t.surface,
                        )
                    };
                    s.fill_round_rect(r.x, r.y, r.w, r.h, 18., bg);
                    let icon = if matches!(choice, StyleChoice::Player(_)) {
                        "music_note"
                    } else {
                        "timer"
                    };
                    let inset = if r.w >= 200. {
                        fonts.draw_icon_centered(&mut s, r.x + 27., cy, icon, 23., ink);
                        50.
                    } else {
                        12.
                    };
                    let style = TextStyle::title_medium();
                    let name = fit_text(fonts, style, choice.label(), (r.w - inset - 72.).max(1.));
                    fonts.draw_text_role(
                        &mut s,
                        r.x + inset,
                        cy - style.line_height / 2.,
                        style,
                        &name,
                        ink,
                    );
                    let x = r.right() - 42.;
                    s.fill_round_rect(x - 24., cy - 14., 48., 28., 14., track);
                    s.circle(
                        x + if enabled { 10. } else { -10. },
                        cy,
                        if enabled { 11. } else { 8. },
                        knob,
                    );
                } else {
                    let cy = r.y + r.h / 2.;
                    s.fill_round_rect(r.x, r.y, r.w, r.h, if active { 18. } else { r.h / 2. }, bg);
                    let style = TextStyle::title_medium();
                    let name = fit_text(fonts, style, choice.label(), (r.w - 52.).max(1.));
                    let width = fonts.text_width_styled(style, &name);
                    let icon = if active {
                        "check"
                    } else if choice == StyleChoice::Digital {
                        "access_time"
                    } else {
                        "schedule"
                    };
                    fonts.draw_icon_centered(&mut s, center - width / 2. - 6., cy, icon, 22., ink);
                    fonts.draw_text_centered(&mut s, (center + 14., cy), style, &name, ink);
                }
            }
            self.style_previews = Some((key, s));
        }
        body.blit(
            &self.style_previews.as_ref().unwrap().1,
            SkTransform::from_translate(pad, pad + 96. - self.shade_scroll),
            1.,
            None,
        );
    }
}
