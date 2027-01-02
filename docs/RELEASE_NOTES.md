# Materialand 0.11.0-rc2

Pixel-inspired desktop refresh — second release candidate. Not a stable release.

- Home: gesture-linked page indicator, hover navigation, long-press menu and
  quick wallpaper selection; native transitions into Home settings.
- Quick settings: reorder, resize, hide and restore tiles in the shade;
  changes are committed only on confirmation. Keyboard navigation is supported.
- Notifications: grouped cards, reversible expand/collapse, staggered clear,
  app notification dots and distinct empty/quiet states.
- System UI: Android-style battery silhouette, refined sliders and
  checked/pressed states, separately cached taskbar artwork.
- Improved window, drawer and overlay transitions; background preparation of
  wallpaper thumbnails and more consistent input ownership.
- Fixed reverse Alt+Tab direction with XKB Alt+Shift layout switching.

Validation: 428 active tests and 31 opt-in Wayland, software EGL and
private D-Bus tests passed, including reverse Alt+Tab on us,ru with
grp:alt_shift_toggle. Strict Clippy and formatting passed. The preview
gallery was regenerated at 1920 × 1080. The locked optimized release build
and isolated staged installation passed; the binary reports 0.11.0-rc2.
The new interaction walkthrough uses sampled nested-session frames.

Experimental limitations: one output at scale 1, native Wayland only, no
secure session lock or touchscreen support. Direct DRM startup, physical
gestures, hardware services and real GPU frame pacing remain unverified.

[Installation](INSTALLATION.md) · [Controls](USAGE.md) · [Validation](VALIDATION.md)

---

# Materialand 0.11.0-rc1

Pixel-inspired desktop refresh — release candidate. Not a stable release.

- Refreshed Home, adaptive artwork, Google Sans typography, Material Symbols
  Rounded and original Bloom wallpapers.
- Reworked quick settings, notifications, style and app-drawer surfaces, with
  more continuous gestures, motion and window transitions.
- Editable Home widget board, custom widget definitions and updated settings.
- Fixed stale dock/search geometry on resize, duplicate AIMP catalog entries,
  identical Telegram/Discord fallback icons, wallpaper label contrast and
  alphabet-index legibility.
- Retained legacy layouts and existing shortcuts.

The preceding build passed 405 automated tests (47 ignored). The release
candidate remains experimental. Direct DRM startup, physical gestures,
hardware compatibility, full live window behavior and animation performance
still need verification. XWayland and multi-monitor support are not implemented.

[Installation](INSTALLATION.md) · [Controls](USAGE.md) · [Validation](VALIDATION.md)

---

# MateriaLand 0.10.0

Android Workspace Update. This release refines the Android desktop introduced
in 0.9.0, with a more interactive Home, quick controls and native window carousel.

- Home: combined search and favorites on wide displays, focus timer and media
  widgets, interactive calendar, wallpaper previews, clock styles and colors.
- All apps: reversible sheet motion, changing corner radius, staged cached rows
  and direct scrolling between icons.
- Quick controls: separate volume and brightness sliders, radio toggles and
  detail pages, Night light, Do not disturb, Reduce motion and Style actions.
- Recents: swipeable live window previews, preserved client aspect ratios,
  split pairing, side swaps and task closing.
- Validation: shorter display geometry and gesture ownership regressions;
  automated nested Wayland sessions with two GTK clients, plus Full HD
  renderer previews and a motion sample.

The legacy desktop layouts remain selectable. Direct DRM startup, physical
laptop gestures, brightness and audio hardware still require on-device checks.
XWayland and multi-monitor layouts are not implemented.

[Installation](INSTALLATION.md) · [Controls](USAGE.md) · [Validation](VALIDATION.md)

---

# MateriaLand 0.9.0

Android on PC Update. The new Android-inspired shell is the default, with the
existing Rust/Smithay Wayland compositor and native Linux applications.

- Home: adaptive Horizon, Bloom and tonal wallpapers, digital or analog clock,
  favorites, search, floating dock and adaptive app icons. Improved label
  contrast on bright wallpaper.
- Navigation: Back, Home and Recents buttons or a gesture handle, direct
  pointer gestures, shortcut dragging and keyboard equivalents.
- All apps: alphabet index, instant scoped search across apps, windows and
  settings, live localized XDG catalog and hold actions.
- Windows: Alt+Tab with previews, improved server-side frames, restore under the
  pointer, keyboard split management and coalesced resize requests.
- Control center: separate notification and quick-control columns on wide
  screens, independent brightness and volume sliders, device selection,
  MPRIS controls and swipe-to-dismiss notifications. Availability depends on
  installed Linux services and hardware.
- Configuration: schema 3, migration backup, preserved favorites and Home
  positions, and selectable Smart Dock, tablet and classic layouts.

This is an experimental release checkpoint. Native Wayland apps are supported;
XWayland and multi-monitor layouts are not implemented. Physical-device checks,
interactive motion acceptance and further Recents refinements remain open.
The documented 1920 × 1080 renderer previews use fixture data.

[Installation](INSTALLATION.md) · [Controls](USAGE.md) · [Validation](VALIDATION.md)

---

# MateriaLand 0.8.0

Desktop Experience Update. This release builds on the Smart Dock desktop from
0.7.0 with faster navigation, search, media and notification controls, and
direct access to running windows and application actions.

## Navigation and app menus

Selecting an app from its pin, home shortcut or launcher entry returns its most
recently used window, including after Home; other windows of that app stay
reachable separately. Back moves one layer at a time through shell panels, and
a horizontal three-finger swipe switches between the last two tasks. An app
context menu now lists its declared `.desktop` actions and open windows in
recent-use order; choosing a window restores it when minimized.

## Search

The launcher searches app names, open-window titles and Settings pages. Results
are typed targets: choosing a window restores and focuses it, while choosing a
setting opens that page. An empty query remains the app-only drawer.

## Shade, sound and media

The Sound tile lists playback devices and confirms the new default reported by
the audio server. The shade shows the active MPRIS player with previous,
play/pause and next controls; it stops querying while hidden. Notifications now
support actions, grouping by app, collapse/expand and quiet mode (Do Not
Disturb). Messages received in quiet mode are retained and are included by
Clear all. Settings can reorder or hide Smart Dock tiles and tray items.

## Motion and appearance

Ripples, window entrances and shell panels share one analytic spring integrator.
Entrances can rebound before settling exactly at client size, and reduced motion
still settles immediately. New configuration uses the system palette names;
existing `palette_source = "dms"` and `dms_mode` values are read and migrated on
the next save. The new `smart_dock.tiles` list controls quick-setting order and
visibility.

## Compatibility and limits

Older `[easing]`, `motion.theme_duration` and `motion.reveal_duration` keys remain
readable but no longer drive animation. The release passed 271 default tests and
separate opt-in Wayland/D-Bus and EGL tests. Physical touchpad gestures, audio
switching, direct DRM startup and logout from a local TTY still need checks on
the target laptop. [Validation details](VALIDATION.md)

---

# MateriaLand 0.7.0

Smart Dock is the new default desktop. Inspired by Bliss OS, it puts the app menu and pinned or running apps at the left of the taskbar, with system controls and the calendar on the right. The desktop clock opens the calendar only when you click its face. The date has its own click target.

## Windows and fullscreen

Resizable applications open maximized above the taskbar. Fullscreen gives the application the entire output. Leaving fullscreen restores the previous window state. Transient dialogs keep their own size. We verified these transitions with a native GTK client at 1920×1080 and 1366×768, including resizing the nested host while the client was running. [Validation details](VALIDATION.md)

## Colors and Settings

The desktop follows the Material color roles and light or dark mode from the system palette export. You can also select a scheme explicitly or use a local seed. An incomplete system export leaves the last valid palette in place.

Open **Settings** from the app menu or quick settings. The searchable settings window replaces the shade's theme switch and circular reveal. It includes taskbar layout and pins, window behavior, shortcuts, motion, notifications, and pages for displays, sound, networking, Bluetooth and power.

## Upgrading from 0.6

The first launch with a schema 1 configuration saves the original as `config.toml.pre-smart-dock` beside `config.toml`. The previous tablet default moves to Smart Dock. An explicitly configured classic desktop stays selected. Choose **Taskbar → Desktop layout** to switch profiles. Existing pins and desktop shortcut positions carry over.

Settings requires Python 3.11 or newer, PyGObject and GTK 4. Device controls depend on the services installed on the PC. In a nested session the host controls the display mode. Physical DRM mode switching and hardware brightness still need verification on a direct seat. [Installation](INSTALLATION.md) · [Configuration](CONFIGURATION.md)
