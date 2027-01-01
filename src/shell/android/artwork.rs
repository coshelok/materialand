//! Normalize the opaque artwork rather than the canvas. A desktop entry can
//! supply a pre-masked disc, a square poster, or a logo with transparent trim.
use super::*;

struct Bounds {
    x: f32,
    y: f32,
    side: f32,
    full_bleed: bool,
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
        })
    }
}

/// Convert the *local copy* of a logo to a two-tone stencil. Alpha defines
/// the silhouette and negative space, highlights cut back into the plate.
/// Original desktop and client surfaces remain unchanged.
fn stencil(image: &mut Surface, foreground: Color, plate: Color) {
    let a = foreground.to_color_u8();
    let b = plate.to_color_u8();
    let fg = [a.red(), a.green(), a.blue()];
    let bg = [b.red(), b.green(), b.blue()];
    for px in image.data_mut().as_chunks_mut::<4>().0 {
        let alpha = px[3] as f32;
        if alpha == 0. {
            continue;
        }
        let y = (0.24 * px[0] as f32 + 0.66 * px[1] as f32 + 0.10 * px[2] as f32) / alpha;
        let f = crate::motion::smooth_opacity((y - 0.18) / 0.82);
        for i in 0..3 {
            px[i] =
                ((fg[i] as f32 + (bg[i] as f32 - fg[i] as f32) * f) * alpha / 255.).round() as u8;
        }
    }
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
    let (plate, size) = match tones {
        Some((plate, _)) => (plate, 0.64),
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
    if let Some((_, ink)) = tones {
        let mut logo = image.duplicate();
        stencil(&mut logo, ink, plate);
        tile.blit(&logo, transform.post_translate(-left, -top), 1., None);
    } else {
        tile.blit(image, transform.post_translate(-left, -top), 1., None);
    }
    let clipped = tile.masked_path(&path);
    surface.blit(&clipped, SkTransform::from_translate(left, top), 1., None);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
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
