//! Normalize the opaque artwork rather than the canvas. A desktop entry can
//! supply a pre-masked disc, a square poster, or a logo with transparent trim.
use super::*;

struct Bounds {
    x: f32,
    y: f32,
    side: f32,
    full_bleed: bool,
    square: bool,
}

impl Bounds {
    fn measure(image: &Surface) -> Option<Self> {
        let w = image.width();
        let (mut l, mut t, mut r, mut b, mut count) = (w, image.pixmap.height(), 0, 0, 0);
        for (i, p) in image.pixmap.pixels().iter().enumerate() {
            if p.alpha() < 110 {
                continue;
            }
            let (x, y) = (i as u32 % w, i as u32 / w);
            l = l.min(x);
            t = t.min(y);
            r = r.max(x + 1);
            b = b.max(y + 1);
            count += 1;
        }
        if count == 0 {
            return None;
        }
        let side = (r - l).max(b - t) as f32;
        // A circular opaque field occupies pi/4 of its bounding square.
        // Test the inscribed disc as well to distinguish it from a loose mark.
        let (x, y) = ((l + r) as f32 / 2., (t + b) as f32 / 2.);
        let full_bleed = count as f32 >= side * side * 0.73
            && (0..24).all(|i| {
                let (a, b) = (i as f32 * std::f32::consts::TAU / 24.).sin_cos();
                image
                    .pixmap
                    .pixel((x + 0.46 * side * a) as u32, (y + 0.46 * side * b) as u32)
                    .is_some_and(|p| p.alpha() > 180)
            });
        Some(Self {
            x,
            y,
            side,
            full_bleed,
            square: count as f32 >= side * side * 0.91,
        })
    }
}

/// Detect a flat field behind a contrasting mark. Sampling around the
/// perimeter avoids mistaking a large central glyph for the backing colour.
fn field(image: &Surface, bounds: &Bounds) -> Option<[u8; 3]> {
    if !bounds.full_bleed {
        return None;
    }
    let ring = std::array::from_fn::<_, 24, _>(|i| {
        let (a, b) = (i as f32 * std::f32::consts::TAU / 24.).sin_cos();
        image
            .pixmap
            .pixel(
                (bounds.x + 0.405 * bounds.side * a) as u32,
                (bounds.y + 0.405 * bounds.side * b) as u32,
            )
            .map_or([0; 3], |px| [px.red(), px.green(), px.blue()])
    });
    let rgb = std::array::from_fn(|i| {
        let mut channel = ring.map(|c| c[i]);
        channel.sort_unstable();
        channel[12]
    });
    (ring.iter().filter(|c| difference(&c[..], rgb) < 40).count() >= 17).then_some(rgb)
}

fn difference(px: &[u8], rgb: [u8; 3]) -> u8 {
    px[0]
        .abs_diff(rgb[0])
        .max(px[1].abs_diff(rgb[1]))
        .max(px[2].abs_diff(rgb[2]))
}

/// Remove the redundant disc (or window frame) on a private copy. If the
/// icon is a solid dot, photo, or a complex print, retain its silhouette.
fn isolate(image: &Surface, bounds: &Bounds, field: [u8; 3]) -> Option<(Surface, Bounds)> {
    let mut logo = image.duplicate();
    let width = image.width() as usize;
    let mut count = 0;
    for (i, px) in logo
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let dx = ((i % width) as f32 + 0.5 - bounds.x).abs();
        let dy = ((i / width) as f32 + 0.5 - bounds.y).abs();
        let rim = if bounds.square {
            dx.max(dy)
        } else {
            dx.hypot(dy)
        };
        if px[3] < 180 || rim > bounds.side * 0.445 || difference(px, field) < 36 {
            px.fill(0);
        } else {
            count += 1;
        }
    }
    if !(0.024..0.40).contains(&(count as f32 / bounds.side.powi(2))) {
        return None;
    }
    let mark = Bounds::measure(&logo)?;
    Some((logo, mark))
}

/// Normalize the *local copy*. An all-white symbolic icon still has an
/// opaque silhouette. Multicolour artwork keeps internal edges and highlights.
fn stencil(image: &mut Surface, foreground: Color, plate: Color, solid: bool) {
    let a = foreground.to_color_u8();
    let b = plate.to_color_u8();
    let fg = [a.red(), a.green(), a.blue()];
    let bg = [b.red(), b.green(), b.blue()];
    let pixels = image.data_mut().as_chunks_mut::<4>().0;
    let mut low = 255;
    let mut high = 0;
    if !solid {
        for p in pixels.iter().filter(|p| p[3] >= 220) {
            let y = (u16::from(p[0]) + 2 * u16::from(p[1]) + u16::from(p[2])) / 4;
            low = low.min(y);
            high = high.max(y);
        }
    }
    let varied = high > low + 60;
    for px in pixels {
        let alpha = px[3] as f32;
        if alpha == 0. {
            continue;
        }
        let f = if varied {
            let y = (0.24 * px[0] as f32 + 0.66 * px[1] as f32 + 0.10 * px[2] as f32) / alpha;
            let white = px[0].min(px[1]).min(px[2]) as f32 / alpha;
            0.5 * crate::motion::smooth_opacity((y - 0.18) / 0.82)
                + 0.5 * crate::motion::smooth_opacity((white - 0.88) / 0.11)
        } else {
            0.
        };
        for i in 0..3 {
            px[i] =
                ((fg[i] as f32 + (bg[i] as f32 - fg[i] as f32) * f) * alpha / 255.).round() as u8;
        }
    }
}

/// Bilinear sampling in premultiplied RGBA. The adaptive plate is opaque,
/// axis-aligned and smaller than a launcher cell. Reuse horizontal sample
/// positions across rows and blend directly into its background.
fn place(tile: &mut Surface, src: &Surface, tr: SkTransform) {
    fn sample(i: usize, offset: f32, scale: f32, len: usize) -> Option<(usize, usize, u32)> {
        let x = (i as f32 + 0.5 - offset) / scale;
        if !(0. ..len as f32).contains(&x) {
            return None;
        }
        let x = (x - 0.5).max(0.);
        let a = x as usize;
        Some((a, (a + 1).min(len - 1), (x.fract() * 256.).round() as u32))
    }
    let (w, h) = (src.width() as usize, src.pixmap.height() as usize);
    let side = tile.width() as usize;
    let xs: Vec<_> = (0..side).map(|i| sample(i, tr.tx, tr.sx, w)).collect();
    let pixels = src.pixmap.data().as_chunks::<4>().0;
    for (j, row) in tile
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .chunks_exact_mut(side)
        .enumerate()
    {
        let Some((top, bottom, fy)) = sample(j, tr.ty, tr.sy, h) else {
            continue;
        };
        let upper = &pixels[top * w..(top + 1) * w];
        let lower = &pixels[bottom * w..(bottom + 1) * w];
        for (out, x) in row.iter_mut().zip(&xs) {
            let Some((a, b, fx)) = *x else { continue };
            let channel = |k: usize| {
                let mix =
                    |row: &[[u8; 4]]| u32::from(row[a][k]) * (256 - fx) + u32::from(row[b][k]) * fx;
                (mix(upper) * (256 - fy) + mix(lower) * fy + 32768) >> 16
            };
            let keep = 255 - channel(3);
            for (k, c) in out[..3].iter_mut().enumerate() {
                *c = (channel(k) + (u32::from(*c) * keep + 127) / 255).min(255) as u8;
            }
        }
    }
}

/// The status strip has no plate of its own. Preserve negative space and
/// let the caller use a category glyph for an indistinct square or disc.
pub(super) fn draw_symbol(
    s: &mut Surface,
    image: &Surface,
    center: (f32, f32),
    side: f32,
    ink: Color,
) -> bool {
    let Some(bounds) = Bounds::measure(image) else {
        return false;
    };
    let (mut symbol, bounds) = if bounds.full_bleed {
        let Some(mark) = field(image, &bounds).and_then(|bg| isolate(image, &bounds, bg)) else {
            return false;
        };
        mark
    } else {
        (image.duplicate(), bounds)
    };
    stencil(&mut symbol, ink, ink, true);
    let k = side / bounds.side;
    let tr = SkTransform::from_scale(k, k)
        .post_translate(center.0 - k * bounds.x, center.1 - k * bounds.y);
    s.blit(&symbol, tr, 1., None);
    true
}

pub(super) fn draw(
    surface: &mut Surface,
    image: &Surface,
    shape: &Path,
    center: (f32, f32),
    diameter: f32,
    tones: Option<(Color, Color)>,
) -> bool {
    let Some(bounds) = Bounds::measure(image) else {
        return false;
    };
    let (x, y) = center;
    let backing = (tones.is_some() || bounds.square)
        .then(|| field(image, &bounds))
        .flatten();
    let mark = backing.and_then(|rgb| isolate(image, &bounds, rgb));
    let (image, bounds) = mark
        .as_ref()
        .map_or((image, &bounds), |(logo, b)| (logo, b));
    let (plate, size) = match tones {
        Some((plate, _)) => (plate, if mark.is_some() { 0.58 } else { 0.64 }),
        None if mark.is_some() => {
            let [r, g, b] = backing.unwrap();
            (Color::from_rgba8(r, g, b, 255), 0.60)
        }
        None if bounds.full_bleed => (Color::WHITE, 1.04),
        None => (Color::WHITE, 0.77),
    };
    let scale = diameter * size / bounds.side;
    let transform = SkTransform::from_scale(scale, scale)
        .post_translate(x - bounds.x * scale, y - bounds.y * scale);
    // Clip only the icon-sized local raster. Masks covering the whole
    // notification list would turn one new icon into a panel-sized operation.
    let side = diameter.ceil() as u32 + 2;
    let (left, top) = (
        (x - diameter / 2.).floor() - 1.,
        (y - diameter / 2.).floor() - 1.,
    );
    let local = SkTransform::from_translate(-left, -top);
    let Some(path) = shape.clone().transform(local) else {
        return false;
    };
    let mut tile = Surface::new(side, side);
    tile.clear(plate);
    let transform = transform.post_translate(-left, -top);
    if let Some((_, ink)) = tones {
        let mut logo = image.duplicate();
        stencil(&mut logo, ink, plate, mark.is_some());
        place(&mut tile, &logo, transform);
    } else {
        place(&mut tile, image, transform);
    }
    let clipped = tile.masked_path(&path);
    surface.blit(&clipped, SkTransform::from_translate(left, top), 1., None);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn white_symbols_and_their_negative_space_survive_tinting() {
        let mut art = Surface::new(72, 72);
        art.fill_round_rect(8., 28., 56., 16., 8., Color::WHITE);
        let mask = PathBuilder::from_circle(40., 40., 34.).unwrap();
        let mut dst = Surface::new(80, 80);
        let tones = Some((Color::BLACK, Color::WHITE));
        assert!(draw(&mut dst, &art, &mask, (40., 40.), 68., tones));
        assert_eq!(dst.pixmap.pixel(40, 40).unwrap().red(), 255);
        assert_eq!(dst.pixmap.pixel(40, 21).unwrap().red(), 0);
        let blue = Color::from_rgba8(20, 70, 180, 255);
        art.circle(36., 36., 34., blue);
        art.fill_round_rect(16., 29., 40., 14., 7., Color::WHITE);
        let original = art.duplicate();
        assert!(draw(&mut dst, &art, &mask, (40., 40.), 68., tones));
        assert_eq!(dst.pixmap.pixel(40, 40).unwrap().red(), 255);
        assert_eq!(dst.pixmap.pixel(40, 24).unwrap().red(), 0);
        assert_eq!(art.pixmap.data(), original.pixmap.data());
    }

    #[test]
    fn a_mark_near_a_square_corner_fits_inside_the_round_plate() {
        let mut art = Surface::new(72, 72);
        art.clear(Color::BLACK);
        art.fill_round_rect(8., 8., 28., 13., 3., Color::WHITE);
        let mask = PathBuilder::from_circle(40., 40., 34.).unwrap();
        let mut dst = Surface::new(80, 80);
        assert!(draw(&mut dst, &art, &mask, (40., 40.), 68., None));
        assert_eq!(dst.pixmap.pixel(40, 40).unwrap().red(), 255);
        assert_eq!(dst.pixmap.pixel(40, 15).unwrap().red(), 0);
        assert_eq!(dst.pixmap.pixel(12, 12).unwrap().alpha(), 0);
    }

    #[test]
    fn padded_discs_fill_the_mask_but_freeform_logos_keep_clearance() {
        let mut art = Surface::new(72, 72);
        art.circle(32., 34., 24., Color::BLACK);
        let b = Bounds::measure(&art).unwrap();
        assert_eq!((b.x, b.y, b.side), (32., 34., 48.));
        assert!(b.full_bleed);
        let mut dst = Surface::new(80, 80);
        let mask = PathBuilder::from_circle(40., 40., 34.).unwrap();
        assert!(draw(&mut dst, &art, &mask, (40., 40.), 68., None));
        assert!(dst.pixmap.pixel(8, 40).unwrap().red() < 20);
        assert_eq!(dst.pixmap.pixel(8, 8).unwrap().alpha(), 0);
        art.clear(Color::TRANSPARENT);
        art.fill_round_rect(12., 24., 48., 24., 4., Color::BLACK);
        assert!(!Bounds::measure(&art).unwrap().full_bleed);
        assert!(draw(&mut dst, &art, &mask, (40., 40.), 68., None));
        assert_eq!(dst.pixmap.pixel(8, 40).unwrap().red(), 255);
    }
}
