//! Horizontal pair advances for the shell's left-to-right text.
use super::*;
use owned_ttf_parser::{
    gpos::{PairAdjustment, PositioningSubtable},
    AsFaceRef, GlyphId, Tag,
};

// A title or notification can supply arbitrary pairs. Bound positive and
// negative cache entries together and share them across all point sizes.
const PAIR_LIMIT: usize = 8192;

impl Fonts {
    /// Tracking and pair adjustment between adjacent characters. The same
    /// gap also applies across separately measured graphemes and an ellipsis.
    pub(crate) fn text_gap(
        &mut self,
        style: TextStyle,
        left: Option<char>,
        right: Option<char>,
    ) -> f32 {
        let Some((a, b)) = left.zip(right) else {
            return 0.;
        };
        if style.kind == FontKind::Icon {
            return style.tracking;
        }
        let key = (style.kind, a, b);
        let adjustment = match self.pairs.get(&key) {
            Some(&v) => v,
            None => {
                let v = self.font(style.kind).kern_em(a, b);
                if self.pairs.len() >= PAIR_LIMIT {
                    self.pairs.clear();
                }
                self.pairs.insert(key, v);
                v
            }
        };
        style.tracking + adjustment * style.size.max(1.).floor()
    }
}

impl Typeface {
    fn kern_em(&self, a: char, b: char) -> f32 {
        let left = self.raster.lookup_glyph_index(a);
        let right = self.raster.lookup_glyph_index(b);
        if left == 0 || right == 0 {
            return 0.;
        }
        if let Some(face) = &self.layout {
            let tag = if matches!(a, '\u{400}'..='\u{52f}') || matches!(b, '\u{400}'..='\u{52f}') {
                b"cyrl"
            } else {
                b"latn"
            };
            if let Some(units) = pair_advance(face, tag, GlyphId(left), GlyphId(right)) {
                return units / self.raster.units_per_em();
            }
        }
        self.raster
            .horizontal_kern_indexed(left, right, 1.)
            .unwrap_or(0.)
    }
}

fn pair_advance(
    face: &owned_ttf_parser::OwnedFace,
    script: &[u8; 4],
    left: GlyphId,
    right: GlyphId,
) -> Option<f32> {
    let table = face.as_face_ref().tables().gpos?;
    let language = table
        .scripts
        .find(Tag::from_bytes(script))
        .or_else(|| table.scripts.find(Tag::from_bytes(b"DFLT")))?
        .default_language?;
    let feature = language
        .feature_indices
        .into_iter()
        .filter_map(|index| table.features.get(index))
        .find(|f| f.tag == Tag::from_bytes(b"kern"))?;
    let mut total = 0.;
    for index in feature.lookup_indices {
        let lookup = table.lookups.get(index)?;
        // Within each lookup only the first matching subtable applies.
        for subtable in lookup.subtables.into_iter::<PositioningSubtable>() {
            let PositioningSubtable::Pair(pair) = subtable else {
                continue;
            };
            let Some(i) = pair.coverage().get(left) else {
                continue;
            };
            let records = match pair {
                PairAdjustment::Format1 { sets, .. } => sets.get(i)?.get(right),
                PairAdjustment::Format2 {
                    classes, matrix, ..
                } => matrix.get((classes.0.get(left), classes.1.get(right))),
            };
            if let Some((first, _)) = records {
                total += f32::from(first.x_advance);
                break;
            }
        }
    }
    Some(total)
}
