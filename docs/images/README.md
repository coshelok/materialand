# README preview assets

The painter previews below use fixture apps and service data, so they must be
described as synthetic previews rather than live Wayland screenshots or evidence
of hardware compatibility. The Settings captures noted below come from a nested
session and are not hardware evidence either.

## Android 0.9.0 previews

The Android Home, shade, app drawer and search JPGs are Full HD synthetic
renderer frames, compressed for the repository. Generate originals with
`cargo test --locked write_android_previews -- --ignored --nocapture`.
They are not hardware acceptance evidence.

## Windows and Alt+Tab

`windows-light.png` and `switcher-dark.png` are native-pixel crops of
1920 × 1080 Smart Dock compositions. The window strips, titlebars,
picker, icons and wallpaper come from the compositor's painters. The
four client canvases and the landscape illustration are generated test
data. They show how content fits in the shell. They do not demonstrate
application compatibility. Generate both palettes and the full frames
in `target/visual-audit/` with

```sh
MATERIALAND_SAVE_PREVIEWS=1 cargo test --locked windows_full_hd_visual_regression
```

## Smart Dock launcher

`launcher-grid-light.png` and `launcher-search-dark.png` are crops of
the settled 640 × 620 launcher on a 1920 × 1080 layout. The visual test
composites native-size buffers over a plain backdrop with synthetic entries
and bundled fallback glyphs. It checks both palettes and the empty state.
Generate all six previews locally with

```sh
MATERIALAND_SAVE_PREVIEWS=1 cargo test --locked launcher_full_hd_visual_regression
```

The PNGs are written to `target/visual-audit/`. Only the two files named
above are used in the overview.

## Current README captures

`smart-dock-home.png` is a synthetic Smart Dock preview. `smart-dock-settings.png`
and `smart-dock-tiles.png` are nested-session Settings captures from the 0.8.0
validation pass; they show the Appearance page and the ordered quick-setting
tiles. `shade-motion.gif` remains a synthetic painter animation.

| Asset | Source under `target/visual-audit/` |
| --- | --- |
| `home-light.png` | `materialand-tablet-light-1280-home.png` |
| `shade-dark.png` | `materialand-tablet-dark-1280-shade.png` |
| `shade-motion.gif` | `expressive-shade.mp4`, converted to a looping GIF |

Regenerate the sources from the repository root:

```sh
cargo test --release --locked --offline write_tablet_design_previews -- --ignored --nocapture
cargo test --release --locked --offline write_expressive_motion_previews -- --ignored --nocapture
```

Copy the two PNG files to this directory. Generate the GIF with ffmpeg:

```sh
ffmpeg -v error -i target/visual-audit/expressive-shade.mp4 \
  -filter_complex '[0:v]split[a][b];[a]palettegen=max_colors=128[p];[b][p]paletteuse=dither=bayer:bayer_scale=3' \
  -loop 0 -y docs/images/shade-motion.gif
```

The GIF demonstrates top-down expansion, staged content opacity, bounded rebound,
and reversal during closing. The motion generator also writes
`expressive-shade-gesture.mp4`: a scripted drag, hold and reverse using the shell's
progress API. Actual input events are covered separately by gesture regressions.
It is not a frame-pacing benchmark. Keep the static previews available so the
README remains useful without playing the animation.
