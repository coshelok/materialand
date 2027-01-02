# All apps and search on the Android desktop

## Design references

Google’s [Pixel instructions for opening apps](https://support.google.com/pixelphone/answer/2781964?hl=en)
put browsing, typing, shortcuts and task switching in the same workflow.
The public [Launcher3 Android 16 container](https://android.googlesource.com/platform/packages/apps/Launcher3/+/refs/heads/android16-release/src/com/android/launcher3/allapps/ActivityAllAppsContainerView.java)
links an alphabet popup to the fast scroller and varies header protection
with scroll distance. These are implementation references. The proprietary
Pixel Launcher can differ. The [Compose Material 3 list implementation](https://github.com/androidx/androidx/blob/androidx-main/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/ListItem.kt)
provides the model for connected list geometry.

Materialand keeps a top search field and the Apps, Windows and Settings
destinations within reach on a 1920 × 1080 desktop. The field uses the same
baseline and insets when a user starts typing. The magnifier gains a filled
background, the field gains an outline and the clear button keeps a larger
target than the glyph. The scope buttons contract during a press. Moving
the keyboard selection adds an outline to the tile. At 1920 × 1080 the
wide Android sheet opens below the status area, 1620 px wide, with five
complete app rows. The leading corners and the top inset leave a strip
of the wallpaper visible.

## Rendering and input

- The empty query displays the app grid. As the user drags the alphabet
  index, a large copy of the active letter appears beside the pointer. The
  selected tile, scroll offset and bubble come from the same catalog index.
  The bubble fits even a two-letter list. Releasing removes it immediately.
- A two-pixel edge under the fixed header gains opacity across the first
  field-height of scroll. Its raster key excludes the scroll offset.
  The search scrollbar tracks the results column on wide screens.
- Adjacent matches of a single type share small inner corners. The ends
  of each run keep larger corners. Sorting and keyboard positions remain
  unchanged. The cache key includes both corner radii. Scrolling past an
  edge of the viewport leaves the group intact.
- A press during an opening or reversed gesture previously drew a second
  copy over the cached tile at full scale and opacity. Press feedback now
  replaces that tile before the existing GPU crop, reveal and placement.
  The separate CPU path for circular theme masks still composites the
  interaction into the mask raster.

## Verification

Run the following from the repository root.

```sh
cargo test --locked --offline -- android::drawer launcher_ feedback_for_a_partially_visible_tile drawer_
MATERIALAND_PREVIEW_LANGUAGE=ru MATERIALAND_PREVIEW_SCENE=apps,search,empty cargo test --locked --offline -- --ignored write_android_previews
MATERIALAND_ANDROID_FIXTURE=1 cargo test --locked --offline -- --ignored android_search_typing_cpu --nocapture
```

The focused suite passed 37 tests. It skips the separate CPU probe and a
native Wayland client test. The additional regressions exercise mixed
result types, hit testing at curved corners, two-letter and long indexes,
reuse of the scrolled header, and the same cropped pose and opacity when
pressing a partially revealed row. Strict Clippy passed.

At 1920 × 1080 the Russian and English renderer fixtures showed an aligned
field and selected row, the first Russian Settings match with an Enter
indicator and distinct joins between adjacent results. The English query
`co` interleaves applications and settings. The Russian query `цвет`
shows three adjacent settings. Empty results leave generous space below
the controls. Inspect the fixtures under `target/visual-audit/android-{apps,search,empty}-{light,dark}.png`.
An additional English run is under `target/android-experience/drawer-en/target/visual-audit/`.
The fixtures contain test entries and client metadata.

The debug CPU probe ran with 168 test apps and the Full HD layout. It
measured query edits plus scene preparation for 80 warm operations.
The median was 439 µs, p95 was 580 µs and p99 was 607 µs. The first
two edits in the initial pass took 21.785 ms and 17.381 ms respectively.
Other development tasks were active. The log is at
`target/android-experience/drawer-cpu.log`. This probe excludes GPU upload,
presentation and physical input latency.

In a nested session with a real catalog, hold the drawer halfway, reverse
the drag and press a visible tile while it settles. Check the index against
letters near both ends. Try a short query, change scope, use arrow keys,
clear it and return to Home. Repeat with Reduced motion. Visual fidelity,
input latency and physical refresh behavior require this separate review.
