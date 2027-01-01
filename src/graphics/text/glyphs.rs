//! Raster.
use super::*;

const MASK_BUDGET: usize = 8 * 1024 * 1024;
const MAX_GLYPHS: usize = 8192;

impl Fonts {
    pub fn icon(&self, name: &str) -> Option<char> {
        self.icon_codepoints.get(name).copied()
    }

    pub(super) fn font(&self, kind: FontKind) -> &Typeface {
        match kind {
            FontKind::Regular => &self.regular,
            FontKind::Medium => self.medium.as_ref().unwrap_or(&self.regular),
            FontKind::Bold => self
                .bold
                .as_ref()
                .or(self.medium.as_ref())
                .unwrap_or(&self.regular),
            FontKind::Icon => self.icons.as_ref().unwrap_or(&self.regular),
            FontKind::Clock => self
                .clock
                .as_ref()
                .or(self.medium.as_ref())
                .unwrap_or(&self.regular),
        }
    }

    pub(super) fn rasterize(&mut self, kind: FontKind, ch: char, px: u16) -> &Glyph {
        if !self.cache.contains_key(&(kind, ch, px)) {
            let mut font = &self.font(kind).raster;
            if kind != FontKind::Icon && font.lookup_glyph_index(ch) == 0 {
                font = &self.regular.raster;
                if let Some(other) = self
                    .fallback
                    .as_ref()
                    .filter(|_| font.lookup_glyph_index(ch) == 0)
                {
                    font = &other.raster;
                }
            }
            let glyph = if kind != FontKind::Icon && px <= 28 {
                Glyph::small(font, ch, px)
            } else {
                let (metrics, coverage) = font.rasterize(ch, px as f32);
                Glyph {
                    width: metrics.width,
                    height: metrics.height,
                    xmin: metrics.xmin,
                    ymin: metrics.ymin,
                    advance: metrics.advance_width,
                    coverage,
                    half: Vec::new(),
                }
            };
            // Arbitrary client titles and changing text scales must not
            // accumulate mask pairs indefinitely, including empty glyphs.
            let bytes = glyph.coverage.len() + glyph.half.len();
            if self.mask_bytes + bytes > MASK_BUDGET || self.cache.len() >= MAX_GLYPHS {
                self.cache.clear();
                self.mask_bytes = 0;
            }
            self.mask_bytes += bytes;
            self.cache.insert((kind, ch, px), glyph);
        }
        self.cache.get(&(kind, ch, px)).unwrap()
    }

    pub(super) fn line_metrics(&self, kind: FontKind, px: f32) -> (f32, f32) {
        match self.font(kind).raster.horizontal_line_metrics(px) {
            Some(m) => (m.ascent, m.descent),
            None => (px * 0.8, -px * 0.2),
        }
    }

    pub fn ascent(&self, kind: FontKind, px: f32) -> f32 {
        self.line_metrics(kind, px).0
    }
}

impl Glyph {
    // At caption sizes a full pixel can be most of a letter's side bearing.
    // Integrate the same mask on two horizontal grids at cache fill time.
    fn small(font: &Font, ch: char, px: u16) -> Self {
        let (m, bitmap) = font.rasterize(ch, px as f32 * 2.);
        let left = m.xmin.rem_euclid(2) as usize;
        let bottom = m.ymin.rem_euclid(2) as usize;
        let width = (m.width + left).div_ceil(2);
        let height = (m.height + bottom).div_ceil(2);
        let top = height * 2 - bottom - m.height;
        let mask = |phase: usize| {
            let stride = width + phase;
            let mut out = vec![0u16; stride * height];
            for (row, data) in bitmap.chunks(m.width.max(1)).enumerate() {
                let start = (row + top) / 2 * stride;
                for (col, &value) in data.iter().enumerate() {
                    out[start + (col + left + phase) / 2] += u16::from(value);
                }
            }
            out.into_iter()
                .map(|value| ((value + 2) / 4) as u8)
                .collect()
        };
        Self {
            width,
            height,
            xmin: m.xmin.div_euclid(2),
            ymin: m.ymin.div_euclid(2),
            advance: m.advance_width / 2.,
            coverage: mask(0),
            half: mask(1),
        }
    }
}
