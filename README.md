# MateriaLand

An Android-inspired Wayland desktop for Linux, built with Rust and Smithay.
Its default desktop follows Bliss OS Smart Dock, with Material colors from [Dank Material Shell](https://github.com/Ali-SZ/DankMaterialShell).

[What's new in 0.7.0](docs/RELEASE_NOTES.md) · [Install](docs/INSTALLATION.md) · [Controls](docs/USAGE.md) · [Configure](docs/CONFIGURATION.md)

| Smart Dock desktop | Settings |
| --- | --- |
| ![Smart Dock with the clock, desktop shortcuts and bottom taskbar](docs/images/smart-dock-home.png) | ![Settings opened from the system tray](docs/images/smart-dock-settings.png) |

Full HD captures of the release binary running in a nested Wayland session.

- Launch and pin apps on the left of the taskbar. Open notifications, radios and the calendar on the right.
- Resizable apps open maximized above the taskbar. Fullscreen clients use the entire output.
- Open **Settings** in the shade or app menu to configure the shell and PC devices. DMS supplies light and dark colors through its local export.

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
./target/release/materialand --nested
```

For a standalone desktop session, follow the [SDDM or TTY setup](docs/INSTALLATION.md).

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

[Appearance & motion](docs/DESIGN.md) · [System controls](docs/SYSTEM_CONTROLS.md) · [Architecture](docs/ARCHITECTURE.md) · [Validation](docs/VALIDATION.md)
