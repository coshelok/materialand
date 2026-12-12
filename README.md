# MateriaLand

An Android-inspired Wayland desktop for Linux, built with Rust and Smithay.
Its default desktop follows Bliss OS Smart Dock, with Material colors from the system palette.

[What's new in 0.8.0](docs/RELEASE_NOTES.md) · [Install](docs/INSTALLATION.md) · [Controls](docs/USAGE.md) · [Configure](docs/CONFIGURATION.md)

| Smart Dock desktop | Settings |
| --- | --- |
| ![Smart Dock with the clock, desktop shortcuts and bottom taskbar](docs/images/smart-dock-home.png) | ![Appearance settings with system and local palettes](docs/images/smart-dock-settings.png) |

Captured in nested Wayland sessions. [Customize Quick Settings tiles](docs/images/smart-dock-tiles.png).

- Launch and pin apps on the left of the taskbar. Open notifications, radios and the calendar on the right.
- Resizable apps open maximized above the taskbar. Fullscreen clients use the entire output.
- Open **Settings** in the shade or app menu to configure the shell and PC devices. The system palette supplies light and dark colors through its local export.
- Search apps, open windows and Settings pages from the launcher; selecting a window restores it.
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

The 0.8.0 release passed 271 default tests and separate opt-in Wayland/D-Bus and
EGL tests. Physical touchpad gestures, audio switching, direct DRM startup and
logout from a local TTY still need checks on the target laptop; see the
[current work list](docs/TODO.md).

[Appearance & motion](docs/DESIGN.md) · [System controls](docs/SYSTEM_CONTROLS.md) · [Architecture](docs/ARCHITECTURE.md) · [Validation](docs/VALIDATION.md)
