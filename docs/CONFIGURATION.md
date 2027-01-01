# Configuration

Design settings live in `~/.config/materialand/config.toml` (or `$XDG_CONFIG_HOME/materialand/config.toml`). See [Design configuration](DESIGN.md) for layout, typography, colors and animations. Environment variables supply defaults for settings omitted from this file; XKB options remain available through the environment.

## Android desktop

Schema 3 defaults to the Android session. Select the layout in Settings or use
the following keys in the existing configuration tables:

```toml
[navigation]
mode = "android"

[android]
navigation = "buttons" # or "gestures"
wallpaper = "bloom" # horizon, tonal or image also work
clock = "digital" # or "analog"
show_timer = true
show_player = true
language = "auto" # en or ru
```

Right-click an empty area on Home or choose **Style** in the shade to open
[Wallpaper & style](images/android-colors-light.jpg). The previews use the
same painters as the desktop. Choosing a wallpaper or clock updates
`android.wallpaper` or `android.clock` immediately and saves the choice in
the background. An explicit wallpaper choice survives the change to Bloom
as the default. The timer and media switches write `android.show_timer`
and `android.show_player` independently. These [widgets](USAGE.md#home-widgets)
share the clock and date area on wide screens. Hiding both the clock and the date keeps room for enabled cards where they fit. In a single available card slot the timer takes priority.
The timer's remaining time belongs to the current session.

With an active system palette, the **Dark theme** tile selects `light` or
`dark` in `appearance.color_mode`. Set it back to `auto` to follow the
system. With local colors the tile switches `appearance.theme`. The
palette swatches select the local `appearance.variant` and switch an active
system palette to `appearance.palette_source = "local"`. Return to
**Settings → Appearance → Color source → System palette** to use system
colors again. The **Reduce motion** tile controls `appearance.reduce_motion`.

The layout migration saves the original as `config.toml.pre-android` or `config.toml.pre-profile` if it also upgrades full generated geometry.
Schema 1 tablet layouts and older generated Smart Dock profiles with
`visual_profile = "pixel_tablet_2025"` move to Android. Saved shortcuts and
explicit classic desktop layouts are preserved. Smart Dock, tablet and
classic desktop remain selectable in Settings.

## Smart Dock desktop (optional)

Open **Settings** from the app menu or the shade. Search by setting name or choose a category. Switches and lists save on selection. Press Enter to apply an edited value, or use the reset arrow to inherit its default. Settings validates changes before writing and preserves unrelated TOML values and comments.

```toml
[navigation]
mode = "smart_dock"
tablet_maximize_apps = true

[smart_dock]
height = 56
icon_size = 38
gap = 8
tray = ["notifications", "wifi", "bluetooth", "battery", "clock"]
tiles = ["settings", "night_light", "sound", "brightness", "wifi", "bluetooth"]

[appearance]
palette_source = "system"
color_mode = "auto"
```

Tray order runs from left to right. Tiles fill the Smart Dock shade row by row. Omit an item to hide it, keep at least one tile and use each name once. Use **Taskbar** to edit the tray and **Notifications & controls** to edit tiles. **Reset** restores the original order.

`home.show_clock` and `home.show_date` control desktop widgets. `shortcuts` configures the Super bindings. The theme shortcut opens Appearance while an imported system palette is active.

The compositor follows the system palette export in the user cache. Automatic mode follows the export. Choose `light` or `dark` to use that scheme from the same file. Startup uses the local Material seed until a valid export is available. If an update is incomplete, the compositor retains the last valid colors. Set `palette_source = "local"` to use the local seed and palette variant.

Earlier palette keys are accepted and converted on the next save. See
[Android desktop](#android-desktop) for migration from older layouts.

## Inheritance and migration

The order is built-in values and startup environment, then navigation layout
and motion preset, then explicit TOML, then validation and adaptation to the
output. `config/android.toml` contains Android layout defaults. Gesture
navigation changes the inherited dock margin to 34 and drawer bottom padding
to 38. Smart Dock derives shared dock and status metrics from its own section.
Set `navigation.mode = "tablet"` to use the optional tablet layout.
The legacy `navigation.visual_profile` is a migration hint only.

Use Reset in Settings or remove a key to resume inheritance. A value in a
partial file counts even if it equals a previous default. `--print-default-config`
shows the complete Android reference. Copying that entire output into a file
makes every listed metric explicit. Prefer `--init-config` for a new file.
`--check-config` performs a read-only check. Manual edits take effect on restart.
Settings validates before saving and publishes a new snapshot immediately.
Changing font files or directories requires restarting. Hardware input settings
can require reconnecting the device.

Startup recognizes a previous generated file by its header, sections, key
cluster and absence of the new motion options. It compares geometry to a
single historical template and removes only matching inherited metrics
and spring values. Old `custom` files retain all coefficients. A generated
value equal to a historical default is inherently ambiguous. Inspect the
backup and copy back a specific key to pin it. A different existing backup
gets a numbered sibling. Invalid input and unsupported future keys block a
save. `--compact-config` explicitly prunes redundant values with a separate
backup. Workspace, pins and shortcuts have independent storage.

## Home and application identity

In Desktop & apps, configure `home.max_columns`, `home.max_rows`,
`home.cell_width`, `home.cell_height`, `home.show_search`, `home.clock_side`
(left or right), `home.timer_first` and `home.show_labels`. Hiding search centers
the taskbar. Hold and drag an icon to show free cells, removal and swap targets.
`launcher.show_labels` is separate. `apps.icon_shape` accepts `circle`,
`squircle` and `rounded_square`. Installed artwork retains its colors.
`apps.themed_icons` colors the plate and fallback icons. `apps.label_size`
accepts 12–22, `fonts.scale` accepts 0.85–1.25 for text roles and Android captions.
Some custom display sizes such as clock digits still fit the available space.
See [Quick Settings](QUICK_SETTINGS.md) for tile order, sizing and columns.

## Motion controls

Settings → Motion previews press, panel and effect responses with the native
solver before applying a preset. The 240 samples per second describe a curve.
GTK displays it using the frame clock. The preview stops when the page changes.
Reduce motion skips playback. Advanced controls expose per-component rates and
individual spring pairs. Reset a pair to let preset changes control it.

| `motion.preset` | Behavior without overrides |
| --- | --- |
| `expressive` | Desktop defaults with distinct rebound for buttons, panels and windows |
| `standard` | Damping ratios of at least 0.9 |
| `responsive` | 1.24 times natural frequency, damping ratios of at least 0.83 |
| `smooth` | 0.86 times natural frequency with at least critical damping |
| `legacy` | Prior default spring pairs from `config/legacy-motion.toml` |

`motion.speed` spans 0.5–2.0. The same range applies to `large_speed`
(sheets, windows and Recents), `interaction_speed`, `effects_speed`,
`launcher_speed`, `shade_speed`, `dock_speed`, `widget_speed`, `menu_speed`,
`notification_speed` and `theme_speed` (wallpaper crossfade). Multipliers
compose. `bounce` spans 0–1.5 and affects underdamped spatial springs.
Zero removes their rebound from rest. Effects and Recents dismissal require
at least critical damping. `appearance.reduce_motion` remains independent.

## Local pictures

Choose a file using Appearance → Wallpaper file, then choose Image as the
Home wallpaper. To extract its seed choose Local palette and clear Local seed.
The equivalent keys in the existing sections are shown below.

```toml
[android]
wallpaper = "image"

[appearance]
wallpaper = "/absolute/path/to/landscape.webp"
wallpaper_mode = "fill"
wallpaper_x = 0.5
wallpaper_y = 0.5
palette_source = "local"
seed = ""
```

PNG, JPEG and WebP files are limited to 32 MiB, 32 megapixels and 16384
pixels per side, with a separate decoder allocation budget. Large pictures
are reduced once. Fill crops, fit letterboxes and center uses retained
pixel size. Both anchors range from 0 to 1. Missing files fall back to
Bloom at startup. Settings rejects a bad replacement before saving. To clear
the path first select a built-in wallpaper. Re-select a file after replacing
its contents on disk.

## Appearance

| Variable | Value |
| --- | --- |
| `MATERIALAND_THEME` | Initial mode: `light` (default) or `dark`, when omitted from `config.toml` |
| `MATERIALAND_SEED` | Palette seed, for example `'#6b85b3'`; takes priority over image extraction |
| `MATERIALAND_WALLPAPER` | Image path used for palette extraction |
| `MATERIALAND_VARIANT` | Initial palette: `tonalspot`, `vibrant`, `expressive`, `content`, `fidelity`, `rainbow`, `fruitsalad`, `neutral` or `monochrome` |
| `MATERIALAND_FONT_DIR` | First font search directory; bundled and system fonts are fallbacks |

For a first launch before a config exists:

```sh
MATERIALAND_THEME=dark MATERIALAND_SEED='#6b85b3' ./target/release/materialand
```

Local light/dark mode, palette and reduced motion are stored in the `appearance` table. Rapid changes are coalesced to the latest choice, and normal shutdown waits for the final write. Saved preferences return before the next session's first frame. A failed save remains visible in the shade header with Retry; fix malformed configuration or filesystem permissions before retrying. Other settings and comments are preserved. When this file is missing, the legacy `appearance` file is migrated automatically. New files omit inherited layout and spring coefficients. Partial files remain supported and inherit omitted defaults.

## Touchpad

Set this in the existing `[input.touchpad]` section of `config.toml`, then restart the session:

```toml
[input.touchpad]
invert_scroll = true
```

`tap_to_click = true` and `tap_drag = true` in the same section enable tapping and tap-and-drag in direct sessions. They are enabled by default and apply to newly connected devices as well. Nested sessions inherit the host desktop's tapping settings.

`invert_scroll` reverses horizontal and vertical touchpad scrolling in apps and the launcher. Mouse-wheel direction is independent. Set `false` to restore the original direction.

`drag_lock = true` allows lifting/repositioning a finger during tap-and-drag; tap again to release. Set it to `false` for release on finger lift. `disable_while_typing = true` uses the device's typing suppression when available. One/two/three-finger taps map to left/right/middle buttons; supported pads use two-finger scrolling.

`kinetic_scroll = true` enables shell-list inertia after finger release. `scroll_friction = 9.0` controls its decay (2–30; higher stops sooner). A new touch/click or keyboard action stops coasting; reduced motion disables it. Client applications keep their own scrolling. `swipe_distance = 70.0` sets the midpoint travel for shade/drawer/recents gestures (20–300 input units); full travel is twice this value. Release also considers recent velocity. It remains the threshold for horizontal home-page changes and reduced-motion gestures. These changes take effect after restarting.

Three fingers up opens the launcher or closes an open shade. Three fingers down opens the shade or closes an open launcher. Four fingers up/down opens/closes recents. Each gesture belongs to its initial panel, so it cannot close one panel and open another in the same movement.


## Keyboard

| Variable | Example |
| --- | --- |
| `MATERIALAND_XKB_LAYOUT` | `us,ru` |
| `MATERIALAND_XKB_OPTIONS` | `grp:alt_shift_toggle` |
| `MATERIALAND_XKB_VARIANT` | XKB variant names corresponding to the chosen layouts |
| `MATERIALAND_XKB_MODEL` | `pc105` |
| `MATERIALAND_XKB_RULES` | `evdev` |

Settings fall back to the corresponding `XKB_DEFAULT_*` variables, then the system keyboard configuration. Multiple layouts use Alt+Shift unless another `grp:` option is set. Super shortcuts use Latin key positions across layouts.

## Session and display

| Variable | Value |
| --- | --- |
| `MATERIALAND_NESTED` | `1` defaults to nested mode; `--nested` is also available |
| `MATERIALAND_DRM_DEVICE` | Preferred DRM device, for example `/dev/dri/card1` |

Use `materialand --check` to inspect connected outputs, modes and reported physical dimensions. Direct mode needs an active local seat through logind or seatd.

Direct sessions select the highest advertised progressive refresh rate at the display's preferred resolution. The initialized output log includes `refresh_hz`. Animation frames follow KMS page flips; there is no fixed 60 Hz animation cap. Nested mode follows the host monitor's reported refresh rate, including when the window moves between displays; 60 Hz is used only when the host reports no valid rate. Actual presentation speed still depends on the renderer and, in nested mode, the host compositor.

Brightness controls the backlight associated with the active connector, with a 2% minimum. It uses direct access when permitted, otherwise `busctl` and logind. Night light adjusts the output's color channels through its gamma ramps. Both controls show **Unavailable** in nested mode or when the required output support is missing. Three-finger launcher/shade gestures and four-finger overview gestures use libinput in direct sessions. All three overlays also have mouse controls and keyboard shortcuts.

## Saved applications

Files live in `$XDG_CONFIG_HOME/materialand/`, or `~/.config/materialand/` when `XDG_CONFIG_HOME` is unset.

| File | Contents |
| --- | --- |
| `workspace.json` | Home shortcut identities, pages and sparse cell positions |
| `home-apps` | Legacy ordered home shortcuts; imported if no workspace exists, then preserved |
| `pinned-apps` | Dock pin identities, in display order |

Manage these through an application's context menu. Drag Home shortcuts
into free cells or onto another shortcut to swap positions. Hold an icon
near the right edge to create another page. Home shortcuts and dock pins
are independent. Empty files preserve an intentionally empty selection.
Missing application identities remain saved for reinstalls. Unpinning
the terminal leaves `Super+Enter` available.

## Navigation and system services

The optional `[navigation] mode = "smart_dock"` uses the bottom Smart Dock taskbar, home grid, launcher, recent-app overview and system shade. The optional `mode = "tablet"` uses the top status controls and no bottom navigation buttons; bare Super returns home on release and Super chords retain their existing actions. Set `mode = "desktop"` to restore the topbar and app dock. See the [controls table](USAGE.md#keyboard-and-gestures) for gestures and keyboard shortcuts.

Battery, Wi-Fi and Bluetooth readings come from Linux power-supply attributes, NetworkManager and BlueZ respectively. [System controls](SYSTEM_CONTROLS.md) documents runtime dependencies and connection setup. No radio state is stored in the design configuration.

The tablet shade opens palette choices through **Wallpaper & style**. Its back
arrow (or Escape) returns to the quick controls; the status-bar shade shortcut
also returns to the main page. Home's date opens the calendar. `home.max_width`
now bounds the centered workspace; `launcher.width` also bounds the app grid and
search field in the full-screen drawer. Existing shortcut identities and saved
cells are retained, with overflow remapped when the available grid changes.


### Panel entrance and dismissal

`motion.sheet_stiffness` and `motion.sheet_damping` control shade and drawer
entrance in Android and tablet modes. Dismissal multiplies the stiffness by
1.8 and uses damping of at least 1.0 to avoid oscillation. Recents follows the
same rule using `overview.transition_stiffness` and `overview.transition_damping`. Desktop panels
use the spatial motion values. Reversing a transition preserves its current pose
and velocity. Reduce motion still snaps directly to the requested state.


### Tablet application placement

`navigation.tablet_maximize_apps = true` opens resizable primary applications in
the work area, above the taskbar and below the status strip. Dialogs with a parent
and windows whose size limits prevent that layout stay floating. Explicit client
fullscreen/maximized requests are preserved. Set this option to `false` to keep
new primary windows floating, or use `navigation.mode = "desktop"` for desktop
placement. Existing configuration files inherit the new default when omitted.
