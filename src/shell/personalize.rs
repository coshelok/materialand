//! The style sheet paints each wallpaper with the desktop's own renderer.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleChoice {
    Widgets,
    Bloom,
    Horizon,
    Tonal,
    Analog,
    Digital,
    Timer(bool),
    Player(bool),
    Dark(bool),
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct StyleHit {
    pub choice: StyleChoice,
    pub slot: usize,
    pub rect: RectF,
}

impl StyleChoice {
    pub fn edits(self) -> config::AppearanceEdits {
        let mut edits = config::AppearanceEdits::default();
        match self {
            Self::Widgets => (),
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
            Self::Widgets => ui("Widgets", "Виджеты"),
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

pub(super) type Swatches = [(Color, Color, Color); 9];
pub(super) fn palette(seed: u32, dark: bool) -> Swatches {
    VARIANTS.map(|variant| crate::theme::variant_swatch(ThemeSpec { seed, variant }, dark))
}

// Text, selection, switches and clock changes advance DESIGN_GENERATION.
// The illustrations depend only on their own geometry, colors and artwork.
#[derive(PartialEq)]
struct SampleKey {
    theme: Theme,
    seed: u32,
    size: (u32, u32),
    wallpaper: config::Wallpaper,
}

struct Samples {
    key: SampleKey,
    images: [Surface; 3],
    palette: Swatches,
}

#[derive(Default)]
pub(super) struct StyleImages {
    pending: Option<std::thread::JoinHandle<Samples>>,
    ready: Option<Samples>,
    showing_previous: bool,
    quick: Option<QuickPreviews>,
}

pub(super) struct QuickPreviews {
    pub images: [MemoryRenderBuffer; 3],
    pub size: (u32, u32),
    pub mark: MemoryRenderBuffer,
}

impl StyleImages {
    /// Share the pre-rendered artwork with the launcher long-press menu.
    pub(super) fn quick_previews(&mut self, fonts: &mut Fonts) -> Option<&QuickPreviews> {
        let samples = self.ready.as_ref()?;
        Some(self.quick.get_or_insert_with(|| {
            let mut s = Surface::new(32, 32);
            s.circle(16., 16., 16., samples.key.theme.primary);
            fonts.draw_icon_centered(&mut s, 16., 16., "check", 22., samples.key.theme.on_primary);
            QuickPreviews {
                images: std::array::from_fn(|i| samples.images[i].to_memory_buffer()),
                size: samples.key.size,
                mark: s.to_memory_buffer(),
            }
        }))
    }
}

fn sample_key(t: &Theme, seed: u32, rect: RectF) -> SampleKey {
    let picture = choices(rect)[1].1;
    SampleKey {
        theme: *t,
        seed,
        size: (picture.w.ceil() as u32, (picture.h - 32.).ceil() as u32),
        wallpaper: config::design().wallpaper.clone(),
    }
}

impl Shell {
    /// One bounded job per palette and preview size. It owns no application,
    /// font or GPU state. Never wait for an unfinished job on the input path.
    pub(crate) fn prepare_style_images(&mut self, t: &Theme, w: f32, h: f32) -> bool {
        let visible = self.quick_settings_open && self.appearance_page || self.home_menu_open();
        if !android_mode()
            || !visible && (!self.home_active || self.quick_settings_open || self.launcher_open)
        {
            return false;
        }
        let rect = quick_settings_rect(w, h);
        let stale = self.style_images.showing_previous;
        let key = self.collect_samples(t, rect);
        if self.style_images.pending.is_some()
            || self
                .style_images
                .ready
                .as_ref()
                .is_some_and(|s| s.key == key)
        {
            return visible && (stale || self.style_images.pending.is_some());
        }
        let (pw, ph) = key.size;
        let theme = *t;
        let seed = self.spec.seed;
        self.style_images.pending = std::thread::Builder::new()
            .name("style-previews".into())
            .spawn(move || Samples {
                images: [
                    android::bloom(&theme, pw, ph),
                    android::horizon(&theme, pw, ph),
                    wallpaper::paint_tonal(&key.wallpaper, &theme, pw, ph),
                ],
                key,
                palette: palette(seed, theme.is_dark),
            })
            .ok();
        visible && self.style_images.pending.is_some()
    }

    fn collect_samples(&mut self, t: &Theme, rect: RectF) -> SampleKey {
        let key = sample_key(t, self.spec.seed, rect);
        if self
            .style_images
            .pending
            .as_ref()
            .is_some_and(|job| job.is_finished())
        {
            if let Ok(samples) = self.style_images.pending.take().unwrap().join() {
                if samples.key == key {
                    self.swatches[usize::from(t.is_dark)] = Some((self.spec.seed, samples.palette));
                    self.style_images.quick = None;
                    self.style_images.ready = Some(samples);
                    if std::mem::take(&mut self.style_images.showing_previous) {
                        self.style_previews = None;
                        self.qs_layer.clear();
                    }
                }
            }
        }
        key
    }
}

fn choices(panel: RectF) -> [(StyleChoice, RectF); 8] {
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
        (
            Widgets,
            RectF {
                x: panel.right() - pad - (width * 0.52).min(144.),
                ..slot(0., (width * 0.52).min(144.), 0., 29.)
            },
        ),
        (Bloom, slot(0., picture_w, 34., 136.)),
        (Horizon, slot(1., picture_w, 34., 136.)),
        (Tonal, slot(2., picture_w, 34., 136.)),
        (Digital, slot(0., clock_w, 188., 54.)),
        (Analog, slot(1., clock_w, 188., 54.)),
        (Timer(!d.android.show_timer), slot(0., clock_w, 254., 54.)),
        (Player(!d.android.show_player), slot(1., clock_w, 254., 54.)),
    ]
}

fn arrangement(panel: RectF) -> RectF {
    let pad = config::design().quick_settings.padding;
    RectF {
        x: panel.x + pad,
        y: panel.y + 96. + 188.,
        w: (panel.w - 2. * pad).max(1.),
        h: 120.,
    }
}

impl Shell {
    /// Scale only the touched control from the cached sheet. The label under
    /// each wallpaper stays still. Scroll and header clipping match the body.
    pub(super) fn append_style_feedback(
        &self,
        frame: &mut OverlayFrame,
        t: &Theme,
        panel: RectF,
        scroll: f32,
    ) {
        let Some(sheet) = self.qs_layer.as_ref() else {
            return;
        };
        for (&key, press) in &self.press {
            let (slot, border, radius) = match key {
                PressKey::Chip(i) => {
                    let r = palette_chip_rect_in(panel, i);
                    (r, 0., r.h * 0.5)
                }
                PressKey::Style(8) => (arrangement(panel), 0., 28.),
                PressKey::Style(i) => {
                    let (choice, mut r) = choices(panel)[i];
                    if let Some(name) = choice.edits().wallpaper {
                        r.h -= 32.;
                        let selected = name == config::design().android.wallpaper;
                        (r, 5., if selected { 19. } else { 30. })
                    } else {
                        (r, 0., r.h.min(36.) * 0.5)
                    }
                }
                _ => continue,
            };
            let pad = config::design().shadow.padding;
            let source = RectF {
                x: (slot.x - panel.x + pad - border).round(),
                y: (slot.y - panel.y + pad - border).round(),
                w: slot.w.round() + 2. * border,
                h: slot.h.round() + 2. * border,
            };
            let left = (slot.x - border).round();
            let top = (slot.y - scroll - border).round();
            let header = panel.y + controls_header(panel, true);
            let mut append = |buffer, r: RectF, scale: f32| {
                let w = (source.w * scale).round();
                let h = (source.h * scale).round();
                let x = left + ((source.w - w) / 2.).round();
                let y = top + ((source.h - h) / 2.).round();
                let start = (header - y).max(0.).ceil();
                let visible = h.min(panel.bottom() - y).floor() - start;
                if visible < 1. {
                    return;
                }
                frame.pieces.push((
                    LayerFrame {
                        buffer,
                        rounded: Some(RoundedClip {
                            rect: panel,
                            radius: sheet_radius(),
                        }),
                        source: Some(RectF {
                            y: r.y + r.h * start / h,
                            h: r.h * visible / h,
                            ..r
                        }),
                        loc: (f64::from(x), f64::from(y + start)).into(),
                        size: Some((w as i32, visible as i32).into()),
                    },
                    1.,
                ));
            };
            // Cover the stationary tile, then let the GPU sample the exact
            // subrect of the already uploaded sheet. Its top edge is blank.
            let scale = press.scale.value().clamp(0.75, 1.);
            if scale < 1. {
                let blank = RectF {
                    x: pad + panel.w / 2.,
                    y: pad + 2.,
                    w: 1.,
                    h: 1.,
                };
                append(sheet.buffer.clone(), blank, 1.);
                append(sheet.buffer.clone(), source, scale);
            }
            if press.pressed || press.ripple.is_some() {
                let mut overlay = Surface::new(source.w as u32, source.h as u32);
                let shape = round_rect_path(
                    border,
                    border,
                    source.w - 2. * border,
                    source.h - 2. * border,
                    radius,
                );
                if press.pressed {
                    overlay.fill_path(
                        &shape,
                        t.state_layer(t.on_surface, config::design().state.pressed),
                    );
                }
                self.draw_ripple(&mut overlay, key, &shape, t.on_surface);
                append(
                    overlay.to_memory_buffer(),
                    RectF {
                        x: 0.,
                        y: 0.,
                        ..source
                    },
                    scale,
                );
            }
        }
    }

    pub(crate) fn style_hit(&self, rect: RectF, pos: Point<f64, Logical>) -> Option<StyleHit> {
        if !android_mode() {
            return None;
        }
        let manual = self.manual_widgets();
        if manual && arrangement(rect).contains_rounded(pos, 28.) {
            return Some(StyleHit {
                choice: StyleChoice::Widgets,
                slot: 8,
                rect: arrangement(rect),
            });
        }
        choices(rect)
            .into_iter()
            .take(if manual { 4 } else { 8 })
            .enumerate()
            .find_map(|(slot, (choice, rect))| {
                rect.contains(pos)
                    .then_some(StyleHit { choice, slot, rect })
            })
    }

    pub(super) fn paint_styles(
        &mut self,
        body: &mut Surface,
        fonts: &mut Fonts,
        t: &Theme,
        rect: RectF,
        pad: f32,
    ) {
        let d = config::design();
        let key = KeyHash::new()
            .u64(t.cache_key())
            .bool(self.manual_widgets())
            .f32(rect.w)
            .finish();
        if self.style_previews.as_ref().is_none_or(|(k, _)| *k != key) {
            let sample_key = self.collect_samples(t, rect);
            // A swatch changes the tint of the illustrated wallpapers.
            // Keep the previous thumbnails during the press while the
            // worker prepares the new colors, without blocking input.
            let samples = self.style_images.ready.as_ref().filter(|s| {
                s.key == sample_key
                    || self.style_images.pending.is_some()
                        && s.key.size == sample_key.size
                        && s.key.theme.is_dark == t.is_dark
            });
            self.style_images.showing_previous = samples.is_some_and(|s| s.key != sample_key);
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
                if choice == StyleChoice::Widgets {
                    s.fill_round_rect(r.x, r.y, r.w, r.h, 15., t.primary_container);
                    let name = fit_text(fonts, material::label(), choice.label(), r.w - 10.);
                    fonts.draw_text_centered(
                        &mut s,
                        (center, r.y + r.h / 2.),
                        material::label(),
                        &name,
                        t.on_primary_container,
                    );
                } else if self.manual_widgets() && edit.wallpaper.is_none() {
                    if choice == StyleChoice::Digital {
                        let r = arrangement(area);
                        s.fill_round_rect(r.x, r.y, r.w, r.h, 28., t.secondary_container);
                        fonts.draw_icon_centered(
                            &mut s,
                            rect.w / 2.,
                            r.y + 38.,
                            "widgets",
                            32.,
                            t.on_secondary_container,
                        );
                        let name = fit_text(
                            fonts,
                            TextStyle::title_medium(),
                            ui("Arrange widgets on Home", "Настроить виджеты на экране"),
                            r.w - 20.,
                        );
                        fonts.draw_text_centered(
                            &mut s,
                            (rect.w / 2., r.y + 83.),
                            TextStyle::title_medium(),
                            &name,
                            t.on_secondary_container,
                        );
                    }
                } else if edit.wallpaper.is_some() {
                    let h = r.h - 32.;
                    let (pw, ph) = (r.w.ceil() as u32, h.ceil() as u32);
                    let fallback;
                    let image = if let Some(samples) = samples {
                        &samples.images[match choice {
                            StyleChoice::Bloom => 0,
                            StyleChoice::Horizon => 1,
                            _ => 2,
                        }]
                    } else {
                        fallback = match choice {
                            StyleChoice::Bloom => android::bloom(t, pw, ph),
                            StyleChoice::Horizon => android::horizon(t, pw, ph),
                            _ => wallpaper::tonal(t, pw, ph),
                        };
                        &fallback
                    };
                    let radius = if active { 19. } else { 30. };
                    let clip = round_rect_path(0., 0., r.w, h, radius);
                    s.blit(
                        &image.masked_path(&clip),
                        SkTransform::from_translate(r.x.round(), r.y.round()),
                        1.,
                        None,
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
                            t.surface_container_highest,
                            t.on_surface_variant,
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
                    let x = r.right() - 43.;
                    s.fill_round_rect(x - 26., cy - 16., 52., 32., 16., track);
                    if !enabled {
                        s.stroke_round_rect(x - 25., cy - 15., 50., 30., 15., 2., t.outline);
                    }
                    let (cx, mark) = if enabled {
                        (x + 10., "check")
                    } else {
                        (x - 10., "close")
                    };
                    s.circle(cx, cy, 12., knob);
                    fonts.draw_icon_centered(&mut s, cx, cy, mark, 18., track);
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
