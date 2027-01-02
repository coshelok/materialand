# README preview assets

The painter previews below use fixture apps and service data, so they must be
described as synthetic previews rather than live Wayland screenshots or evidence
of hardware compatibility. The Settings captures noted below come from a nested
session and are not hardware evidence either.

## Android desktop previews

The RC2 previews use a 1920 × 1080 canvas, English shell labels and
sample apps, window contents, notifications and device readings. They
illustrate the layout and animation. They cannot establish hardware
compatibility, input latency or frame rates on a real desktop.

| Scene | Preview |
| --- | --- |
| Home with Bloom | [Light](android-home-light.jpg) · [Dark](android-home-dark.jpg) |
| All apps and search | [Light drawer](android-apps-light.jpg) · [Dark drawer](android-apps-dark.jpg) · [Search results](android-search-dark.jpg) |
| Control center | [Dark quick settings](android-shade-dark.jpg) · [Light quick settings](android-shade-light.jpg) · [Light style](android-colors-light.jpg) · [Dark style](android-colors-dark.jpg) |
| Recents | [Window carousel and split controls](android-recents-dark.jpg) · [Split screen](android-split-dark.jpg) |
| Power | [Session actions](android-power-light.jpg) · [Restart confirmation](android-power-confirm-dark.jpg) · [Nested window](android-power-nested-dark.jpg) |
| Calendar | [Date picker and idle focus timer](android-calendar-dark.jpg) |
| Animation | [RC2 interaction walkthrough (14 seconds, sampled nested-session frames)](android-rc2-interactions.mp4) · [RC1 renderer animation (9 seconds)](android-motion.mp4) |

Run these commands from the repository root. The first writes light and
dark PNGs to `target/visual-audit/`. The second samples the shell's springs
at 30 frames per second and writes `target/visual-audit/android-motion.mp4`.
The video generator uses Full HD directly and needs
FFmpeg with libx264.

```sh
MATERIALAND_PREVIEW_TRACK_BUFFERS=1 MATERIALAND_PREVIEW_SIZE=1920x1080 MATERIALAND_PREVIEW_LANGUAGE=en \
  MATERIALAND_PREVIEW_SCENE=home,calendar,apps,search,shade,colors,recents,power,power-confirm,power-nested,split \
  cargo test --locked write_android_previews -- --ignored --test-threads=1
MATERIALAND_PREVIEW_TRACK_BUFFERS=1 MATERIALAND_PREVIEW_LANGUAGE=en cargo test --release --locked write_android_motion_preview -- --ignored --test-threads=1
```

The repository copies use JPEG and a smaller H.264 encode. To produce
these versions locally in the same output directory, run

```sh
cd target/visual-audit
for scene in home-light home-dark calendar-dark apps-light apps-dark search-dark shade-dark shade-light colors-light colors-dark recents-dark power-light power-confirm-dark power-nested-dark split-dark; do
  ffmpeg -i "android-${scene}.png" -frames:v 1 -q:v 2 -pix_fmt yuvj444p "android-${scene}.jpg"
done
ffmpeg -i android-motion.mp4 -an -c:v libx264 -crf 28 -preset slow \
  -pix_fmt yuv420p -movflags +faststart android-motion-small.mp4
```

## RC2 nested-session captures

[Quick settings editor](android-tile-editor-dark.jpg) (int35) and
[Home long-press menu](android-home-menu-dark.jpg) (int36) use the
1920 × 1080 private nested test session with Russian labels. They illustrate
the latest interaction surfaces, not direct DRM or performance measurements.
The RC2 walkthrough uses selected frames from int36-screen, int35-hide and
int30b-quiet with shortened holds; it is not continuous capture or FPS evidence.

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

The PNGs are written to `target/visual-audit/`.

## Earlier Smart Dock and tablet captures

The [0.10.0 image archive](https://github.com/coshelok/materialand/tree/v0.10.0/docs/images) retains the older examples and the tablet animation.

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
