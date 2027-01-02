# Android quick settings

## Editing the layout

In Android mode, open Quick Settings, then press the pencil or F2.
The [Pixel editor](https://support.google.com/pixelphone/answer/14850259?hl=en)
and [Android 16's resize grip](https://9to5google.com/2025/05/24/android-16-qpr1-quick-settings-customize/)
guided the interaction. The desktop editor opens in the controls column.

- Drag a tile to a new slot. Neighbours move during the drag. The two
  arrows also move the selection by one place.
- Select a switch, then drag its right handle, press the size button or
  tap the selected tile again. Audio and connection tiles stay wide.
- Press minus to hide a tile. Press any available tile to append it.
  At least one tile stays visible. Style keeps its trailing position.
- Tab cycles through visible then hidden actions. Arrow keys move by
  position. Ctrl+arrows reorder, Delete hides and Space or Enter selects,
  restores or resizes.
- Done or Ctrl+Enter applies the draft and queues one preferences update.
  Back, Escape, the close button and tapping outside discard it. Editing
  never sends the corresponding commands to a radio or audio device.

Controls columns under 540 logical pixels wide or 600 high (690 with
one full tile per row) use the scrolling Settings editor instead.
Open Settings → Notifications & controls with `navigation.mode = "android"`.
Drag a visible row by its handle onto another visible row, or use the arrows.
A switch hides or restores each action. Restored actions go to the end.
The order, compact choices and column count each have a separate reset.
Smart Dock retains its own list under the same Settings page in that mode.
The editor writes the regular design configuration. The following example
matches the Android defaults.

```toml
[android]
tiles = ["wifi", "bluetooth", "sound", "dark_mode", "night_light", "quiet", "reduce_motion"]
compact_tiles = ["night_light", "quiet", "reduce_motion"]
tile_columns = 2
```

- Keep at least one tile. Each action can occur once. Only the last four
  switches in the example support compact mode, including while hidden.
  Audio and radio rows need space for state and device details. The Style
  shortcut follows the last tile. Settings remains in the header.
- Choose one to three full columns. Each full tile occupies two half cells.
  The available width can reduce the requested count. Each full column
  needs 190 logical pixels plus its share of gaps and padding.
- In the Android profile, `shade.fullscreen = true` allows side-by-side
  panels above `shade.wide_threshold` when two 320 px panels and the gap fit.
  False selects a centered panel capped at 720 px. Use the bell to open
  notifications on one panel. Sliders stay above the tiles and scroll with
  them on short displays. The fixed header reserves 96 px. Slider height
  is constrained to 40–96 px and slider padding to 18% per side.
- Tab and Shift+Tab traverse configured tiles. Arrows use their displayed
  positions. Enter or Space invokes the focused primary action if visible.
  A short display scrolls to include the active tile, restoring as much
  of the sliders as fits when wrapping back to the start.
  Radio chevrons open details separately. Escape returns from a details page.

## Implementation and checks

`src/shell/layout/panels.rs` computes the slots used for painting, revealing,
pointer routing, scrolling and keyboard navigation. The same packing code
lays out the draft in `src/shell/tile_editor/`. Dragging uses the initial
slot boundaries. Same-row moves retain spring velocity. When a tile wraps
into another row the two ends fade through locally to keep neighbouring
labels clear. A short set of tiles leaves a shorter controls panel.
`shade_frame.rs` keeps
the header and background cached. `quick_settings.rs` reuses a bounded array
of tile buffers indexed by action. Focus, hover, ripple and press feedback
update the affected texture. Status changes can invalidate several textures.
`shade_controls.rs` keeps the two rails in a separate strip. Volume previews
do not confirm a device change. The mute button and volume rail have distinct
rounded hit regions separated by an inert gap. See also
[notification interaction and lifetime](NOTIFICATION_MOTION.md).

```sh
cargo test --locked --offline shade
cargo test --locked --offline android_tile_editor
MATERIALAND_PREVIEW_LANGUAGE=ru MATERIALAND_PREVIEW_SIZE=1920x1080 \
MATERIALAND_PREVIEW_SCENE=shade,empty-shade,audio,colors \
cargo test --locked --offline write_android_previews -- --ignored
```

The renderer writes both themes under `target/visual-audit`. Repeat at
720x420 and 320x640 to inspect scrolling and text fit. These CPU previews
use fixture data. They cannot establish input latency or GPU frame pacing.
The keyboard regression checks zero scroll at 720×480 and the exact minimum
scroll needed to avoid clipping the first row at 720×420. The cache regression
settles the Reduce Motion switch before recording the pre-press keys, so
only one tile is animating during the Wi-Fi press.

## References and limits

The [Bliss OS xylobium-x86 manifest](https://github.com/BlissOS/platform_manifest/blob/xylobium-x86/default.xml)
references Android 17.0.0 r1 and Lineage 24.0. Its
[Dual Shade guide](https://github.com/BlissOS/Documentation/blob/xylobium-x86/docs/using/dual-shade.md)
describes separate floating controls and notification panels opened from the
status area. Materialand uses the extra desktop width for two columns sharing
one reveal and switches to pages on smaller displays.
[Blissify](https://github.com/BlissOS/Documentation/blob/xylobium-x86/docs/using/blissify.md)
groups status and slider controls under Display.
[UI Style](https://github.com/BlissOS/Documentation/blob/xylobium-x86/docs/using/ui-style.md)
separately documents theme packs, the tablet bar and build-dependent Glass
effects for freeform windows. These branch references do not establish which
options shipped in earlier ISOs. The independent
[Smart Dock 1.15.0 release](https://github.com/axel358/smartdock/releases/tag/1.15.0)
documents a redesigned controls panel and optional beta Shizuku integration
for radio and window controls. No competing OS was installed or benchmarked.

The separate Settings editor reorders rows at drop. Relocating media or sliders and
keyboard focus across every header, detail, slider and Style action remain
open. At very narrow widths some style labels still use ellipsis. Hardware
service failures and GTK drag-and-drop need interactive session checks.
