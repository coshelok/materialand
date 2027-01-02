//! Wallpaper.
use super::*;

fn use_photo() -> bool {
    let d = config::design();
    d.navigation.mode == "android"
        && (d.android.wallpaper == "bloom" || d.android.wallpaper == "image" && d.image.is_none())
}

// Bucketing avoids re-rasterizing the landscape for every pixel of a resize.
// User images in fit or center mode must meet the exact viewport edges.
fn raster_size(w: u32, h: u32) -> (u32, u32) {
    let grid = if config::design().android.wallpaper == "image" {
        1
    } else {
        64
    };
    (w.div_ceil(grid) * grid, h.div_ceil(grid) * grid)
}

fn render_entry(d: &config::Design, theme: Theme, w: u32, h: u32, revision: u64) -> WallpaperEntry {
    let art = paint_with_design(d, &theme, w, h);
    WallpaperEntry {
        cover: false,
        blurred: (d.navigation.mode == "android").then(|| frosted(&art).to_memory_buffer()),
        w,
        h,
        theme,
        revision,
        buffer: art.to_memory_buffer(),
    }
}

impl Shell {
    pub(crate) fn prepare_photos() {
        if use_photo() {
            // Run alongside font and desktop-entry discovery. The OnceLock
            // also serves late switches from a different wallpaper.
            let dark = config::design().appearance.theme == "dark";
            let _ = std::thread::Builder::new()
                .name("bloom".into())
                .spawn(move || {
                    android::bloom_photo(dark);
                    android::bloom_photo(!dark);
                });
        }
    }

    pub fn invalidate_wallpaper(&mut self) {
        self.wallpaper_revision = self.wallpaper_revision.wrapping_add(1);
    }

    /// Keep the last complete frame interactive until the next illustration,
    /// custom image and its blurred surface are ready. At most one outstanding
    /// job, with no queue of intermediate sizes or stale style selections.
    pub(crate) fn update_wallpaper(
        &mut self,
        theme: Theme,
        w: u32,
        h: u32,
        wake: &crate::app::Wake,
    ) -> bool {
        let next = match self.wallpaper_pending.as_ref().map(|job| job.try_recv()) {
            Some(Ok(entry)) => {
                self.wallpaper_pending = None;
                Some(entry)
            }
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                self.wallpaper_pending = None;
                self.sync_wallpaper(&theme);
                return true;
            }
            _ => None,
        };
        if !android_mode() || use_photo() || self.wallpaper.is_none() {
            self.sync_wallpaper(&theme);
            return false;
        }
        let revision = self.wallpaper_revision;
        let (w, h) = raster_size(w, h);
        let matches = |e: &WallpaperEntry| {
            !e.cover && (e.w, e.h, e.revision, e.theme) == (w, h, revision, theme)
        };
        if self.wallpaper.as_ref().is_some_and(matches)
            || self.previous_wallpaper.as_ref().is_some_and(matches)
        {
            self.sync_wallpaper(&theme);
            return false;
        }
        if let Some(entry) = next.filter(matches) {
            self.sync_wallpaper(&theme);
            self.wallpaper = Some(entry);
            return true;
        }
        if self.wallpaper_pending.is_none() {
            let (send, receive) = std::sync::mpsc::sync_channel(1);
            let design = config::design();
            let wake = wake.clone();
            if std::thread::Builder::new()
                .name("wallpaper".into())
                .spawn(move || {
                    let entry = render_entry(&design, theme, w, h, revision);
                    let _ = send.send(entry);
                    wake.notify();
                })
                .is_ok()
            {
                self.wallpaper_pending = Some(receive);
            } else {
                // Thread creation failed. The synchronous renderer is also
                // used for startup and standalone renderers without a loop.
                self.sync_wallpaper(&theme);
                return true;
            }
        }
        false
    }

    /// Keep a single fading endpoint above the new opaque background. Start
    /// before the animation tick so an otherwise idle session wakes up.
    pub fn sync_wallpaper(&mut self, theme: &Theme) {
        let revision = self.wallpaper_revision;
        let matches = |e: &WallpaperEntry| {
            e.revision == revision
                && (e.theme == *theme || e.cover && e.theme.is_dark == theme.is_dark && use_photo())
        };
        if self.wallpaper.as_ref().is_none_or(matches) {
            return;
        }
        if self.reduce_motion {
            self.mark_dirty();
            return;
        }
        let mix = &mut self.wallpaper_fade;
        if self.previous_wallpaper.as_ref().is_some_and(matches) {
            // Changing which layer is on top complements both opacity and
            // velocity. Reuse the two buffers even on rapid light/dark taps.
            std::mem::swap(&mut self.previous_wallpaper, &mut self.wallpaper);
            let velocity = mix.velocity();
            mix.snap(1. - mix.value());
            mix.set_velocity(-velocity);
        } else {
            // For a third distinct palette retain the dominant endpoint.
            if mix.value() <= 0.5 {
                self.previous_wallpaper = self.wallpaper.take();
            } else {
                self.wallpaper = None;
            }
            mix.snap(1.);
        }
        mix.set_target(0.);
    }

    /// Text over a crossfading background switches with the dominant scheme.
    /// Mixing the inks would give low contrast near the middle of the fade.
    pub(super) fn wallpaper_foreground(&self, theme: Theme) -> Theme {
        if let Some(previous) = &self.previous_wallpaper {
            if previous.theme.is_dark != theme.is_dark && self.wallpaper_fade.value() > 0.5 {
                return previous.theme;
            }
        }
        if self.wallpaper_pending.is_some() {
            if let Some(active) = &self.wallpaper {
                return active.theme;
            }
        }
        theme
    }

    #[cfg(test)]
    pub fn wallpaper_overlay(&self) -> Option<(&MemoryRenderBuffer, f32)> {
        let previous = self.previous_wallpaper.as_ref()?;
        Some((&previous.buffer, self.wallpaper_fade.value().clamp(0., 1.)))
    }

    /// Reuse both endpoints during a palette transition. In particular the
    /// wallpaper visible through an open shade must crossfade with Home.
    pub fn backdrop(&self, w: i32, h: i32, depth: f32, blurred: bool) -> OverlayFrame {
        let mut pieces = Vec::with_capacity(2);
        let animate =
            android_mode() && !self.reduce_motion && config::design().android.wallpaper != "image";
        let phase = if animate {
            self.home_page_position().clamp(0., 1.)
        } else {
            0.
        };
        // A little overscan permits a continuous lateral pan at a fraction
        // of the shortcut velocity. Pulling up the drawer reveals the edges.
        let margin = if animate {
            0.045 * (1. - depth.clamp(0., 1.))
        } else {
            0.
        };
        for (entry, alpha) in [
            (self.wallpaper.as_ref(), 1.),
            (
                self.previous_wallpaper.as_ref(),
                self.wallpaper_fade.value().clamp(0., 1.),
            ),
        ] {
            let Some(entry) = entry else { continue };
            let buffer = if blurred {
                let Some(b) = &entry.blurred else { continue };
                b
            } else {
                &entry.buffer
            };
            let (mut width, mut height) = (entry.w as f32, entry.h as f32);
            if entry.cover || width < w as f32 || height < h as f32 {
                let scale = (w as f32 / width).max(h as f32 / height);
                width = (width * scale).round();
                height = (height * scale).round();
            }
            let dx = (w as f32 * margin).round();
            let dy = (h as f32 * margin).round();
            let x = if entry.cover {
                (w as f32 - width) * 0.46
            } else {
                0.
            };
            let y = if entry.cover {
                (h as f32 - height) * 0.5
            } else {
                0.
            };
            pieces.push((
                LayerFrame {
                    buffer: buffer.clone(),
                    rounded: None,
                    source: None,
                    loc: (
                        f64::from((x - dx * phase).round()),
                        f64::from((y - dy * 0.5).round()),
                    )
                        .into(),
                    size: Some(((width + dx) as i32, (height + dy) as i32).into()),
                },
                alpha,
            ));
        }
        OverlayFrame { pieces }
    }

    pub fn render_wallpaper(&mut self, theme: &Theme, w: u32, h: u32) {
        let revision = self.wallpaper_revision;
        if use_photo() {
            if let Some(entry) = self
                .wallpaper
                .as_mut()
                .filter(|e| e.cover && e.revision == revision && e.theme.is_dark == theme.is_dark)
            {
                entry.theme = *theme;
                return;
            }
            let photo = android::bloom_photo(theme.is_dark);
            self.wallpaper = Some(WallpaperEntry {
                cover: true,
                blurred: Some(frosted(photo).to_memory_buffer()),
                w: photo.width(),
                h: photo.pixmap.height(),
                theme: *theme,
                revision,
                buffer: photo.to_memory_buffer(),
            });
            return;
        }
        if self.wallpaper_pending.is_some() && self.wallpaper.is_some() && android_mode() {
            return;
        }
        let (w, h) = raster_size(w, h);
        if self
            .wallpaper
            .as_ref()
            .is_none_or(|e| (e.w, e.h, e.revision) != (w, h, revision) || e.theme != *theme)
        {
            self.wallpaper = Some(render_entry(&config::design(), *theme, w, h, revision));
        }
    }
}

/// A low-frequency copy of the wallpaper, never a readback of client
/// content. At Full HD this texture occupies 32 KiB. Average a 4 by 4
/// lattice per texel before the Gaussian to avoid aliasing thin features.
fn frosted(art: &Surface) -> Surface {
    let (w, h) = (art.width(), art.pixmap.height());
    let (cols, rows) = (w.div_ceil(16), h.div_ceil(16));
    let src = art.pixmap.pixels();
    let small = image::RgbaImage::from_fn(cols, rows, |x, y| {
        let mut sum = [0u32; 3];
        for j in [2, 6, 10, 14] {
            let row = (y * 16 + j).min(h - 1) * w;
            for i in [2, 6, 10, 14] {
                let p = src[(row + (x * 16 + i).min(w - 1)) as usize];
                sum[0] += u32::from(p.red());
                sum[1] += u32::from(p.green());
                sum[2] += u32::from(p.blue());
            }
        }
        let [r, g, b] = sum.map(|v| ((v + 8) / 16) as u8);
        image::Rgba([r, g, b, 255])
    });
    let pixels = image::imageops::blur(&small, 3.8);
    Surface {
        pixmap: tiny_skia::Pixmap::from_vec(
            pixels.into_raw(),
            tiny_skia::IntSize::from_wh(cols, rows).unwrap(),
        )
        .unwrap(),
    }
}

#[cfg(test)]
pub(super) fn paint_wallpaper(theme: &Theme, w: u32, h: u32) -> Surface {
    paint_with_design(&config::design(), theme, w, h)
}

fn paint_with_design(design: &config::Design, theme: &Theme, w: u32, h: u32) -> Surface {
    if design.navigation.mode == "android" {
        match design.android.wallpaper.as_str() {
            "image" => {
                if let Some(image) = &design.image {
                    return paint_image(design, &image.pixels, theme, w, h);
                }
                return android::bloom(theme, w, h);
            }
            "horizon" => return android::horizon(theme, w, h),
            "bloom" => return android::bloom(theme, w, h),
            _ => {}
        }
    }
    paint_tonal(&design.wallpaper, theme, w, h)
}

fn paint_image(
    design: &config::Design,
    pixels: &tiny_skia::Pixmap,
    theme: &Theme,
    w: u32,
    h: u32,
) -> Surface {
    let a = &design.appearance;
    let (iw, ih) = (pixels.width() as f32, pixels.height() as f32);
    let (sx, sy) = (w as f32 / iw, h as f32 / ih);
    let scale = match a.wallpaper_mode.as_str() {
        "fit" => sx.min(sy),
        "center" => 1.,
        _ => sx.max(sy),
    };
    let (x, y) = (
        (w as f32 - scale * iw) * a.wallpaper_x,
        (h as f32 - scale * ih) * a.wallpaper_y,
    );
    let mut surface = Surface::new(w, h);
    surface.clear(theme.background);
    let paint = tiny_skia::PixmapPaint {
        quality: tiny_skia::FilterQuality::Bilinear,
        ..Default::default()
    };
    surface.pixmap.draw_pixmap(
        0,
        0,
        pixels.as_ref(),
        &paint,
        SkTransform::from_scale(scale, scale).post_translate(x, y),
        None,
    );
    // Keep the status text and navigation legible on untrusted artwork.
    for (top, a, b) in [(0., 0.88, 0.), (h as f32 * 0.86, 0., 0.85)] {
        surface.vertical_gradient(
            0.,
            top,
            w as f32,
            h as f32 * 0.14,
            Theme::with_alpha(theme.background, a),
            Theme::with_alpha(theme.background, b),
        );
    }
    surface
}

pub(super) fn tonal(theme: &Theme, w: u32, h: u32) -> Surface {
    paint_tonal(&config::design().wallpaper, theme, w, h)
}

pub(super) fn paint_tonal(style: &config::Wallpaper, theme: &Theme, w: u32, h: u32) -> Surface {
    let mut s = Surface::new(w, h);
    s.clear(theme.background);
    let base = Theme::mix(
        theme.background,
        theme.primary_container,
        if theme.is_dark {
            style.primary_mix_dark
        } else {
            style.primary_mix_light
        },
    );
    s.vertical_gradient(
        0.0,
        0.0,
        w as f32,
        h as f32,
        base,
        Theme::mix(
            theme.background,
            theme.tertiary_container,
            style.tertiary_mix,
        ),
    );
    // Broad, soft organic forms echo Android's tonal wallpapers. The same
    // dynamic color roles keep custom wallpaper seeds and variants useful.
    let (wf, hf) = (w as f32, h as f32);
    let mut petal = PathBuilder::new();
    let p = style.petal;
    petal.move_to(p[0] * wf, p[1] * hf);
    petal.cubic_to(
        p[2] * wf,
        p[3] * hf,
        p[4] * wf,
        p[5] * hf,
        p[6] * wf,
        p[7] * hf,
    );
    petal.cubic_to(
        p[8] * wf,
        p[9] * hf,
        p[10] * wf,
        p[11] * hf,
        p[12] * wf,
        p[13] * hf,
    );
    petal.close();
    s.fill_path(
        &petal.finish().expect("wallpaper petal"),
        Theme::mix(
            base,
            theme.secondary_container,
            if theme.is_dark {
                style.petal_mix_dark
            } else {
                style.petal_mix_light
            },
        ),
    );
    // Broad overlapping paper-like forms stay quiet behind labels while
    // giving empty workspace areas a deliberate composition at every ratio.
    for (points, color) in [
        (
            [
                0.12, 1.08, -0.18, 0.60, 0.34, 0.14, 0.59, 0.30, 0.85, 0.48, 0.28, 0.78, 0.60, 1.12,
            ],
            Theme::mix(base, theme.primary_container, 0.88),
        ),
        (
            [
                0.54, 1.12, 0.17, 0.72, 0.65, 0.24, 1.10, 0.10, 0.78, 0.38, 1.13, 0.83, 1.06, 1.10,
            ],
            Theme::mix(base, theme.secondary_container, 0.78),
        ),
        (
            [
                0.62, 1.14, 0.35, 0.83, 0.72, 0.61, 1.12, 0.53, 1.01, 0.83, 0.94, 1.06, 1.10, 1.14,
            ],
            Theme::mix(base, theme.tertiary_container, 0.9),
        ),
    ] {
        let mut shape = PathBuilder::new();
        shape.move_to(points[0] * wf, points[1] * hf);
        shape.cubic_to(
            points[2] * wf,
            points[3] * hf,
            points[4] * wf,
            points[5] * hf,
            points[6] * wf,
            points[7] * hf,
        );
        shape.cubic_to(
            points[8] * wf,
            points[9] * hf,
            points[10] * wf,
            points[11] * hf,
            points[12] * wf,
            points[13] * hf,
        );
        shape.close();
        s.fill_path(&shape.finish().expect("wallpaper fold"), color);
    }
    for (g, color) in [
        (style.glow_one, theme.tertiary_container),
        (style.glow_two, theme.primary_container),
    ] {
        s.radial_glow(
            wf * g[0],
            hf * g[1],
            hf * g[2],
            Theme::with_alpha(color, g[3]),
            Theme::with_alpha(color, 0.0),
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_wallpaper_discards_obsolete_work_and_waits_for_the_latest_size() {
        if !config::android_test() {
            return;
        }
        let mut d = (*config::design()).clone();
        d.android.wallpaper = "tonal".into();
        config::install_design(d);
        let spec = ThemeSpec::default();
        let mut shell = Shell::new_pending_icons(vec![], spec);
        let (a, b) = (spec.dark(), spec.light());
        let wake = crate::app::Wake::default();
        shell.render_wallpaper(&a, 128, 64);
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        shell.wallpaper_pending = Some(receive);
        shell.invalidate_wallpaper();
        assert!(!shell.update_wallpaper(b, 310, 202, &wake));
        shell.render_wallpaper(&b, 310, 202);
        assert_eq!(shell.wallpaper_foreground(b), a);
        let kept = shell.backdrop(310, 202, 1., false);
        let size = kept.pieces[0].0.size.unwrap();
        assert!(size.w >= 310 && size.h >= 202);
        assert!(shell.previous_wallpaper.is_none());
        send.send(render_entry(&config::design(), a, 128, 64, 0))
            .unwrap();
        assert!(!shell.update_wallpaper(b, 310, 202, &wake));
        assert_eq!(shell.wallpaper.as_ref().unwrap().theme, a);
        let ready = shell
            .wallpaper_pending
            .take()
            .unwrap()
            .recv_timeout(std::time::Duration::from_secs(8))
            .unwrap();
        assert_eq!((ready.w, ready.h, ready.theme), (320, 256, b));
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        shell.wallpaper_pending = Some(receive);
        send.send(ready).unwrap();
        assert!(shell.update_wallpaper(b, 310, 202, &wake));
        assert_eq!(shell.wallpaper.as_ref().unwrap().theme, b);
        assert_eq!(shell.previous_wallpaper.as_ref().unwrap().theme, a);
        assert!(shell.wallpaper_pending.is_none());
        shell.set_reduce_motion(true);
        assert_eq!(shell.wallpaper_foreground(b), b);
        assert!(shell.previous_wallpaper.is_none());
    }

    #[test]
    fn wallpaper_reversal_reuses_the_two_endpoints_and_expires() {
        let spec = ThemeSpec::default();
        let mut shell = Shell::new_pending_icons(vec![], spec);
        let (a, b) = (spec.light(), spec.dark());
        shell.render_wallpaper(&a, 128, 64);
        shell.sync_wallpaper(&b);
        assert_eq!(shell.wallpaper_foreground(b), a);
        shell.tick(0.03);
        shell.render_wallpaper(&b, 128, 64);
        let mix = shell.wallpaper_fade;
        assert!(mix.value() > 0. && mix.value() < 1.);
        shell.sync_wallpaper(&a);
        assert_eq!(shell.wallpaper.as_ref().unwrap().theme, a);
        assert_eq!(shell.previous_wallpaper.as_ref().unwrap().theme, b);
        assert_eq!(shell.wallpaper_foreground(a), a);
        assert_eq!(shell.wallpaper_fade.velocity(), -mix.velocity());
        assert_eq!(shell.wallpaper_fade.value(), 1. - mix.value());
        shell.tick(2.);
        assert!(shell.wallpaper_overlay().is_none());
        assert!(!shell.tick(2.));
        shell.sync_wallpaper(&b);
        shell.set_reduce_motion(true);
        assert_eq!(shell.wallpaper_foreground(b), b);
        assert!(shell.wallpaper_overlay().is_none());
        shell.render_wallpaper(&b, 128, 64);
        shell.sync_wallpaper(&a);
        assert!(shell.wallpaper_overlay().is_none());
    }

    #[test]
    fn wallpaper_fill_crop_fit_and_center_follow_the_selected_anchor() {
        let mut d = config::Design::default();
        let mut source = tiny_skia::Pixmap::new(20, 10).unwrap();
        source.fill(Color::from_rgba8(245, 0, 0, 255));
        for row in source.data_mut().as_chunks_mut::<80>().0 {
            for px in row[40..].as_chunks_mut::<4>().0 {
                px.copy_from_slice(&[0, 0, 245, 255]);
            }
        }
        let t = ThemeSpec::default().light();
        let mut pixel = |mode: &str, x, y, px, py| {
            d.appearance.wallpaper_mode = mode.into();
            d.appearance.wallpaper_x = x;
            d.appearance.wallpaper_y = y;
            paint_image(&d, &source, &t, 100, 100)
                .pixmap
                .pixel(px, py)
                .unwrap()
        };
        assert_eq!(pixel("fill", 0., 0., 50, 50).red(), 245);
        assert_eq!(pixel("fill", 1., 0., 50, 50).blue(), 245);
        assert_eq!(pixel("fit", 0., 1., 20, 65).red(), 245);
        assert_ne!(pixel("fit", 0., 0., 20, 65).red(), 245);
        assert_eq!(pixel("center", 0.5, 0.5, 59, 50).blue(), 245);
        assert_ne!(pixel("center", 0.5, 0.5, 60, 50).blue(), 245);
    }
}
