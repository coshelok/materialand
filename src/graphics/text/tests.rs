use super::*;
use crate::graphics::canvas::Surface;

fn ink_rows(s: &Surface) -> Option<(u32, u32)> {
    let (mut top, mut bottom, mut any) = (u32::MAX, 0u32, false);
    for y in 0..s.pixmap.height() {
        for x in 0..s.width() {
            if s.pixmap.pixel(x, y).unwrap().alpha() > 20 {
                top = top.min(y);
                bottom = bottom.max(y);
                any = true;
            }
        }
    }
    any.then_some((top, bottom))
}

fn ink_bounds(s: &Surface) -> Option<(u32, u32, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1, mut any) = (u32::MAX, u32::MAX, 0u32, 0u32, false);
    for y in 0..s.pixmap.height() {
        for x in 0..s.width() {
            if s.pixmap.pixel(x, y).unwrap().alpha() > 20 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
                any = true;
            }
        }
    }
    any.then_some((x0, y0, x1, y1))
}

#[test]
fn glyph_sits_above_baseline() {
    let mut f = Fonts::load().expect("test system font");
    let mut s = Surface::new(140, 96);
    let (px, y) = (48.0, 20.0);
    f.draw_text_styled_at(
        &mut s,
        10.0,
        y,
        FontKind::Bold,
        "H",
        px,
        0.0,
        tiny_skia::Color::from_rgba8(255, 255, 255, 255),
    );
    let baseline = (y + f.ascent(FontKind::Bold, px)).round() as i32;
    let (top, bottom) = ink_rows(&s).expect("glyph produced ink");
    assert!(
        (bottom as i32) < baseline + 2,
        "bottom {bottom} must sit on the baseline {baseline}"
    );
    assert!(
        (top as i32) < baseline,
        "glyph must rise above the baseline"
    );
    assert!(
        ((top + bottom) as i32) / 2 < baseline,
        "glyph center must be above the baseline"
    );
}

#[test]
fn icon_names_resolve() {
    let f = Fonts::load().expect("test system font");
    for name in ["terminal", "public", "settings", "folder", "apps"] {
        assert!(f.icon(name).is_some(), "missing icon: {name}");
    }
}

#[test]
fn centered_icon_ink_is_centered() {
    let mut f = Fonts::load().expect("test system font");
    let (cx, cy) = (60.0, 40.0);
    let mut s = Surface::new(120, 80);
    f.draw_icon_centered(
        &mut s,
        cx,
        cy,
        "apps",
        32.0,
        tiny_skia::Color::from_rgba8(255, 255, 255, 255),
    );
    let (x0, y0, x1, y1) = ink_bounds(&s).expect("icon produced ink");
    let mid_x = (x0 + x1) as f32 / 2.0;
    let mid_y = (y0 + y1) as f32 / 2.0;
    assert!((mid_x - cx).abs() <= 2.0, "x center {mid_x} != {cx}");
    assert!((mid_y - cy).abs() <= 2.0, "y center {mid_y} != {cy}");
}

#[test]
fn clock_numbers_are_centered_by_ink_not_ascent_or_line_height() {
    let mut fonts = Fonts::load().unwrap();
    for text in ["00:00", "11:11", "14:32", "23:59"] {
        let mut surface = Surface::new(400, 180);
        fonts.draw_text_centered(
            &mut surface,
            (200.0, 90.0),
            TextStyle {
                size: 84.0,
                line_height: 110.0,
                ..TextStyle::headline_small()
            },
            text,
            tiny_skia::Color::WHITE,
        );
        let (x0, y0, x1, y1) = ink_bounds(&surface).unwrap();
        assert!(
            ((x0 + x1) as f32 / 2.0 - 200.0).abs() <= 1.5,
            "horizontal centering: {text}"
        );
        assert!(
            ((y0 + y1) as f32 / 2.0 - 90.0).abs() <= 1.5,
            "vertical centering: {text}"
        );
    }
}

fn bundled_fonts() -> Fonts {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    Fonts::load_from_roots(&[dir]).unwrap()
}

#[test]
fn roboto_pair_advances_follow_the_font_across_sizes_and_weights() {
    // Measured via hb_shape, in units of 1/2048 em. The bundled digit cells
    // are tabular and these Cyrillic pairs deliberately retain their advances.
    let mut fonts = bundled_fonts();
    for (kind, av, to, cyrl, digits) in [
        (FontKind::Regular, 2552., 2291., 4940., 5096.),
        (FontKind::Medium, 2611., 2201., 4989., 5199.),
        (FontKind::Bold, 2640., 2217., 5027., 5278.),
    ] {
        for size in [16., 64.] {
            let style = TextStyle {
                size,
                line_height: size * 1.25,
                kind,
                tracking: 0.,
            };
            for (text, units) in [
                ("AV", av),
                ("To", to),
                ("Тема", cyrl),
                ("11:11", digits),
                ("07:38", digits),
            ] {
                let actual = fonts.text_width_styled(style, text);
                assert!(
                    (actual - units * size / 2048.).abs() < 0.001,
                    "{kind:?} {text} {size} {actual}"
                );
            }
            let tracked = TextStyle {
                tracking: 0.5,
                ..style
            };
            assert_eq!(
                fonts.text_width_styled(tracked, "AV"),
                av * size / 2048. + 0.5
            );
            assert_eq!(fonts.text_width_styled(tracked, ""), 0.);
        }
    }
}

#[test]
fn centered_kerning_and_split_measurement_use_the_painted_pair_positions() {
    let mut fonts = bundled_fonts();
    let style = TextStyle {
        kind: FontKind::Medium,
        size: 72.,
        line_height: 84.,
        tracking: -0.5,
    };
    let width = fonts.text_width_styled(style, "To");
    let prefix = fonts.text_width_styled(style, "T");
    let suffix = fonts.text_width_styled(style, "o");
    let gap = fonts.text_gap(style, Some('T'), Some('o'));
    assert!(gap < -7.);
    assert_eq!(prefix + gap + suffix, width);
    let mut surface = Surface::new(280, 140);
    fonts.draw_text_centered(
        &mut surface,
        (140., 70.),
        style,
        "ToToTo",
        tiny_skia::Color::WHITE,
    );
    let (left, _, right, _) = ink_bounds(&surface).unwrap();
    assert!(((left + right) as f32 * 0.5 - 140.).abs() <= 1.5);
    assert!((right - left) as f32 <= fonts.text_width_styled(style, "ToToTo") + 2.);
}

#[test]
fn caption_half_steps_preserve_ink_and_reuse_masks() {
    let mut fonts = bundled_fonts();
    let style = TextStyle {
        kind: FontKind::Regular,
        size: 16.,
        line_height: 20.,
        tracking: 0.,
    };
    let mut draw = |x| {
        let mut surface = Surface::new(52, 36);
        fonts.draw_text_role(&mut surface, x, 5., style, "Я", tiny_skia::Color::WHITE);
        let mut mass = 0.;
        let mut moment = 0.;
        for (i, pixel) in surface.pixmap.pixels().iter().enumerate() {
            let ink = f32::from(pixel.alpha());
            moment += ink * (i % 52) as f32;
            mass += ink;
        }
        (moment / mass, mass)
    };
    let (a, ink) = draw(12.);
    let (b, shifted) = draw(12.5);
    let (c, _) = draw(13.);
    assert!((b - a - 0.5).abs() < 0.1);
    assert!((c - b - 0.5).abs() < 0.1);
    assert!((shifted / ink - 1.).abs() < 0.01);
    assert_eq!(fonts.cache.len(), 1);
    fonts.mask_bytes = 8 * 1024 * 1024;
    fonts.text_width_styled(style, "A");
    assert_eq!(fonts.cache.len(), 1);
    assert!(fonts.mask_bytes < 1024);
}

#[test]
fn android_faces_supply_russian_captions_display_digits_and_rounded_icons() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/fonts");
    let mut fonts = Fonts::resolve(&[root], None, true, true).unwrap();
    for kind in [FontKind::Regular, FontKind::Medium, FontKind::Bold] {
        let face = fonts.font(kind);
        for ch in "Welcome АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ съешь ещё …".chars()
        {
            assert_ne!(face.raster.lookup_glyph_index(ch), 0, "{kind:?} {ch}");
        }
        assert!(face.layout.is_some());
    }
    let clock = fonts.clock.as_ref().unwrap();
    for ch in "0123456789:".chars() {
        assert_ne!(clock.raster.lookup_glyph_index(ch), 0);
    }
    assert!(fonts.rasterize(FontKind::Clock, 'Я', 42).width > 0);
    assert!(fonts.icon_codepoints.len() > 4000);
    for name in [
        "apps",
        "bluetooth",
        "settings",
        "power_settings_new",
        "wifi",
        "palette",
        "widgets",
    ] {
        let ch = fonts.icon(name).unwrap();
        assert_ne!(
            fonts.font(FontKind::Icon).raster.lookup_glyph_index(ch),
            0,
            "{name}"
        );
    }
}
