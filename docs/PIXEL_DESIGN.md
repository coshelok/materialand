# Historical Pixel visual passes

The active brief is now [Pixel Tablet 2025 at Full HD](TABLET_REDESIGN.md).
The notes below record earlier work and its historical evidence; their size
matrices and acceptance statements are not the current visual target.

# Pixel visual pass

The user paused the engineering backlog on 2026-10-23 and requested a visual
redesign toward Google Pixel. Do not resume TODO priorities instead of this task.

Working reference: Pixel / Material You, adapted to a wide desktop. The user's
latest direction specifically calls for soft shade contours and springy movement
rather than the previous restrained motion. Reference material:
https://store.google.com/magazine/pixel-recommended-settings?hl=en-US
https://blog.google/products-and-platforms/platforms/android/material-3-expressive-android-wearos-launch/

Implement in compositor code, not a separate mock website: deliberate wallpaper,
bounded app grids, functional date/calendar, Pixel-like app-search capsule,
readable quick controls and a separate appearance page. Preserve real app logos,
native client decorations, saved shortcut identities and matching input geometry.
No fake weather, Google services, disconnected toggles or demonstration-only UI.

Review light/dark at 320×640 and 1280×800, plus compact landscape; generate
previews from actual shell painting. These are synthetic shell previews, not
live app or frame-pacing verification. Keep existing engineering fixes intact.

## Implemented, 2026-10-26

- Procedural layered wallpaper uses dynamic primary/secondary/tertiary colors in
  light and dark schemes; no external image download or new runtime dependency.
- Home and All apps have centered maximum widths. A real date opens the calendar
  above the home grid on taller screens; compact landscape preserves grid space.
  Search text is left aligned. Saved cell identities and drag/drop remain intact.
- Original app artwork is fitted inside consistent circular containers; fallback
  glyphs still use theme colors. Raster logos are neither recolored nor cropped.
- Quick controls use capsules, larger text on wide tiles, and a stacked compact
  layout. Appearance variants moved into a separate Wallpaper & style page with
  its own scrolling, cache key, back action, Escape and status-bar navigation.
- Notification summaries/body text are larger. The status-strip backing follows
  fullscreen drawer/shade progress, avoiding a contrasting scrim strip.
- Recents use an understated identity header with focus indicated by title color;
  live client card geometry and actions are unchanged. SSD close controls use a
  neutral idle color and error accent on hover/press. CSD stays client-owned.

## Verification and continuation

The existing engineering backlog remains paused. Keep this visual direction as
current work if the user asks to continue. Do not claim pixel-perfect Android or
restyling of application-owned toolbars: GTK/Qt/Electron content and real-session
motion still need separate visual assessment.

`cargo test --locked --offline` passed 223 tests (13 explicitly ignored). The new
input regression checks opening/back/reset and palette targeting at 320×640,
640×480 and 1280×800 without firing hidden quick controls. Home resize regression
continues checking all 95 shortcuts remain unique and reachable. Formatting and
Clippy with warnings denied passed. The 48-image preview sweep also passed;
manual inspection covered narrow and wide light/dark home, shade, style and
drawer, landscape home and wide recents. A separate installed-app preview
loaded original artwork for 28 of 32 discovered applications (the rest use
fallback glyphs).

Preview command:
`cargo test --locked --offline write_tablet_design_previews -- --ignored --nocapture`

It paints home, drawer, quick settings, style, notifications and recents at four
sizes (320×640, 640×480, 1280×800, 1920×1080), in light and dark: 48 PNGs under
`target/visual-audit`. Earlier images are retained in `before-pixel/`. These use
fixture apps/service data through the actual shell painter; they are not captures
of a live Wayland session. Release binary is built at `target/release/materialand`;
no installation, compositor restart, commit or publication was requested.

Final check: release build succeeded after the desktop-page overlap fix; the
focused style-page input regression, Clippy (`--all-targets -D warnings`), format
check and `git diff --check` all passed. The engineering TODO was not modified.

## Soft contours and spring motion, 2026-10-27

User priority: the shade looks angular and motion feels linear; continue this
visual work, leaving the engineering TODO paused.

Implemented:
- Fullscreen tablet shade and drawer now have inset rounded contours (8 px inset
  at 320 px width, up to 16 px; default radius 40 px). The wide shade retains two
  distinct cards. A dim wallpaper scrim replaces the opaque full-output slab.
- GPU clipping combines the rounded sheet boundary and circular theme reveal in
  one shader. Header, scrolling body and app tiles share the moving contour;
  cached textures are reused. Edges are antialiased. Shader failure logs a warning
  and falls back to ordinary layers.
- Sheet spring defaults are stiffness 380, damping 0.72. Native-size content
  slides with a rebound softly capped at 16 logical px, including tall displays.
  Retargeting preserves motion; reduced motion still snaps. Gesture-following,
  app maximize/minimize animation and client-owned decorations are not changed.
- Rounded input bounds match the contour. The outside-click precheck now accepts
  both shade columns; previously a right-column notification click could close
  the whole shade. Desktop-mode shade input retains its own 32 px radius.
- Updated only the two sheet-motion values in the user's existing config. Backup:
  `/home/coshelok/.config/materialand/config.toml.before-expressive-20261027`.
  No compositor restart or installation performed.

Verification: 224 unit tests pass, 14 explicitly ignored. The explicit EGL
reveal test passes with rounded-only, circle-only, combined and unmasked cases,
cropped/scaled textures, both framebuffer orientations, alpha and antialiased
edges; the next plain layer is unaffected. New regressions cover rebound at
320×640, 1280×800 and 3840×2160, reversal, native content proportions, reduced
motion, corner hit testing and both notification columns.

Preview commands:
```sh
cargo test --release --locked --offline write_expressive_motion_previews -- --ignored --nocapture
cargo test --locked --offline write_tablet_design_previews -- --ignored --nocapture
```
The first needs ffmpeg and writes `target/visual-audit/expressive-{shade,launcher}.mp4`,
selected PNG frames and trajectory CSVs. It samples the actual shell spring at
60 Hz into 30 fps video, with open, close, interrupted close/reopen, then close.
These are synthetic painter previews, not live Wayland captures or timing tests.
The second refreshes the 48-image resolution/theme/page sweep.

Completed: the 48-image sweep passed; inspected narrow light and wide light/dark
shade contours and drawer frames. Both motion videos pass complete ffmpeg decode,
each 640×480, 108 frames, 3.6 seconds. Sampled first-opening overshoot is 13.09 px
for the shade and 12.36 px for the drawer. The exporter crops the grid-rounded
wallpaper cache to the output size before encoding. Release-profile preview
generation passed (3.17 seconds excluding compilation); debug painting is much
slower and should not be interpreted as compositor performance.

Release binary built at `target/release/materialand`; `--check-config` and `--help`
pass. Formatting, Clippy all-targets with warnings denied, and `git diff --check`
pass. A comparison against the saved config backup confirms exactly two changed
values: sheet stiffness and damping. The changes take effect when the new binary
starts; no running session was restarted. Real-session appearance and frame
pacing still require assessment on the user's display. Engineering TODO untouched.

Release preparation: the user reported that the shell is usable after personal
testing and selected v0.6.0 instead of the proposed beta. Cargo package and lockfile
now use 0.6.0; `docs/RELEASE_NOTES.md` describes the regular v0.6.0 release relative
to the local v0.5.0 release commit `5c89b3b` (no local release tags). This report
does not establish compatibility across different hardware or client toolkits.

## Continuous gestures and staged shade reveal, 2026-10-28

The user requested U09 and specifically noted that shade elements should appear
in sequence. The old whole-sheet slide could expose lower content first. The
fullscreen tablet shade now expands a rounded contour downward over native-size
content; header, brightness, tile rows and notifications have separate opacity
phases driven by expansion. Closing and drag reversal use the same phases in
reverse. The contour retains the bounded spring rebound. Drawer motion is unchanged
visually, but now follows the touchpad, as does recents.

The concept of separate animation tracks is supported by
[AOSP QSAnimator](https://android.googlesource.com/platform/frameworks/base/+/3e869b8f6916/packages/SystemUI/src/com/android/systemui/qs/QSAnimator.java).
This implementation is an adaptation for Materialand's layout, not a claim of
pixel-identical behavior for a particular Pixel OS version.

Three- and four-finger gestures now own one panel, track displacement and hold
their position until release. Distance and recent velocity choose the endpoint;
cancellation restores the initial state. Input interruption, output resize and
reduced motion have explicit paths. Hit regions follow the revealed contour and
content visibility. `src/shell/shade_reveal.rs` splits existing cached texture crops
into phase bands; it does not rasterize content for every animation frame. Extra
band draws are limited to the transition; no physical performance gain is claimed.

Verification: 229 unit tests pass, 14 explicitly ignored, Clippy all-targets with
warnings denied passes, and the explicit offscreen EGL reveal test passes. New
regressions cover gesture ownership, hold/reversal/cancel, paused versus fast
release, interruption, reduced motion, resizing, cache reuse, native-size content
and hidden hit targets. Selected opening/held/settled frames were inspected. The
motion generator now writes three videos: `expressive-shade.mp4`,
`expressive-launcher.mp4`, and `expressive-shade-gesture.mp4`, each 640×480, 108 frames,
3.6 seconds. The third uses a scripted drag/hold/reversal rather than the spring
alone. These are synthetic painter previews; direct-session touchpad feel and
display frame pacing remain pending. The README motion GIF was regenerated.

The release build succeeds; `target/release/materialand --help` and `--check-config`
pass. Formatting and `git diff --check` pass. All three videos pass full ffmpeg
decode. The running compositor was not restarted and the binary was not installed.


## Direction-aware panel motion, 2026-11-02

Shade, drawer and recents now distinguish arrival from dismissal. Opening keeps
its configured spring and bounded rebound. Closing uses 1.8 times the configured
stiffness and damping of at least 1.0, retaining the current position and velocity
when reversed. A closing fling stops at zero rather than bringing an offscreen
panel back into view. Existing motion settings remain the source of entrance
parameters; no user configuration was rewritten.

Shade content fades and shade/drawer backdrops use a quintic curve with zero
slope and acceleration at its endpoints. Spatial overshoot stays separate from
opacity. The curve is evaluated in double precision to prevent rounding-induced
backward steps near full opacity. Native text geometry and cached rasters remain
unchanged. Touchpad release velocity now uses a 24 ms exponential filter, making
its response depend on elapsed time rather than the number of device events.

These are Android-inspired refinements, not an exact platform animation copy.
Minimize/maximize transitions remain separate backlog items. Tests cover motion
reversal, fast closing flings, frame partitioning, event cadence and monotonic
opacity. Physical presentation and touchpad feel require a direct-session check.

Validation: 234 tests passed, 14 explicitly ignored. Clippy all-targets with
warnings denied, formatting, diff checks, release build, `--help` and
`--check-config` passed. Three regenerated videos decode fully and their final
closing trajectories decrease to zero without reappearance. Opening/closing
frames were inspected and the README GIF refreshed. Earlier videos and CSVs
are preserved in `target/visual-audit/before-motion-20261102` for comparison.
These previews use the shell painter with fixtures, not a live session capture.


## Google Pixel Tablet layout, 2026-11-03

The user explicitly selected Google Pixel Tablet as the reference. Its
[Home/taskbar guide](https://support.google.com/googlepixeltablet/answer/13590881?hl=en)
and [split-screen guide](https://support.google.com/googlepixeltablet/answer/13555049?hl=en)
provide the functional reference; product imagery supplied the visual reference.

Implemented in the compositor:
- Tablet taskbar with existing pinned/running app identities, launch/restore and
  a drawer button; neutral Material surfaces and circular artwork containers.
- Pin/unpin and Home actions both available in the app context menu, including
  keyboard selection. Existing saved pins and workspace positions are preserved.
- Taskbar accessible in recents; normal windows and Home reserve its space.
  Fullscreen apps hide it. Drawer/shade expansion moves it below the screen,
  sharing the same progress during dragging and reversal; hidden targets are inert.
- A larger functional clock/date header on wide landscape Home layouts, with
  calendar access. Compact layouts retain the smaller date header.
- Centered, width-limited two-pane shade on large displays. Fullscreen shell
  sheets cover the taskbar area while normal windows avoid it.

The existing staggered shade reveal, native-size text, gesture tracking and
spring entrance/critically damped dismissal remain in use. This is an adaptation
of the Pixel Tablet layout for Linux applications, not a verified pixel-identical
replica or Android compatibility layer. Preview apps are fixtures; no Google
services, weather data, or device capabilities are simulated in the actual shell.


## Wide Home shelf and modal system surfaces (2026-11-03)

Wide Home uses a shared bottom row: search at the left and app shortcuts at the
right. The app row moves to the center for applications and recents, gaining a
surface capsule while Home widgets fade away. Both rendering and pointer routing
use the moving geometry. A rotation/output resize immediately reflows the row;
Reduce motion skips the transition. Narrow and short screens retain a centered
taskbar beneath search.

The power menu is a centered tablet dialog with large Power off/Restart controls
and a separate Log out row. It expands uniformly over a dimmed background, reverses
its spring when dismissed, and consumes input until the closing surface disappears.
Static fixture previews cover both themes and four output sizes, including 320 px.
This is a Linux adaptation of the selected reference, not a claim of Android service
compatibility or exact platform timing. Full redesign progress and remaining work
are tracked in `TABLET_REDESIGN.md`.
