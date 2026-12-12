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
