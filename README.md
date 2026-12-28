# MateriaLand

An Android-inspired Wayland desktop for Linux, built with Rust and Smithay.
Smart Dock keeps apps and system controls on one taskbar. Switch to the tablet
layout for a full-screen drawer, gesture navigation and a floating dock.

[![Rust checks and integration tests](https://github.com/coshelok/materialand/actions/workflows/ci.yml/badge.svg)](https://github.com/coshelok/materialand/actions/workflows/ci.yml)

[What's new in 0.8.0](docs/RELEASE_NOTES.md) · [Install](docs/INSTALLATION.md) · [Controls](docs/USAGE.md) · [Configure](docs/CONFIGURATION.md)

| Smart Dock desktop | Settings |
| --- | --- |
| ![Smart Dock with the clock, desktop shortcuts and bottom taskbar](docs/images/smart-dock-home.png) | ![Appearance settings with system and local palettes](docs/images/smart-dock-settings.png) |

Home uses fixture data. Settings and [tile customization](docs/images/smart-dock-tiles.png)
were captured in a nested Wayland session.

## Pick up where you left off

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
| ![Smart Dock launcher with four columns of applications](docs/images/launcher-grid-light.png) | ![Dark launcher with Audio editor selected and a Sound settings result](docs/images/launcher-search-dark.png) |

These [renderer previews](docs/images/README.md) use sample apps. The live
catalog picks up installs and removals during the session and uses translated
app names when available. [Launcher controls](docs/USAGE.md#search)

## Everyday controls

- Launch and pin apps on the left of the taskbar. Open notifications, radios and the calendar on the right.
- Resizable apps open maximized above the taskbar. Fullscreen clients use the entire output.
- Open **Settings** in the shade or app menu to configure the shell and PC devices. The system palette supplies light and dark colors through its local export.
- Control MPRIS media, act on grouped notifications and enable quiet mode in the shade.
- Reorder or hide Smart Dock tiles and tray items, and choose the default sound output.
- Open an app's running windows and declared `.desktop` actions from its context menu.

<details>
<summary><strong>See tablet-mode spring motion</strong> — open, rebound, and reverse</summary>

<p align="center">
  <img src="docs/images/shade-motion.gif" width="560" alt="The shade opens with a gentle rebound, closes, then reverses into another opening">
</p>

Synthetic animation preview using the shell's spring and painter. Reduce motion disables the rebound.

</details>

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

The launcher changes above are in development after 0.8.0. Physical touchpad
gestures, audio switching, direct DRM startup and logout from a local TTY still
need checks on the target laptop. See the [current work list](docs/TODO.md).

[Appearance & motion](docs/DESIGN.md) · [System controls](docs/SYSTEM_CONTROLS.md) · [Architecture](docs/ARCHITECTURE.md) · [Validation](docs/VALIDATION.md)
