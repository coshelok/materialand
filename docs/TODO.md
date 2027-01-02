# Materialand user-facing issues

This is the persistent work list requested by the user on 2026-10-22.
After a context reset, read this file and `git diff` before continuing the current
task. Original request: collect every audit finding likely to frustrate an
ordinary user or lead to an issue, then start fixing them. Fixes are authorized;
publishing GitHub issues, commits, messages, and releases was not requested.

## Pixel interaction review continued — 2027-01-02

The current working tree includes the user's RC1 changes and the fixes to
search, resizing, app aliases, icon fallbacks, contrast and preview generation.
The comparison snapshot for this pass is in `target/pixel-session/saved`.
Test sessions use separate copies of the latest profile, including the saved
Legacy motion selection. Keep the actual user files unchanged.

- [x] Recheck Home, All apps, the shade and Style on a running 1920 × 1080
  nested session. The first open still spends a long frame painting artwork.
  The empty notification state can be cut in half during a pull.
- [x] Prepare the first drawer page during idle time and Style samples off the
  render thread. Check the empty shade and pointer tracking under a held pull.
- [x] Run cold launch, cancellation, restore, Home and Settings search paths.
  The first warm deep link showed the previous page for about half a second.
  After routing via the existing GApplication action, the first readable
  restored frame already showed the requested page.
- [x] Revisit light and dark schemes, gestures and secondary surfaces in a
  live session. Verify interrupted pulls, menu targets, shade theme reversal,
  pin management and changes to the wallpaper while Style stays open.
  The nested 1080p session kept the previous choice on a cancelled press,
  showed the final wallpaper after a rapid sequence and replayed the motion
  preset with actual pressure, panel and opacity curves.
- [x] Recheck Recents with multiple live tasks. Verified the grid with four
  and seven nested clients, the last column after a swipe, the task menu,
  split choice, keyboard dismissal, the last window and All apps from an
  empty overview. Hardware gestures have a separate acceptance pass.
- [x] Check [notification motion](NOTIFICATION_MOTION.md) on the private
  bus in the nested session. Four messages fit above the footer, including
  the last card's corners. Rechecked grouping, scroll, dismissal, Clear all,
  quiet mode, timestamps, status symbols and notification dots. Eleven
  messages exercised expansion beyond the visible viewport.
- [x] Recheck the page indicator, hover controls and direct flings on Home.
  The partial mark followed the held page. A quick flick, a paused flick
  and a reversal reached the intended pages in a nested session.
- [x] [Edit the Quick Settings layout](QUICK_SETTINGS.md) in place.
  Checked dragging, reversing the resize handle, hiding, adding back,
  cancellation and persistence in private profiles. The Settings route
  and the last visible tile remain available.
- [ ] Check the Home long press and quick wallpaper switching on real
  backgrounds, without interfering with page swipes or icon drags.
- [ ] Collect timings separately with capture off. Check the release
  binary and the regression suite. Direct display and physical-device input
  remain separate from nested observations.

## Independent RC2 readiness review — 2027-01-02

- Audited the final int36 iteration and the latest 19:53 test binary. Ran
  all 428 active tests directly from that binary: 428 passed, 48 ignored.
- Ran 31 opt-in Wayland, software EGL and private D-Bus tests: 30 passed,
  1 failed. The switcher reverse-cycle assertion failed on the laptop's
  system us,ru / grp:alt_shift_toggle XKB configuration; it passed when
  rerun with XKB_DEFAULT_LAYOUT=us and XKB_DEFAULT_OPTIONS=compose:ralt.
  Investigate the chord conflict without changing the user's keyboard settings.
- Applied rustfmt to the unfinished test formatting. rustfmt check,
  git diff --check and strict offline all-targets Clippy passed. The first
  Clippy invocation exceeded the runner deadline; the retry passed.
- The ordinary release binary and public-facing preview files predate the
  latest iteration. No fresh optimized release/staged install, physical
  DRM/gesture acceptance or capture-free frame-pacing verification was done.
  No version bump, commit, tag, installation or publication in this review.

## RC2 release preparation — 2027-01-02

- Fixed reverse Alt+Tab for the laptop's bilingual XKB layout by retaining
  physical Shift direction when the layout-switch chord consumes its keysym.
  The final RC2 run passed 428 active tests and all 31 opt-in integration
  checks (48 initially ignored, 17 not executed in the integration run).
  Strict Clippy passed. Added a bilingual regression invocation in CI.
- Updated the candidate version, release notes, and Full HD screenshot gallery.
  The private nested-session captures show the quick settings editor and
  Home long-press menu. Added a 14-second sampled-frame walkthrough.
- Locked optimized release build and isolated installation succeeded; the
  staged executable reports 0.11.0-rc2. No physical input or direct DRM test
  is implied. Xvfb was unavailable locally.

## Release candidate — 2027-01-01

The user requested publication as RC1. The existing stable tag is v0.10.0;
the new candidate is v0.11.0-rc1. The fourth local build passed 405 active
tests and 47 were ignored. Resize geometry, AIMP alias filtering, messenger
fallback icons, label contrast and alphabet-index legibility were addressed.
Live DRM, physical input and unrecorded frame-pacing acceptance remain open.

## Pixel interaction review — 2027-01-01

Work is on top of the modified checkout at 15706ea. The original snapshot,
isolated settings and nested inspection captures are in `target/pixel-review`.
The original session files and saved shortcut positions stay in place.

- [x] Observe the current 1920 × 1080 session, installed applications and
  both overlay transitions on a copy of the active profile. Duplicate circles
  around app artwork, uneven spacing in the bottom row, bright backgrounds
  behind white labels, an opaque full-screen drawer, flat black dimming and
  expensive first frames are conspicuous.
- [~] Rework Home, artwork, depth, typography and system surfaces. Keep
  rendering and pointer geometry together, and retain reduced motion.
- [ ] Inspect the revised nested session with live clients, animation frame
  sequences and separate traces without readback. Run Rust checks and record
  remaining differences. Hardware presentation and physical gestures require
  separate observation.

## Active goal — Pixel on a 1920 × 1080 desktop, 2027-01-01

Continue the user’s native Rust compositor. Judge the result against the
interaction of the Pixel launcher and Android 16 Material 3 Expressive.
The strongest recent evidence is the user's 0.5/10 rating after using it.
Do not score the next build from CPU previews or unit tests.

1. [x] Observe the current installed app catalog and default controls in
   an isolated nested session. The old launcher put every label on a dark
   pill and wrapped long desktop names on uneven baselines. Opening the
   widget chooser moved the clock before the user chose anything.
2. [~] Implement and exercise continuous paging, reversal, app to Home,
   Recents to Home, Style and the widget board. See [page gestures](HOME_GESTURES.md),
   [Style](STYLE_MOTION.md) and [Home return](RETURN_HOME.md). A foreground
   pointer moved two pages together and reversed them on the host. A second
   pointer movement prevents using these samples as a stationary hold test.
3. [~] Rework typography, color, shape, spacing and visual hierarchy. Compare
   real Latin and Cyrillic labels at 1×. Check shade, search, widget controls,
   system surfaces and launcher icons. Preserve the active user’s layout
   and all previously modified files.
4. [ ] Collect bounded per-frame traces and visual sequences from an opt-in
   nested build. Recheck transitions using live clients. Measure the ordinary
   rendering path separately from recording overhead. Address stalls, stale
   hits, jumping contours and idle redraws found in this pass.
5. [ ] Finish integrated review, run offline checks and release build, update
   user instructions, record evidence, versioned references and open risks.

The working directory is /home/coshelok/materialand. The private test
profiles, raw nested captures, logs and earlier patch inventory are under
target/android-experience. The real config is unchanged. The typed widget
catalog and layout currently use separate local JSON files. An F2 shortcut,
direct dragging, keyboard resizing, rollback and save/reopen are covered by
focused tests. The picker was also opened using the actual Style button.
The first 913 × 410 preview failed on an incorrect assumption about cropped
source height. The corrected generator passed 913 × 410, 320 × 640 and
1366 × 768. These are CPU rendering checks.

## Earlier work — feedback from the live session, 2026-12-31

The user found usability good but rated the Android feel 0.5/10.
Judge visual quality from interaction on the desktop. Tests cover contracts.

1. Inspect the running native nested shell at 1920 × 1080 with a copy of
   the actual preferences. Review Android widget picking, type and motion.
2. Connect Home paging to direct displacement with held and reversed gestures.
   Trace Home and Recents endpoints, dock movement and focus. Animate Style.
3. Improve glyph spacing and launcher captions with real desktop entry names.
   Add a native Home widget picker, free placement and resizing, editable
   user definitions and reversible saved layouts.
4. Exercise the resulting nested shell with real input. Record both observed
   issues and any checks limited to test fixtures. Rebuild and recheck.

[Returning to Home](RETURN_HOME.md) now keeps the displayed Recents crop
and stacking order while the card recedes. A reversed exit rejoins the
moving carousel. The dock uses the surface spring for its 54 px vertical
travel. A focused run passed 31 CPU tests, with two preview writers skipped.
The new two-client opt-in stopped at Wayland server flush with EPERM in the
restricted runner. Recheck with socket descriptor transfers and inspect
the live navigation controls during repeated Home and Recents presses.

## Prior work — Materialand desktop UX, 2026-12-31

Work in place on main at 15706ea. Preserve the incoming uncommitted menu,
Home, surface and notification changes and six removed legacy images.
No deployment or version change. See [current findings and comparison](UX_REVIEW.md)
and [verification commands](VALIDATION.md).

1. [x] P0. Record baseline and reference evidence. Resolve geometry once
   with explicit values above the profile, reversible migration and effective
   Settings. Read-only validation and two consecutive upgrades on a copy
   preserved the saved 0.9 damping. The original 412-key file is unchanged.
2. [x] P1. Tune spatial and effects springs, expose preset previews, speed
   and damping. Test timing, retuning, reversal, gesture release and reduced
   motion. Continue device testing under P5.
3. [~] P2. Share window and Recents contours between rendering and picking,
   including Home during launch and Recents during minimize. Add measured
   gesture velocity, notification revision checks, neighbor response, reflow,
   dock and launcher cache work. Live surface tests remain outstanding.
4. [~] P3–4. Inspect both Full HD themes. Add image wallpapers, text scale,
   icon shapes, drag placement hints, grid and label settings, Android tile
   editing and keyboard focus. Remaining work below.
5. [~] P5. Repeat release CPU probes and native renderer previews. Verify
   offline Rust checks, Python schema, opt-in tests and release build.
   Hardware, live clients and interactive Settings require a separate pass.

### Resume here

- First run the Wayland opt-ins from [Window motion](WINDOW_MOTION.md) in
  an environment allowing socket descriptor transfers. Start with
  `android_home_to_recents_carries_departures_and_early_selection_reverses_one`.
  Repeat with CSD, SSD, a client committing a different aspect while
  suspended, a slow first buffer, an ignored close with a save dialog, and
  two overlapping clients. Check order, crop, focus, release and idle redraws.
  Then run the private D-Bus tests for real notifications and MPRIS.
- In an isolated nested session, capture Settings, Motion and the Android
  tile editor in both themes. Exercise keyboard and pointer reorder, failed
  device requests and geometry changes under an active drag. Measure actual
  frame times, presentation intervals and idle activity separately on DRM.
- Keep notification replacements immediate if content changes mid-swipe.
  Verify physical-device timing. Add live sibling displacement to the
  [tile editor](QUICK_SETTINGS.md), media/slider placement and focus traversal
  of all detail controls. Keep the current ID/generation and clipping checks.
- Extend Home beyond sparse shortcuts to named or empty pages, movable and
  resizable widgets, explicit reset and more flexible placement. Add a
  reversible icon shape transition, full profile import/export and configurable
  panel zones before considering side docks or measured GPU blur. Keep the
  reserve area independent of floating panel animations.

## Previous brief — Android on PC, 2026-12-28

The user has superseded the Smart Dock direction. Rebuild the interaction
model and visuals of the everyday desktop to look and feel like Android
on a PC. The work was merged into `main` for the 0.9.0 release checkpoint. Keep the Wayland
compositor, native clients and the user's saved data. Make the new shell
the default and keep the older layouts selectable for existing setups.
The Android workspace changes shipped in 0.10.0 (c14c7f2). Continue on
`main` without creating releases.

- [x] A01. Establish the Android session, migration and a reversible layout
  choice. Preserve appearance preferences, pins and sparse Home positions.
- [x] A02. Design a new Home, original theme-aware wallpaper, glanceable
  clock, search, app artwork, favorites and status areas. Give a clean
  installation useful starting content from real available applications.
- [x] A03. Implement Back, Home, Recents, direct pointer gestures and
  keyboard equivalents. Honor grabs, cancellation and reduced motion.
- [x] A04. Rebuild All apps around browsing and instant search, with a
  clear way to launch, return to a task, pin and place a shortcut.
- [x] A05. Recompose quick controls, media and notifications. Keep device
  controls truthful about availability. Make Settings easy to reach.
- [x] A06. Rework task presentation and multitasking. Exercise restore,
  split choice, divider movement and application close behavior.
- [x] A07. Check transitions and input ownership, inspect both palettes at
  1920 × 1080 and test real clients separately from renderer fixtures.
  Update the user guide, README and GitHub review branch.

A01–02 checkpoint. Older generated files froze the previous geometry. Version
3 upgrades the former generated navigation profile once and retains an exact
backup. Partial overrides, old custom layouts and explicit empty lists stay
intact. Home and the dock now resolve first-use suggestions from actual
desktop entries. Settings uses the current executable. The default Horizon
artwork, Bloom and the original tonal wallpaper use the compositor's palette
cache. Reviewed the Russian digital clock and shortcut layout on synthetic
1920 × 1080 frames. Local design tests (12), shell tests (92) and the new
Android migration, placement and catalog regressions passed. The preceding
window checkpoint fa7454b passed both GitHub jobs. No device claim.

A03 checkpoint. A pointer drag can now pull a panel from the system
strip, reverse it or let it settle. Bare Home typing opens search. On
wide monitors, app windows share the last row with the navigation keys.
Crossing layers used to consume the release that commits a shortcut drag.
The drag now retains ownership and Escape can cancel it. A focused local
input run passed 57 tests including matching releases, gesture mode,
compact navigation, drawer-to-Home and dock drops. Added an ignored
real-client keyboard test to the GitHub integration suite.

A04 checkpoint. The app drawer now has three browsing scopes, a drag
index built from the actual alphabet of installed names, and a centered
search toolbar. Replacing a query used to repaint the entire sheet. A
1920 × 1080 regression bounds the typing surface to 1030 × 182 and checks
that background and icon rasters survive. Hold a shortcut to open its menu
or keep dragging to remove the Home copy. Ten Android tests passed locally.
Reviewed light and dark drawer, search and Home fixtures. GitHub run
52314207949 passed all 26 integration tests including the new Android
Back sequence, focus transfer and matching keyboard events with two
real in-process Wayland surfaces.

A05 checkpoint. The 0.9.0 release added a two-column control center,
brightness and volume strips, MPRIS controls and swipe dismissal. The
fixed controls could obscure all the tiles on short outputs. Sliders now
scroll with the list below 480 logical pixels of usable height. A new
gesture can begin in a gap. The Android palette has a smaller header.
Verified matching targets at seven sizes from 320 × 640 through Full HD,
interrupted volume edits, notification replacement, outside taps and
dragging. At 1920 × 1080 both column rasters survive slider changes and
notification swipes. The levels raster occupies at most 672 × 130 pixels.
Inspected both palettes at 720 × 420. Strict Clippy and 15 focused tests
passed. System volume and physical touch remain unverified.

A06 checkpoint. Recents centers the selected live window and preserves
each client's aspect ratio. Drag sideways from a card or the backdrop,
swipe a card up to dismiss, or use the action strip for split, swap and
cancel. The empty state leads to All apps. Local checks passed 16 Android
tests including portrait cards and reachable controls at four sizes.
Added a three-client integration test. GitHub run 52368055998 previously
verified the keyboard switcher, tiling and restoration with two GTK clients
inside a private nested desktop. That run predates the new carousel.

A05–07 visual pass, 2026-12-29. The review branch now pairs the desktop
layout of BlissOS with rounded Pixel-style controls. Home has a single row
for search and favorites. Bloom is the new default. Explicit choices stay
in place. A right-click on the background opens Wallpaper & style. The
drawer reveals its rows in sequence. Both shade columns follow the drag,
with separate controls for switching a radio and opening its device list.
The two compact toggles control quiet mode and reduced motion.

The user limited this visual pass to 1920 × 1080. The [preview gallery](images/README.md)
contains renderer fixtures and a six-second animation sampled from the
shell's own springs. Reviewed both palettes, including a dark wallpaper
thumbnail that triggered a tiny-skia assertion before the subpixel glow
fix. The Full HD style regression follows pointer presses from Home,
selects a wallpaper and clock, waits for the writer and inspects a temporary
TOML file. It also checks that choosing a local swatch with an active
system palette persists the new source. Strict Clippy passed.

[Run 52369716632](https://github.com/coshelok/materialand/actions/runs/52369716632)
on d2fe19f covered the three-client Recents flow and the nested GTK session.
The review branch includes those checks. Physical touch, direct DRM,
host audio hardware and laptop-specific input remain manual follow-ups.
The [user guide](USAGE.md) covers navigation and split controls.

- [x] A08. Add Android Home widgets and interactive date selection, 2026-12-29.
  The focus timer supports pause, reset, a status-strip control and one
  completion notice. The player shares the shade's MPRIS worker. The
  style panel saves the visibility of each widget separately. The date
  picker shows the ISO week and the number of days from today.

At 1920 × 1080, the local pointer tests cover the widget switches,
saved settings, pausing in the status strip, cancelling a press and a
held pause across the deadline. The cache regression verifies that a
tick changes only the 392 × 200 dial and that a replacement player
invalidates a pending click. Calendar coverage includes dates in
adjacent months and a week spanning New Year. Strict Clippy passed.
The [new nine-second example](images/android-motion.mp4) and
[calendar](images/android-calendar-dark.jpg) use sample content and
the shell renderer. A physical output and a user's music app remain
unverified.

- [x] A09. Rework Android session controls, 2026-12-30. Power now separates
  action selection and confirmation. Each page has its own pointer targets.
  Keyboard confirmation starts on Cancel. The nested compositor disables
  host restart and power off. Power settings opens the profile page.

The [power gallery](images/README.md) includes native renderer fixtures
for direct and nested modes at 1920 × 1080. The Full HD input regression
uses an isolated state to exercise double-clicks, tab order, cancelling a
press outside its target and closing the test session. No system power
commands were issued. Physical shutdown and restart remain unverified.

The earlier window and launcher checkpoints below describe the foundation.
They do not count as verification of this new shell.

## Window controls and switching — 2026-12-28

The desktop-flow branch builds on the launcher work below. No new release.

- U13/U22. Server-side frames used to repaint an entire transparent client
  area on every title change. The title now has a reusable background.
  Three narrow, independently cached strips hold the rest of the shadow.
  At a 1918 × 979 client size, a title refresh touches 117,120 pixels
  instead of 2,061,312. The warm title, controls and copy took a median
  0.37 ms in a local release build. This measures CPU work only.
- U03/U08/U10/U11. A floating server frame has a rounded header, an
  exterior resize margin and edge cursors. Maximized and paired windows
  have straight edges. Fullscreen and client decorations keep their own
  surfaces. Double-click toggles maximize. Dragging out of a maximized
  or split layout waits for the replacement buffer while tracking the
  pointer. A [Wayland test](https://github.com/coshelok/materialand/actions/runs/52266326653/job/161632162855)
  covers a late restore, outer resize, double-click and interrupted drag.
- U03/U39. Alt+Tab uses a stable list of recent windows including minimized
  ones. Focus changes only on commit. Tests cover ordering, fitting, input
  ownership and disappearing windows. A physical keyboard, pointer, host
  intercepts and real applications still need an interactive pass.
- U03/U10. Super and the arrow keys now select a side in recent apps,
  focus either pane, nudge the divider, maximize, restore and minimize.
  Split sizing takes both clients' limits into account. A pointer drag
  moves the divider directly. Keyboard animation requests the destination
  size once per input batch. A terminal accepting a smaller, grid-rounded
  buffer can receive clicks again. A null-buffer unmap releases its partner.

## Launcher and application discovery — 2026-12-28

The current branch targets the application workflow after 0.8.0. No new
release has been tagged. See [controls](USAGE.md#search) and
[verification](VALIDATION.md#launcher-and-application-discovery).

- U23/U24. The old startup-only scan read just the top-level English entries.
  XDG precedence now covers nested desktop IDs, localized names and actions,
  session visibility, hidden overrides and metadata aliases. The worker watches
  application directories and publishes complete catalogs. Tests exercise a
  missing root, installation, icon replacement, rename, removal and reinstall.
  Icon themes and symlink targets outside the watched trees need a rescan.
- U21/U22. Initial icon decoding moved off the compositor thread. File, PNG
  and retained pixel limits produce fallbacks. Only visible search rows are
  cached. Initial desktop metadata discovery is still synchronous. Startup
  timings and whole-session memory budgets remain open.
- U27/U29. The app grid remains the default. Scoped window and Settings
  browsing, ranked multi-term search, grapheme-aware deletion and shared
  scrolling, picking and launch geometry now have regressions. Page and End
  keys used to scroll without moving selection. Keyboard selection stays
  visible through a resize and follows the selected app or window when a
  catalog refresh or title change reorders results. Shaping, bidi, IME and
  full UI translation are open.
- U03/U16. Press ownership is cleared on catalog changes and search edits.
  Closing retains the displayed results until the spring settles. Refresh
  preserves stored Home cells and pins. Malformed pins block writes until
  repair and restart. Full seat and interactive drag checks remain open.
- U30. Exec errors and early nonzero exits now produce redacted local notices
  and transient feedback. Quiet mode and stale launch origins have regressions.
  A two-second exit check cannot diagnose failures inside an external launcher
  that has already returned success.
- U33/U39. Cargo supplies the CLI version. CI checks the staged binary and
  release tag. The new Full HD test inspects selected pixels in both palettes.
  Broader scene coverage and real device validation remain open.

Local checks passed for formatting, cargo check, strict Clippy, 297 default
tests, two offscreen EGL tests, release build and staged installation. The
sandbox denied Wayland socket transfers and D-Bus binding. The [CI integration
job](https://github.com/coshelok/materialand/actions/runs/52218261889/job/161477875857)
passed all 18 opt-in tests on the implementation commit. The previews do not
establish nested desktop, physical seat, audio or GPU performance behavior.

## Release 0.8.0 — 2026-12-12

The Desktop Experience Update is tagged and published. [Release notes](RELEASE_NOTES.md)
This release includes the Smart Dock navigation and settings work below, spring
motion, system-palette naming, media controls, notification actions, grouping
and quiet mode, launcher search and app-menu window/action rows.

Verification on 2026-12-12: 271 default tests passed with 27 ignored by the
default run. A separate opt-in run passed 14 native Wayland client tests plus the
private-D-Bus notification and media tests; two offscreen EGL tests also passed. A
nested session checked tile ordering/hiding/reset, palette migration, search and
sound descriptions; it could not test a physical seat. Physical touchpad
gestures, audio switching, direct DRM startup and logout from a local TTY
remain open.

The 0.8.0 binary lacked a `--version` option. The launcher checkpoint
above records the follow-up on U33 and U39.

## Smart Dock navigation and settings — 2026-12-12

- [x] Preserve focus history across Home and route app activation to the most recently used matching window. Keep other windows reachable.
- [x] Handle Back one layer at a time in shell panels. Switch between tasks with a horizontal three-finger swipe on the workspace.
- [x] Keep compatibility with existing palette exports and settings. Use system and local palette names in the UI and new files.
- [x] Show output devices from the Sound tile. Confirm the new default from the audio server and show failures.
- [x] Add ordering and visibility controls for Smart Dock tiles and tray items. Use the same geometry for rendering and hit testing.
- [ ] Exercise physical touchpad gestures, audio switching, direct DRM startup and logout from a local TTY.
- [x] List individual windows and declared desktop actions in the app menu. Restore minimized tasks and ignore clicks on windows that closed during selection.
- [x] Continue with media controls, notification actions, grouping and Do Not Disturb, then app, window and settings search. Implemented and covered by unit, private-D-Bus and native Wayland tests; visual checks remain in VALIDATION.

At the Smart Dock checkpoint, formatting, cargo check, strict Clippy and 264
default tests passed. Of 24 opt-in tests, 13 native Wayland client tests, one
private D-Bus test and two offscreen EGL tests passed separately. The release
run at the top of this file supersedes these counts. The client tests cover Home, a
three-window swipe, restoring an individual minimized window and a stale row
after client destruction. The gesture inputs were injected in the harness.
The nonblocking writer test now retries a busy lock as the frame loop does.
It passed 100 consecutive runs.

In an isolated nested session at 1908×1026, the GTK client reordered, hid and
reset tiles through the settings socket. It read an old configuration and
migrated the copy on save. The settings pages for appearance, tiles and sound
were inspected. One audio output was reported and matched the default.
Output changes were tested with simulated command responses. No host audio
setting was changed. The host fullscreen request was cancelled.

The release was built offline without DISPLAY or WAYLAND_DISPLAY. A staged
installation in a temporary directory passed configuration creation, validation,
compaction and backup checks. The sandbox exposes no /dev/dri devices and
libseat could not open a session, so no direct-session claim follows from this.
Local logs live under `target/validation/desktop-check-9wky_a4a/`.

## Spring motion — 2026-12-05

Click ripples now share the analytic spring integrator with windows and shell
panels. Radius reaches 99% at the configured ripple response time. Window
entrances can rebound before settling exactly at client size. The spring keeps
subpixel position and velocity across frames and direction changes. Enabling
reduced motion settles active switches, presses and overview motion.

Verification: formatting, strict Clippy, release build and 255 default tests
passed, as did both offscreen EGL rendering tests. All 10 opt-in native
Wayland client tests passed in the desktop session, including minimize/restore, delayed configure and transformed input.
At 1920×1080 in nested Smart Dock mode, a recording captured rapid launcher
reversal and a terminal opening from its pin. The reduced-motion run showed the
launcher switching directly to its final size. Local capture:
`target/validation/spring-motion-SkwdP6/spring.mp4`. Physical DRM/VRR
presentation remains unmeasured.

## Previous objective — 2026-12-01 (released as 0.7.0)

The user approved this desktop for the 0.7.0 release. [Release notes](RELEASE_NOTES.md)

Use Bliss OS Smart Dock as the desktop reference. Source Material roles from the system palette export. Keep the optional Pixel tablet layout. The single-output desktop reserves the taskbar for maximized windows and gives fullscreen clients the entire output.

- [x] Smart Dock, app menu and tray share logical output coordinates. The clock face and date label have individual targets. At 1920×1080 a click at (12,145) left the calendar closed, and (1250,145) opened it. The launcher and shade opened above opposite ends of the taskbar.
- [x] The Settings tile opens the searchable Settings client. System palette light/auto switching and reset worked in the nested session. The Displays page reported the host output at 1920×1080 and 144 Hz.
- [x] The schema migration backs up an existing v1 file, migrates tablet defaults, and preserves explicit classic desktop preferences. Favorites and workspace positions have independent storage.
- [x] A GTK Wayland client reported maximized → fullscreen → restored sizes of 1920×1024 → 1920×1080 → 1920×1024 and 1366×712 → 1366×768 → 1366×712. Returning the nested host to Full HD reflowed the live window. A 360×220 transient kept its requested size.
- [x] The Settings capture contains the exact exported surface, card, primary and text RGB values in both selected modes. The latest release passed formatting, strict Clippy and 255 tests. Twenty-one opt-in tests were skipped by the default run.
- [ ] Exercise the direct DRM mode change, confirmation timeout, hardware brightness and device selection on a physical seat.
- [ ] Compare spacing, symbols and animation timing against matching captures of the reference systems. Visual parity remains an estimate.

## Previous objective — 2026-11-21

Follow the reference-led brief in [Hybrid redesign](HYBRID_REDESIGN.md). Start with everyday controls and sender identity in the tablet shade, then Home, the drawer, Recents and gesture transitions.

## Previous checkpoint — 2026-11-11

Latest reference confirmation (2026-11-12): Pixel Tablet with Material 3
Expressive, the 2025 generation. Treat this as the primary visual and motion
reference when continuing the redesign. Existing hybrid implementation is a
checkpoint, not evidence of visual parity with Pixel Tablet.

Current handoff: the active objective remains Material styling combined with
PixelOS/Android arrangement. Palette light/dark Full HD previews were inspected;
24 static previews and the release build passed. A subsequent palette reveal-band
fix prevents cards being split between moving strips; 253 CPU tests and Clippy
pass. Rebuild and motion verification for that final fix remain pending. See
`HYBRID_REDESIGN.md`, "Verified checkpoint and reveal alignment".

The active goal is a complete hybrid redesign: system Material colors with
Android/PixelOS arrangement. This supersedes both the earlier exact Pixel copy
and the completed research-only request. Keep 1920×1080 visual acceptance.
Read `docs/HYBRID_REDESIGN.md` for the current implementation checklist and
`docs/DESIGN_REFERENCES.md` for primary sources. Do not stop at research or claim
the previous tablet implementation already satisfies this new brief.

## Previous implementation priority — 2026-11-04

The previous task was a **complete visual reconstruction of Pixel Tablet with
Material 3 Expressive (September 2025), at 1920×1080**. This user instruction
supersedes the general priority order below for the present iteration. Read
`docs/TABLET_REDESIGN.md` first after context recovery. Do not substitute further
window-policy engineering for visual progress. Visual previews use Full HD only;
functional/protocol/numerical tests retain meaningful independent inputs.


Current checkpoint: `TABLET_REDESIGN.md` (2026-11-11) records the Full HD
reconstruction, sequential shade-row movement with matching hit coordinates,
Home indicator and recents identity capsules. 249 tests and Clippy passed including
the final backdrop-opacity adjustment; the release build, CLI configuration check
and full decoding of all three Full HD shell motion videos passed. Precise Pixel
fidelity is **not** verified; reference screenshots/video
are needed before further speculative visual changes.


## Rules and priorities

- Prioritize correct window/input behavior and preservation of user work, then
  smoothness, visual consistency, usability, and broader compatibility.
- `[ ]` pending; `[~]` in progress; `[x]` implemented and verified as described.
- "Based on code inspection" does not mean a defect has been observed in a live session.
- Major features (XWayland, monitors, IME, portals) remain explicit tasks;
  partial stubs must not be presented as completed implementations.
- For each fix, record the cause, changes, verification, and remaining limitations.
- Do not replace the user's task with architectural rewrites for their own sake.

## P0 — incorrect behavior and loss of control

- [x] **U01. A window reappears after its close animation.** Based on code inspection:
  `take_closed_windows` removes the fade-out before `send_close`; the live window
  becomes opaque again. Test a slow client, rejected close, save dialog, repeated
  close, and reduced motion. Never hide a save dialog or leave an invisible
  window holding keyboard focus. Verified by the 2026-12-12 native Wayland
  rejected-close/save-dialog test.
- [x] **U02. An app takes focus without user interaction.** The activation handler
  ignores token data. Validate seat/serial/source/age, consume tokens, and remove
  expired ones; legitimate activation must keep working. Verified by the
  2026-12-12 native Wayland activation-token test.
- [~] **U03. Clicks or keyboard input reach an invisible or moving window.** Check
  opening, closing, split, recents, popups, and VT switching; rendered and input
  coordinates must agree, and consumed presses must have matching releases.
- [~] **U04. The interface stalls when changing themes or moving shortcuts.** Possible
  cause: reading/validation/`fsync` and cache warming on the main thread. Measure;
  move slow writes off the thread while preserving ordering, errors, and data integrity.
- [x] **U05. Settings save failures are invisible.** Theme/palette errors currently
  go to the log. Show a clear status and a retry action; never silently overwrite
  a corrupted user configuration file.

## P1 — windows and motion

- [x] **U06. Animations slow down when frames are missed.** Entrance caps each step
  at 1/30 s, Spring at 0.05 s. Preserve elapsed motion time after the first frame;
  protection against long idle periods must not stretch ordinary animations.
- [x] **U07. Minimizing happens abruptly.** Reversible presentation-only minimize/
  restore implemented in T02 of `TABLET_REDESIGN.md`; focus/input are removed
  immediately. CPU checks pass; the 2026-12-12 native Wayland minimize/restore
  test also passed.
- [~] **U08. Maximize/fullscreen changes geometry abruptly.** Add an interruptible
  transition synchronized with configure/commit; test returning from fullscreen.
- [~] **U09. The shade, launcher, and recents do not follow finger movement.**
  Continuous progress, distance/velocity settling, cancellation and ownership are
  implemented with CPU regressions. Real touchpad tracking and presentation remain
  to be checked in a direct session; see the 2026-10-28 handoff.
- [~] **U10. Split stretches text and window controls.** Risk identified in code:
  nonuniform scaling before the new buffer arrives. Reproduce with a slow client;
  coordinate transitions and resizing without distortion or incorrect clicks.
- [~] **U11. Window corners and shadows are inconsistent with recents.** Define a
  policy for CSD/SSD and normal/maximized/split/fullscreen states; preserve protruding
  popups and transparency, and avoid duplicate borders/shadows. Do not force borders
  on all CSD clients.
- [x] **U12. Server-side window buttons do not respond to hover/press.** Add states,
  trigger on release inside the original button, and cancel on exit/input reset.
  Verified by the 2026-12-12 native Wayland titlebar release/cancellation test.
- [x] **U13. Resizing or changing a title causes stutters.** The window controls
  checkpoint above records the split frame and CPU benchmark. Regression
  tests cover narrow windows, long titles, control bounds and buffer sizes.
- [ ] **U14. The shell is dark, but apps remain light.** Propagate theme preferences
  through proper session-local Settings portal/toolkit integration; do not change
  the parent desktop's settings when running nested.
- [x] **U15. The same app has different icons in the launcher, titlebar, and recents.**
  Use shared app identification and original artwork, with a fallback when missing.
- [~] **U16. Rapid opening, closing, and theme reversals cause jumps.** Check
  interruptions and reversals of every transition; preserve current pose/velocity,
  the final frame, and reduced motion. Repeated actions must not accumulate animations.
  The 2026-12-05 spring pass covers ripples, window entrances and shell panels;
  every transition still needs interruption/reversal checks.

## P1 — responsiveness and background operations

- [ ] **U17. Nested mode consumes CPU/battery while idle.** Replace polling at the
  display refresh rate with event/deadline waits without delaying clients or animations.
- [x] **U18. Notifications and toggle results appear late.** Worker channels should
  wake the event loop instead of waiting for an idle tick that can take a second.
  Implemented: services, settings and media call the event-loop `Wake`; no idle-tick
  dependency remains. Physical latency still needs measurement on the target laptop.
- [~] **U19. Bluetooth delays Wi-Fi and vice versa.** A shared worker and external
  commands serialize operations. Separate queues/updates, consider persistent D-Bus,
  and show actual state, errors, and a clear busy indication. One persistent system
  bus and event-driven snapshot refreshes are implemented; external commands still
  share the worker, so a slow action can delay another.
- [ ] **U20. Cannot connect to a new secured Wi-Fi network or a new Bluetooth device.**
  The current interface is limited to nmcli without password entry and paired
  Bluetooth devices. Complete flows for secrets, pairing, and cancellation are needed.
- [~] **U21. Startup is slow with a large app catalog or heavy icons.** Measure startup;
  bound decoding and resource loading, show fallbacks, and avoid blocking the first
  usable frame.
- [~] **U22. Memory growth and stuttering at high resolutions.** Measure CPU/GPU caches,
  repeated tile rasterization on press, hidden layers, and damage; set cache budgets.
  Do not claim performance gains without measurements.

## P2 — everyday usability and visual refinement

- [x] **U23. Newly installed apps do not appear until restart.** Refresh the catalog
  and icons when XDG application directories change.
- [x] **U24. Incorrect or extra menu entries; names are not in the user's language.**
  Support localized Name, OnlyShowIn/NotShowIn, nested desktop IDs, and correct XDG
  precedence; preserve working Exec/TryExec/Hidden behavior.
- [ ] **U25. Icons have inconsistent visual sizes and weights.** Define a shared
  optical area and padding, preserve original logos, and check real app catalogs.
- [ ] **U26. Shade labels turn into ellipses.** Confirmed in 320 px previews.
  Use adaptive layouts and wrapping; test long Russian labels and text scaling.
- [~] **U27. Text, emoji, and complex scripts render incorrectly.** Add shaping,
  bidi, fallback fonts, shell string localization, and correct Unicode search editing.
  Rendering currently operates on individual `char` values.
- [ ] **U28. The main shade is overloaded with appearance settings.** Move detailed
  palette selection to a separate page; preserve accessibility and back navigation.
- [x] **U29. Home and launcher are too similar; large catalogs are awkward to use.**
  Preserve free Home cells; improve search/navigation/grouping without imposing a new UX.
- [x] **U30. An app fails to launch, but the user does not know why.** Child process
  stdout/stderr are currently suppressed. Provide a clear launch error and accessible
  diagnostics without exposing private data.
- [x] **U31. Notifications cannot be opened or acted on.** The server currently
  advertises only body/persistence. Implement actions and activation consistently
  with U02; do not advertise a capability before it works. Actions are now
  advertised and emitted; the private-D-Bus test covers default and named action
  invocation. Grouping and quiet mode have unit tests.

## P2/P3 — installation and expected desktop capabilities

- [x] **U32. Fonts and icons disappear after installation on another computer.** Add
  an installer and resource paths outside the checkout; test launching from an
  arbitrary working directory without the sources.
- [x] **U33. The diagnostic version does not match the release.** `-V` and
  `--version` use the Cargo version. CI checks the release executable and
  staged installation against it and compares tag pushes with that version.
  Exercise the tag condition at the next actual release.
- [ ] **U34. Everything is tiny on HiDPI; a second monitor does not work.** Implement
  scaling and multiple outputs with consistent input/render/window coordinates;
  a separate work phase.
- [ ] **U35. Legacy/X11 apps do not launch.** Add XWayland and window/input integration
  as a separate phase; native Wayland is currently a documented limitation.
- [ ] **U36. The tablet interface cannot be controlled with a touchscreen.** Touch
  input, ownership/cancellation, an on-screen keyboard, and text-input/input-method;
  a separate phase.
- [ ] **U37. The session cannot be securely locked.** Implement session locking with
  correct crash/VT-switch behavior; do not substitute a decorative panel for a lock.
- [ ] **U38. Screen sharing, recording, and some portal flows do not work.** Test file
  picking and activation on a private bus; implement the required portals and capture
  with clear user choice/permission; a separate phase.
- [~] **U39. Regressions are discovered only after users update.** Enable integration
  Wayland/D-Bus/EGL tests in suitable CI jobs and visual regression checks at reference
  sizes/themes; maintain a separate manual GPU/VT/hotplug/real-app matrix. The CI
  integration job excludes manual `write_*` generators. The default suite
  covers the Smart Dock launcher in light and dark themes.
- [ ] **U40. Hardware/nested-mode limitations are unclear.** Make disabled/unavailable/
  error states consistent for brightness, Night light, radios, and gestures; show
  a brief reason and an available action without fake toggles.

## Verification matrix

- GTK CSD, Qt, Electron/browser, SSD terminal, transparent terminal, video.
- Long titles, popups outside parent bounds, subsurfaces, save dialogs, slow clients,
  rejected close requests, and multiple windows from one app.
- Light/dark, compact/wide, normal/maximized/fullscreen/split/recents.
- 30/60/144+ Hz, irregular intervals/missed frames, reduced motion.
- Real DRM/VT/hotplug and nested sessions; mockups do not replace these checks.

## Continuation / handoff

> Historical. See the first section for the current release checkpoint. The notes
> below record earlier design iterations and their evidence.

**Active goal: complete Google Pixel Tablet redesign.** On 2026-11-03 the user
explicitly expanded the task beyond improving the existing appearance. Continue
from `docs/TABLET_REDESIGN.md`; its T01–T08 packages cover the complete shell,
window behavior and transitions. Do not treat the taskbar pass as completion.


2026-11-03 (full tablet redesign continuation): added the unified wide Home shelf,
animated Home/app taskbar positioning, fading Home content, centered tablet power
modal and output-resize reflow. Shared input geometry follows these surfaces;
closing power menus block click-through. Minimize now follows the animated taskbar
icon instead of a stale screen coordinate. Home remains ready beneath recents'
own crossfade; the taskbar capsule has an independent spring. 245 CPU tests pass,
17 ignored; Clippy
all-targets passes. Static and motion previews are regenerated; the final release build,
`--help` and `--check-config` pass; both offscreen EGL tests pass. Authoritative status and integration edges are in
`TABLET_REDESIGN.md`. Full redesign remains in progress, especially mode transitions,
split proportions, moving minimize destinations and native-session acceptance.


2026-11-03: user selected Google Pixel Tablet as the visual reference. Current
implementation restores a functional tablet taskbar with pinned/running apps,
reserved window/home space, neutral Material surfaces and circular app artwork.
It moves down with drawer/shade expansion; input follows its visibility. Large
landscape home layouts gain a real clock/date header linked to the calendar.
Wide shade columns are centered and width-limited; overlays can cover the taskbar.
The taskbar also works in recents, including its pin/Home context menu and keyboard
selection. Full suite: 236 passed, 14 explicitly ignored. Focused menu regression
and Clippy all-targets pass after the final keyboard-priority fix. The first
48-image sweep passed; light/dark landscape Home, narrow Home and wide dark shade
were inspected. Final preview regeneration and release build are in progress.
Preserve earlier motion work and the user's deletion of release notes; no
commit/install/restart requested.

2026-11-02: animation refinement requested. Shade, drawer and recents now use
their configured entrance spring on opening and 1.8 times its stiffness with at
least critical damping on dismissal. Retargeting preserves position and velocity;
a closing fling is stopped at zero so hidden panels cannot bounce back onscreen.
Shade content and drawer/shade scrims use a quintic opacity curve with flat
endpoints. Gesture velocity filtering uses a 24 ms time constant instead of a
fixed weight per event. Existing reduced-motion and gesture ownership behavior
is retained. New regressions cover reversal continuity, refresh/event cadence,
fast flings and bounded monotonic opacity. Verification: 234 tests pass, 14
explicitly ignored; Clippy all-targets with warnings denied, formatting and diff
checks pass. Release build, `--help` and `--check-config` pass. All three regenerated
motion videos decode successfully; their final closing segments decrease to zero
without rebound. Opening and closing frames were inspected; README GIF refreshed.
Previous videos/trajectories are in `target/visual-audit/before-motion-20261102`.
Previews remain synthetic: direct-session frame pacing and touchpad feel are not
verified. No install, session restart or user-config changes performed.
Preserve the pre-existing user deletion of `docs/RELEASE_NOTES.md`.

2026-10-28: the user resumed U09 and specifically requested sequential shade reveal.
Implemented continuous three-finger shade/drawer and four-finger recents tracking
through direct-session libinput events. Holding freezes progress; reversal stays
with the same panel. Release uses distance and recent velocity (discarded after a
100 ms pause); cancellation restores the starting open/closed state. Keyboard,
pointer, axis input, seat reset and output resize cancel an active drag. Reduced
motion retains the threshold action without intermediate animation.

Fullscreen tablet shade content now stays at native size while a rounded contour
expands downward. Header, brightness, tile rows and notifications fade in by
expansion phase; closing reverses the same phases. Hidden content cannot receive
clicks. Cached rasters are reused; settled frames retain their original draw count.
Implementation: `src/input/gestures.rs`, `src/shell/shade_reveal.rs`, shell/overview
motion APIs and input interruption hooks. U07/U08 remain subsequent work.

Verification: 229 tests pass, 14 explicitly ignored; Clippy all-targets with warnings
denied and the explicit offscreen EGL reveal test pass. Regressions cover hold,
reversal, cancellation, foreign-device events, velocity versus paused release,
interruptions, reduced motion, resize, cache reuse, native proportions and hit
bounds. Three synthetic motion previews cover shade/drawer spring motion and a
scripted shade drag/hold/reversal (`target/visual-audit/expressive-*.mp4`); README
GIF refreshed. These are painter previews, not live touchpad captures or FPS
measurements. U09 remains `[~]` pending the direct-session checks in
`docs/VALIDATION.md`. Do not repeat implementation on context recovery.
Release binary rebuilt at `target/release/materialand`; `--help` and
`--check-config` pass. Formatting and `git diff --check` pass; all three motion
videos pass complete ffmpeg decoding. No session restart or installation performed.

2026-10-23: U01/U02/U12 are implemented, pending execution of the new protocol tests
in a normal environment. U06 is verified by CPU tests. U15 is implemented and checked
with CPU/pixel tests and a static preview of actual installed icons. U32 is verified
through isolated font loading and staged installation. U03 fixes an old release
reaching a new overlay; the full transformed-input matrix is still needed.
U03 also accounts for transformed hits on content outside xdg geometry; the new
protocol test still requires a normal environment. U04/U05: appearance writes moved
to a worker, with errors/Retry implemented in the shade header. Unnecessary prewarming
was removed from theme handlers after measurement. Next for U04: first-frame cost
of a new theme and workspace/pin writes; U18 covers waking the loop when background
writes complete. U03 still needs full popup/grab/split verification in a session.
Do not repeat completed implementation work. Other major phases have not started.
The initial working tree was clean. Initial audit checks: fmt/Clippy passed,
208 unit tests passed, 7 ignored. Two additional offscreen EGL tests passed.
Wayland tests hit `Operation not permitted` on socket sendmsg; private D-Bus does
not start in the sandbox. The preview generator passed (82.94 s); its images in
`target/visual-audit` use synthetic clients and a fixture app catalog.

Before implementing more changes, read the relevant code/tests: the earlier audit
contains hypotheses and observations, not an unconditional solution specification.
Do not hide unsaved work for the sake of an attractive close animation. Record the
results of each completed task below.

## Work log

- Created this list and the root `AGENTS.md`, directing future work here.
- U01: removed speculative fade-out of a live client. Close is sent immediately,
  and the window stays accessible until unmap/destroy. Added a protocol test for
  rejection, repeated close, save dialogs, and reduced motion; execution requires
  a normal environment. Snapshot animation of a confirmed disappearance remains
  part of U16.
- U06: removed step caps from active analytic springs/entrance/ticker; the first
  frame after idle remains bounded. Regressions for 10–360 Hz, irregular intervals,
  and long pauses pass. Full suite after U01/U06: 210 passed, 8 ignored.
- U02: added a history of actually delivered input, owner/seat/serial/focus checks,
  a 5 s lifetime, bounded single-use tokens, and reset on focus changes, VT switches,
  or entering an overlay. Two unit tests pass; the new client protocol test compiles
  but needs execution outside the sandbox. Changes remain under overall review.
- U39: added a separate CI job for ignored Wayland/D-Bus/EGL tests, excluding local
  preview generators. Remote CI has not run; visual regression is not implemented yet.
- U12: added hover/press states for SSD buttons, with actions only on release over
  the original button of the same window, and cancellation on exit/overlay/reset/
  destruction. Two CPU tests pass; the protocol test for cancellation, overlay,
  and exactly one close compiles. After U12: fmt/Clippy passed, 214 passed, 10 ignored.
- U15: shared resolver for dock/SSD/recents, with exact desktop ID taking precedence
  over name/command matches; original icons preserve aspect ratio/alpha, with the
  existing fallback when missing. Launcher uses the same painter. Two CPU/pixel
  tests pass. The installed-icon generator passed: 28/32 icons; inspected
  `target/visual-audit/installed-app-identities.png`. These are real icons on
  synthetic cards, not a session capture.
- U32: added `packaging/install.sh` (PREFIX/SESSIONDIR/DESTDIR), resource lookup in
  XDG data directories and beside the installed binary before falling back to the
  checkout. The installer bundles Roboto, Material Icons, and codepoints together.
  Added a loading check from an isolated installation tree without source/system-font paths.
- U32: the loading test passed; staged installation into `/usr/local` and a custom
  prefix containing a space passed from `/tmp`: all resource files and the desktop
  entry were compared, and the installed binary runs `--help`. A real session without
  the checkout has not been run. CI now also checks staging; remote CI has not run.
- U03: opening an overlay could route the release of an already held button to the
  new launcher's scrim after clearing press ownership. That release is now consumed
  once; VT reset clears the flag so the next click is not lost. The new CPU regression
  passed; the U12 protocol test uses the actual overlay-reset path.
- Before pausing at the user's request, built the release: `target/release/materialand`;
  fmt/Clippy, 218 CPU tests, and 2 EGL tests passed at that point, with 10 ignored.
  Later checks and rebuilds are recorded at the end of this log.
- U03: the inverse presentation transform uses the same rounded anchors/offsets as
  rendering. Protruding popups/subsurfaces/CSD are checked in source coordinates so
  clicks during entrance/split do not pass to the window underneath. The CPU transform
  regression passed; the new protocol scenario with content outside xdg geometry
  compiles, but execution in the restricted environment is unconfirmed. Full scaled
  input delivery was not added: clicks are still consumed during motion.
- U04/U05: the bounded appearance worker keeps only the latest pending write,
  serializes parse/validation/fsync/rename outside the UI, and waits for the final
  write on normal shutdown. Stale results are ignored. The shade shows the failure
  reason and Retry, preserving invalid configuration files; status clears only after
  the current write is confirmed. Tests passed for blocked writes/1000 requests/
  ordering/shutdown, stale failures, invalid TOML and recovery, plus Retry hit testing
  at 320/1280, including notifications/scrolling. Generated four
  `appearance-error-{light,dark}-{320,1280}.png` images and inspected compact light.
  The error is visible in the shade; there is no separate toast. Worker results are
  still collected on tick; a dedicated wakeup remains U18. Workspace/pin writes are
  still synchronous, so U04 is not fully complete.
- U04: removed synchronous prewarming from theme/variant handlers: it painted the
  topbar/dock hidden in tablet mode and layers before actual frame construction.
  Explicit `measure_theme_input_preparation` measurement, debug CPU, 1280×800,
  without windows or disk writes: before the change, first switches took 1.37–1.41 s
  (home), 532–537 ms (shade), and warmed calls about 1 ms; afterward, 0.81–0.85 ms
  across all six calls. This measures input handler cost, NOT total frame latency
  or physical FPS. Visible layers are still prepared in `build_ui`; cold rasterization
  remains a separate U04/U22 concern. The profiling test is excluded from integration CI.
- Results of this pass: fmt/Clippy and `git diff --check` passed; 222 tests passed,
  13 ignored (protocol/D-Bus/EGL tests, preview generators, and CPU timing). Two EGL
  tests passed separately. The existing configured_session test now waits for the
  worker before reading the saved file; functional save checks are preserved.
- Built the updated release after U03/U04/U05 (`cargo build --release --locked
  --offline`, 2m15s); ran `target/release/materialand --help`. No system installation
  or graphical session launch was performed.

### Android animation continuation — 2026-12-30
Completed the interrupted context-menu motion implementation: cached raster,
shared drawing/input transform, non-interactive exit snapshot, same-anchor
reversal and reduced-motion behavior. Preserved the pending Home drawer,
notification swipe and rounded window/Recents changes. Added Full HD menu
and portrait/landscape window morph regressions. Local all-targets check,
strict Clippy, rustfmt and git diff --check passed; 341 tests passed, 38
ignored (25 focused Android tests passed). These are code/fixture checks;
interactive session visuals, GPU performance and physical gestures still
require verification. No publication or installation performed.
Five additional opt-in checks passed on the laptop: Android Back and Recents
with real xdg-shell surfaces, app-menu window restoration, opening-window
input ownership, and the offscreen software EGL rounded-preview regression.
The first release build was terminated by the command runner's time limit,
not a reported Rust error; a dedicated long-running build was started.
The second optimized build completed successfully (2m23s); the new binary
at target/release/materialand reports 0.10.0. No graphical session was started.
