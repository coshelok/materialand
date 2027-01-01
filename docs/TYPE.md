# Shell text spacing

## What changed

Previously the shell summed the advances of individual characters and rounded
each bitmap position to a whole logical pixel. At common caption sizes a
one-pixel jump can consume most of a side bearing. The effect is particularly
visible in repeated narrow letters. Measuring a title one grapheme at a time
also missed the pair before an ellipsis.

The shell now uses the selected typeface’s OpenType GPOS horizontal pair
advances, explicit glyph pairs and class pairs, with a legacy kern fallback.
Roboto in `assets/fonts` uses GPOS. The parser is the same `owned_ttf_parser`
version already in Cargo.lock through winit. The three bundled faces retain
about 1.5 MiB of backing files to read the tables. Up to 8,192 pair adjustments
are cached independently of size.

One pen calculation supplies width, ink centering and drawing. Tracking is
added between adjacent characters. The launcher applies the same spacing
across grapheme boundaries during truncation and while fitting the end of a
query. For text at 28 logical pixels or smaller the painter keeps horizontal
positions to half a pixel. On a glyph cache miss it integrates a single
double-resolution raster into two grayscale masks. Both have the same baseline
and neither depends on the display’s RGB order. Icons and larger type keep
single masks. Glyph caching clears at 8 MiB of masks or 8,192 entries. The
budget excludes map overhead and font data.

## Verification

Run the following checks after changing a font or its metrics.

```sh
cargo test --locked --offline graphics::text::
cargo test --locked --offline launcher_edits_and_elides_whole_graphemes
cargo test --locked --offline launcher_search_ranks_apps
```

All ten checks passed locally. The advance references below were measured
using the system HarfBuzz library on the actual bundled font files. Shape
each sample with default features and guessed script using `hb_shape`, then
sum horizontal advances in design units. The bundled fonts use 2,048 units
per em. HarfBuzz is only a reference for these measurements.

| Roboto | AV | To | Тема | 11:11 | 07:38 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Regular | 2552 | 2291 | 4940 | 5096 | 5096 |
| Medium | 2611 | 2201 | 4989 | 5199 | 5199 |
| Bold | 2640 | 2217 | 5027 | 5278 | 5278 |

At 16 px in Medium, the pair in “To” takes 1.625 px less space than the
two isolated glyphs. The Cyrillic and clock samples keep their original
advances. The equal totals for the two times are useful when minutes change.

Local type samples in `target/android-experience/type-whole.png` and
`target/android-experience/type.png` exercise whole-pixel and half-pixel
placement with kerning enabled in both. These isolated raster samples
show subtle differences on the 14–16 px Russian lines. Actual wallpaper
contrast, baseline alignment across adjacent icons and readability at
monitor distance need separate inspection in the desktop.

## Limits

The pair implementation targets horizontal Latin and Cyrillic text. Complex
script shaping, mark placement, bidi reordering, variable font axes and
emoji fallback remain open under U27. Client text is rendered by clients.
No frame-time or hardware performance conclusion follows from the checks.
