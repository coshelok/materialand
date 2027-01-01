//! Palette seed decoding.
use super::*;
pub fn parse_seed(raw: &str) -> Option<u32> {
    let trimmed = raw.trim().trim_start_matches('#');
    let digits = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if digits.is_empty() || digits.len() > 8 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    // A six-digit value carries no alpha; make it fully opaque.
    Some(if digits.len() <= 6 {
        0xff00_0000 | value
    } else {
        value
    })
}

fn argb_to_u32(argb: Argb) -> u32 {
    ((argb.alpha as u32) << 24)
        | ((argb.red as u32) << 16)
        | ((argb.green as u32) << 8)
        | argb.blue as u32
}

/// Retain one premultiplied image and its Material seed, shared by snapshots.
#[derive(Debug, PartialEq)]
pub struct WallpaperImage {
    pub pixels: tiny_skia::Pixmap,
    pub seed: u32,
}

impl WallpaperImage {
    pub fn load(path: &Path) -> std::io::Result<Self> {
        use image::{ImageDecoder, ImageReader, Limits};
        use std::{
            fs::OpenOptions,
            io::{BufReader, Error, Read},
            os::unix::fs::OpenOptionsExt,
        };
        const MAX_BYTES: u64 = 32 * 1024 * 1024;
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)?;
        let info = file.metadata()?;
        if !info.is_file() || info.len() > MAX_BYTES {
            return Err(Error::other("Choose a local image up to 32 MiB"));
        }
        let mut bytes = Vec::new();
        BufReader::new(file)
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(Error::other("Image grew beyond 32 MiB"));
        }
        let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
        if !matches!(
            reader.format(),
            Some(image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP)
        ) {
            return Err(Error::other("Choose a PNG, JPEG or WebP wallpaper"));
        }
        let mut limits = Limits::default();
        limits.max_image_width = Some(16384);
        limits.max_image_height = Some(16384);
        limits.max_alloc = Some(192 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = reader.into_decoder().map_err(Error::other)?;
        let (w, h) = decoder.dimensions();
        if w == 0
            || h == 0
            || u64::from(w) * u64::from(h) > 32_000_000
            || decoder.total_bytes() > 160 * 1024 * 1024
        {
            return Err(Error::other("Image exceeds the wallpaper pixel budget"));
        }
        let orientation = decoder.orientation().map_err(Error::other)?;
        let mut image = image::DynamicImage::from_decoder(decoder).map_err(Error::other)?;
        image.apply_orientation(orientation);
        let preview = material_colors::image::Image::new(image.thumbnail(96, 96).into_rgba8());
        let seed = argb_to_u32(material_colors::image::ImageReader::extract_color(&preview));
        if image.width().max(image.height()) > 4096 || w * h > 9_000_000 {
            let (width, height) = if image.width() >= image.height() {
                (4096, 2160)
            } else {
                (2160, 4096)
            };
            image = image.thumbnail(width, height);
        }
        let mut rgba = image.into_rgba8();
        let size = tiny_skia::IntSize::from_wh(rgba.width(), rgba.height())
            .ok_or_else(|| Error::other("Invalid image dimensions"))?;
        for pixel in rgba.pixels_mut() {
            let alpha = u16::from(pixel[3]);
            for c in &mut pixel.0[..3] {
                *c = ((u16::from(*c) * alpha + 127) / 255) as u8;
            }
        }
        let pixels = tiny_skia::Pixmap::from_vec(rgba.into_raw(), size)
            .ok_or_else(|| Error::other("Invalid image buffer"))?;
        Ok(Self { pixels, seed })
    }
}

#[cfg(test)]
pub fn seed_from_wallpaper(path: &Path) -> Option<u32> {
    WallpaperImage::load(path).ok().map(|image| image.seed)
}
