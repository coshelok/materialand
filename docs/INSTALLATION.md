# Build and install

[Back to the overview](../README.md)

## Build and run

Install Rust, `pkg-config` and development libraries for DRM, EGL, GBM, GLES, libinput, libseat, udev, Wayland, xkbcommon, GdkPixbuf, librsvg (2.52 or newer) and Cairo. The [CI workflow](../.github/workflows/ci.yml) lists the packages used on Ubuntu. `rust-toolchain.toml` pins Rust 1.100.1; rustup selects it automatically.

```sh
cargo build --release --locked
./target/release/materialand --version
./target/release/materialand --check-config
```

Settings runs from the installed binary and needs Python 3.11 or newer, PyGObject and GTK 4 at runtime. Libadwaita provides optional layout support. The device pages use the tools installed on the PC, including `pactl`, `wpctl`, `nmcli`, `bluetoothctl` and `powerprofilesctl`. Optional editors are `pavucontrol`, `nm-connection-editor` and `blueman-manager`.

## First session from a TTY

A desktop environment, display manager and running display server are optional.
Use a normal user account on an active local TTY with logind or seatd. The
machine needs a DRM/KMS driver, EGL/GLES support and access to the seat's input
devices. Install a native Wayland terminal such as `foot` so `Super+Enter` works
on the first login. Install `dbus-daemon` for the private session bus and
notifications.

```sh
./target/release/materialand --check
./target/release/materialand
```

The first command probes the seat and DRM connectors without setting a mode.
Look for a connected display with a usable mode. The second command starts
the compositor directly. Press `Super+Enter` to open a terminal, then use
`Super+S` → power menu → **Log out** to return to the TTY.

For a nested session on an X11 host, install the xkbcommon X11 library
(`libxkbcommon-x11-0` on Ubuntu). Winit loads it at startup. The desktop
inside the window still runs native Wayland clients.

Inside an existing graphical session, run `./target/release/materialand --nested`
to try the desktop in a window.

## SDDM installation

Run from the repository root after building:

```sh
sudo sh packaging/install.sh
```

This installs the binary into `/usr/local/bin`, its fonts and icon mapping into
`/usr/local/share/materialand/fonts`, and the session entry into
`/usr/share/wayland-sessions`. Select **Materialand** in SDDM. After rebuilding,
run the installer again. The installed session does not require the source checkout.
Packagers can set `PREFIX`, `SESSIONDIR` and `DESTDIR` (all absolute paths);
`DESTDIR` stages files without changing their runtime paths. A custom binary prefix
must be on the display manager's PATH.
