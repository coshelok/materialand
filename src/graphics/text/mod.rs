use std::collections::HashMap;
use std::path::{Path, PathBuf};

use fontdue::{Font, FontSettings};

use crate::style::TextStyle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontKind {
    Regular,
    Medium,
    Bold,
    Icon,
    #[serde(skip)]
    Clock,
}

struct Glyph {
    width: usize,
    height: usize,
    xmin: i32,
    ymin: i32,
    advance: f32,
    coverage: Vec<u8>,
    half: Vec<u8>,
}

struct Typeface {
    raster: Font,
    layout: Option<owned_ttf_parser::OwnedFace>,
}

pub struct Fonts {
    regular: Typeface,
    medium: Option<Typeface>,
    bold: Option<Typeface>,
    icons: Option<Typeface>,
    clock: Option<Typeface>,
    fallback: Option<Typeface>,
    icon_codepoints: HashMap<String, char>,
    pairs: HashMap<(FontKind, char, char), f32>,
    mask_bytes: usize,
    cache: HashMap<(FontKind, char, u16), Glyph>,
}

mod blending;
mod discovery;
mod glyphs;
mod kerning;
mod loading;
mod painting;
use blending::*;
pub(crate) use discovery::font_search_roots;
use discovery::*;
#[cfg(test)]
mod tests;
