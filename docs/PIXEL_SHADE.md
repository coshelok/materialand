# Quick Settings and the notification column

## Visual review

The starting point was a nested 1920 × 1080 session. In the empty column a
small grey line floated in a field of background. At zero volume the rail
showed a sliver of fill next to the handle. The 1920 × 1080 renderer previews
also showed visibly softer captions on compact tiles than on wide tiles.
The session is useful for judging the original composition. The revised
preview PNGs use renderer fixtures and cannot establish gesture feel,
latency or hardware support.

[Google's Expressive introduction](https://blog.google/products-and-platforms/platforms/android/material-3-expressive-android-wearos-launch/)
describes customizable Quick Settings and neighboring notifications responding
to dismissal. [AOSP BrightnessSlider](https://android.googlesource.com/platform/frameworks/base/%2B/9b4fcde939472adb8816e202f4a7b97c639492bc/packages/SystemUI/src/com/android/systemui/brightness/ui/compose/BrightnessSlider.kt)
has distinct icon, track and interaction state. The [Compose Material 3 slider](https://github.com/androidx/androidx/blob/androidx-main/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Slider.kt)
separates thumb clearance from outside and inside corner sizes. These guided
the desktop implementation. Materialand retains a dedicated mute target and
direct mouse control with a persistent percentage.

[AOSP's notification stack](https://android.googlesource.com/platform/frameworks/base/%2B/52ebab8ffdc4/packages/SystemUI/src/com/android/systemui/statusbar/notification/stack/NotificationStackScrollLayout.java)
can change empty-state wording when notifications are suppressed.
Materialand keeps incoming messages during quiet mode. The empty state
therefore reports quiet mode explicitly without claiming any messages were
hidden. The empty state uses a scalloped symbol on the blurred backdrop.
Populated cards share headers within groups. See the [notification review](NOTIFICATION_MOTION.md)
for the nested checks with a private notification service.

## What changed

- The pencil opens the [tile editor](QUICK_SETTINGS.md) in place.
  The nested 1080p session covered drag reordering, size changes and
  reversal, hide and restore, cancellation, a single remaining tile,
  both themes, one to three columns and the single-panel bell. A subsequent
  launch read the order saved in the temporary profile. During the first
  review several labels passed across each other on a row change. The
  current transition leaves only horizontal neighbours moving across a row.
- Each level still has one exact input value per position. Its handle
  now sits between two independent track segments. Tight inner radii,
  rounded outer caps and a tonal inactive segment separate the handle
  from the fill. Zero volume has no left segment. The muted level remains
  adjustable. Unavailable devices have a text label and no apparent value.
- At rest the compact control bounds are integer pixels. Both the renderer
  and hit testing use the same individually rounded edges. A nominal
  157.5-pixel column can alternate between 157 and 158 pixels without
  stretching glyphs. The two panel bounds use integer coordinates at rest
  for the same reason. Scrolling retains fractional motion.
- Tile corners respond to pressure as well as state. On/off text uses
  actual state instead of the animated color. Against a transitioning fill,
  ink uses a contrasting endpoint or a neutral fallback to avoid washing
  out at the midpoint. The test samples the base colors before state
  overlays, antialiasing and composition.
- Empty, quiet and unavailable notification states have different text and
  symbols. The illustration fits between the header and footer and drops
  away at small sizes. An empty column skips allocation of the temporary
  full-column list surface. The management button groups icon and label.

## Reproduce

```sh
cargo test --locked --offline -- shade notification
MATERIALAND_PREVIEW_LANGUAGE=ru MATERIALAND_PREVIEW_SCENE=shade,empty-shade \
  cargo test --locked --offline write_android_previews -- --ignored
```

Inspect `target/visual-audit/android-{shade,empty-shade}-{dark,light}.png`.
The focused run on 2027-01-01 passed 35 checks and skipped four opt-ins.
The new tests cover matching the rail to the pointer at zero and both
extremes, all nine palette variants in both modes during a tile transition,
and shared tile geometry at 320, 717, 913, 1366 and 1920 logical pixels.
These are software checks. Additional Russian renderer previews at 320 × 640
and 913 × 640 showed the narrow rail and the two-column layout. At 913 × 640
the header and notification text initially blurred due to fractional column
widths. Rounding the shared panel bounds removed that blur in the repeat
capture. The 913 × 410 attempt stopped before opening the shade in the
separate Home preview raster helper. Recheck that fixture after its fix.

For interactive acceptance open the nested shade by the status strip.
Check a real empty column and a populated column separately. Move over
the compact tile labels, press, reverse and release outside. Try keyboard
focus, narrow layouts and a saved larger type scale. Test a real audio
device and brightness control only with permission to change those
devices. Inspect thumb position, command failure and confirmed readback.
