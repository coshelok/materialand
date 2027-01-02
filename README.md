# MateriaLand

An Android-inspired Wayland desktop for Linux, built with Rust and Smithay.
The default Android layout puts search and favorite apps together at the
bottom of Home on wide displays. Swipe up for All apps, pull down for quick
controls and notifications, or use the keyboard to switch between native
Linux windows. Smart Dock, tablet and classic desktop layouts remain selectable.

[![Rust checks and integration tests](https://github.com/coshelok/materialand/actions/workflows/ci.yml/badge.svg)](https://github.com/coshelok/materialand/actions/workflows/ci.yml)

[What's new in 0.11.0-rc2](docs/RELEASE_NOTES.md) · [Install](docs/INSTALLATION.md) · [Controls](docs/USAGE.md) · [Configure](docs/CONFIGURATION.md)

| Android Home | Android control center |
| --- | --- |
| ![Home with a live focus timer, playback controls, search and favorites](docs/images/android-home-light.jpg) | ![Dark control center with sliders, quick settings, media and notifications](docs/images/android-shade-dark.jpg) |

[RC2 interaction walkthrough: Home menu, tile editor and notifications (14 s, sampled nested frames)](docs/images/android-rc2-interactions.mp4) · [RC1 renderer animation (9 s, MP4)](docs/images/android-motion.mp4) · [Dark Home](docs/images/android-home-dark.jpg) · [Light quick settings](docs/images/android-shade-light.jpg)

Start a [focus timer](docs/USAGE.md#home-widgets) on Home and pause it
from the status strip while working. Click the clock to pick a date in
the [calendar](docs/images/android-calendar-dark.jpg) and see how many
days away it is. Right-click or hold the background for quick wallpaper switching, widgets,
and Home settings. Edit and resize quick settings tiles directly in the shade.

| Wallpaper & style | Recents |
| --- | --- |
| ![Light style panel with wallpaper previews, clock choices and color palettes](docs/images/android-colors-light.jpg) | ![Photos centered between two windows with Split screen and Close below](docs/images/android-recents-dark.jpg) |

| Quick settings editor | Home long-press menu |
| --- | --- |
| ![Quick settings editor in a nested session](docs/images/android-tile-editor-dark.jpg) | ![Quick wallpaper selection in a nested session](docs/images/android-home-menu-dark.jpg) |

The two screenshots above are Russian-language nested-session captures.

These [Full HD previews](docs/images/README.md) use the shell renderer,
English controls and sample data. Hardware behavior requires a live session.

## Pick up where you left off

Press **Super+Tab** to open Recents. Drag sideways to browse windows, click
a preview to restore it, or choose **Split screen** and pick a second
window. [Recents and split controls](docs/USAGE.md#recent-apps-and-split-screen) · [Split screen preview](docs/images/android-split-dark.jpg)

Hold **Alt** and tap **Tab** to preview recent windows. Release Alt to
switch, or press **Esc** to stay put. From Home, one chord restores your
last window. [More controls](docs/USAGE.md#switch-windows)

![Dark window switcher with Photos selected between Notes, Terminal and Files](docs/images/switcher-dark.png)

Double-click a titlebar to maximize or restore a window. Drag the titlebar
down to bring a maximized window back under your pointer. The [light window
preview](docs/images/windows-light.png) and the switcher above use the
shell renderer with sample application content.

## Find an app, a window or a setting

Press **Super+P** and type `audio` or `звук`. Use **Tab** to narrow the results
and **Enter** to open the selection. Choose **Windows** without typing to see
open and minimized windows in recent-use order.

| Browse apps | Search across categories |
| --- | --- |
| ![Android app drawer with alphabet index](docs/images/android-apps-light.jpg) | ![Dark Android search with scoped results](docs/images/android-search-dark.jpg) |

These [renderer previews](docs/images/README.md) use sample apps. [Dark app drawer](docs/images/android-apps-dark.jpg). The live
catalog picks up installs and removals during the session and uses translated
app names when available. [Launcher controls](docs/USAGE.md#search)

## Everyday controls

- Launch and pin apps from Home, the floating dock or All apps. Use the status strip to reach notifications and system controls.
- Resizable apps open maximized above the taskbar. Fullscreen clients use the entire output.
- Open **Settings** in the shade or app menu to configure the shell and PC devices. The system palette supplies light and dark colors through its local export.
- Control MPRIS media, dismiss notifications with a sideways drag and toggle **Do not disturb** or **Reduce motion** in the shade.
- Reorder or hide Smart Dock tiles and tray items, and choose the default sound output.
- Open an app's running windows and declared `.desktop` actions from its context menu.

## Session controls

Open **Power** from quick settings to change the power profile or end
a session. Choose an action, then confirm. The keyboard starts on
**Cancel**. In [windowed mode](docs/images/android-power-nested-dark.jpg)
only the nested session can be closed. [Controls](docs/USAGE.md#power-menu)

| Power menu | Restart confirmation |
| --- | --- |
| ![Android session actions and Power settings](docs/images/android-power-light.jpg) | ![Confirmation with Cancel focused](docs/images/android-power-confirm-dark.jpg) |

## Try it

Install Rust and the [native build dependencies](docs/INSTALLATION.md#build-and-run), then run:

```sh
cargo build --release --locked
./target/release/materialand --version
./target/release/materialand --check-config
```

Start `./target/release/materialand` from an [active local TTY](docs/INSTALLATION.md#first-session-from-a-tty) or use `./target/release/materialand --nested` inside a running desktop. [SDDM installation](docs/INSTALLATION.md#sddm-installation) is optional.

| Start here | Shortcut |
| --- | --- |
| Home | `Super` |
| App drawer | `Super+P` |
| Recent apps | `Super+Tab` |
| System shade | `Super+S` |

[All shortcuts and touchpad gestures →](docs/USAGE.md)

## Status and documentation

Experimental: native Wayland apps, one output at scale 1. XWayland and multi-monitor
layouts are not implemented. Hardware brightness, Night light, and touchpad gestures
require a direct session and compatible hardware.

The [0.9.0 release](docs/RELEASE_NOTES.md) introduced the Android layout.
Current development release: **0.11.0-rc2** (pre-release). The Android previews above show 0.11.0-rc2 using the native renderer with sample data. The older Smart Dock window previews are retained for reference. Physical touchpad
gestures, audio switching, direct DRM startup and logout from a local TTY still
need checks on the target laptop. See the [current work list](docs/TODO.md).

[Appearance & motion](docs/DESIGN.md) · [System controls](docs/SYSTEM_CONTROLS.md) · [Architecture](docs/ARCHITECTURE.md) · [Validation](docs/VALIDATION.md)
