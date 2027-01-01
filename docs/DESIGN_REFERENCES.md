# Desktop and Material references

## Android workspace on PC, 2026-12-31

The [UX review](UX_REVIEW.md) compares the incoming working tree and the
current one with the September 2025 Pixel Drop, the Bliss OS xylobium-x86
documentation and independent Smart Dock 1.15.0. See the implementation
notes for [Quickstep and window motion](WINDOW_MOTION.md),
[SystemUI and notifications](NOTIFICATION_MOTION.md) and
[dual shade and personalization](QUICK_SETTINGS.md). The references below
are historical.

## Smart Dock desktop — 2026-12-01

Bliss OS documents Smart Dock as a selectable default for desktop builds. The project uses that launcher as the reference for desktop navigation. The application menu opens above the left end of the taskbar, the calendar and quick settings above the system tray. Pixel-style clock geometry remains a desktop widget. The palette comes from the user's system palette export. [Bliss OS launcher options](https://docs.blissos.org/configuration/configuration-through-command-line-parameters/) · [Smart Dock screenshot](https://github.com/axel358/smartdock/blob/main/fastlane/metadata/android/en-US/images/phoneScreenshots/1.png)

## Earlier research — 2026-11-11

This checkpoint records the PixelOS research. Visual parity still needs a
comparison against version-matched screenshots.
Existing implementation and Full HD previews remain available.

## Distinguish the references

[PixelOS](https://github.com/PixelOS-AOSP) is an AOSP ROM project aiming to provide
the Pixel experience. Its website was inaccessible during this research. Google
Pixel Tablet's September 2025 interface is a separate, explicitly dated reference:
[Google's release announcement](https://blog.google/products-and-platforms/devices/pixel/september-2025-pixel-drop/).

The [official tablet illustration](https://storage.googleapis.com/gweb-uniblog-publish-prod/original_images/Pixel_Tablet_Material-Expressive_04.png)
is indexed and linked by Google. Image-search descriptions identify left-hand
quick controls and right-hand notifications with reply/read actions. They are
not pixel measurements. The tools still did not expose the actual raster for
visual inspection; local fetching failed DNS resolution.

## Documented Pixel interaction requirements

Google describes spring motion, neighboring notifications responding to a drag,
and a subtly blurred shade background. It also names recents dismissal, volume
interaction and shade movement as parts of this motion system.
[Primary design announcement](https://blog.google/products-and-platforms/platforms/android/material-3-expressive-android-wearos-launch/).

Implications for MateriaLand, not claims of implementation:

- Review the current opaque shade backdrop against the reference blur/depth.
  Faster opacity fixed overlapping text but did not establish Pixel fidelity.
- Animate notification displacement during dragging and stack reflow; sequential
  shade entry alone does not satisfy the documented interaction.
- Compare interrupted gestures as well as settled screenshots. A spring constant
  or synthetic movie cannot demonstrate matching real-device motion.

## Material theme source reference

The [original repository](https://github.com/AvengeMedia/DankMaterialShell) now
redirects to Dux Shell. Keep the inspected **v1.6.2** source separate from
current Dux screenshots when making comparisons.

[Theme.qml at v1.6.2](https://raw.githubusercontent.com/AvengeMedia/DankMaterialShell/v1.6.2/quickshell/Common/Theme.qml)
provides these logical-unit defaults/fallbacks; settings can override them:

| Property | Source value |
| --- | --- |
| Spacing scale | 2, 4, 8, 12, 16, 24 |
| Text sizes at scale 1 | 12, 14, 16, 20 |
| Bar height / standard icon | 48 / 24 |
| Corner-radius fallback | 12 |
| Spatial motion durations, fast/default | 350 / 500 ms |
| Expressive effects duration | 200 ms |
| State opacity, hover/focus/press/drag | 0.08 / 0.12 / 0.12 / 0.16 |

These are not measured Full HD pixels or a universal animation prescription.
The reference shell has its own desktop composition and configurable appearance.
Compare the corresponding component sources and version-matched screenshots
before applying any of the values to the tablet layout.

## Verification boundary

This pass inspected online documentation and theme source, and updated research
notes only. No production code, installed configuration, binary, or session was
changed. No tests were needed for this documentation-only checkpoint.
