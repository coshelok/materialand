# Pixel Tablet 2025 — Full HD reconstruction

> Historical implementation brief. The active goal now combines DMS Material
> styling with PixelOS/Android layout; see `HYBRID_REDESIGN.md`. Preserve this
> checklist as evidence of existing work, not as the current acceptance target.

## Active brief (2026-11-04)

Rebuild the visual shell around **Google Pixel Tablet, Material 3 Expressive
(September 2025)**. The user explicitly selected this generation. The acceptance
viewport and visual artifact matrix are **1920×1080 only**. This supersedes the
older adaptive/tablet-polish plan below. Do not spend the next iteration expanding
window mechanics while the visual reconstruction is incomplete.

Primary reference: [Google's September 2025 Pixel Drop](https://blog.google/products-and-platforms/devices/pixel/september-2025-pixel-drop/).
[Official tablet shade image](https://storage.googleapis.com/gweb-uniblog-publish-prod/original_images/Pixel_Tablet_Material-Expressive_04.png).
The image endpoint is indexed by search, but the tools have not delivered its
raster locally. Do not claim measured pixel equivalence or visual comparison with
that source until actual image inspection is possible. Existing synthetic preview
images are application output, not evidence of reference fidelity.

## Visual reconstruction checklist

- [~] **V01 Home:** full-width 1728 px composition at Full HD, larger icons,
  real local-time clock, At a Glance/date, search beside the app shelf; remove
  the old 1120 px centered workspace. Preserve saved shortcut identities.
  Bottom Home indicator is painted and supports mouse return/cancel.
- [~] **V02 Shade:** unified backdrop, independent notification cards, readable
  control typography, state-dependent Expressive shapes, shared drawing/input
  geometry, fixed Clear all footer. Inspect expansion and reverse gestures.
- [~] **V03 Drawer:** Full HD content grid and search proportions, coordinated
  Home/taskbar transition. Final reference composition still pending.
- [~] **V04 Recents/windows:** match reference card proportions, app headers,
  split affordances, taskbar and transitions. Reuse existing behavior; do not
  confuse functional mode-transition work with visual acceptance.
- [ ] **V05 Secondary surfaces:** calendar, power, connection/style pages,
  app menus, press/hover/focus states, palette and typography consistency.
- [~] **V06 Motion:** compare full opening/closing/reversal sequences at Full HD,
  with native-size text, spatial springs and reduced-motion endpoints.
- [~] **V07 Validation:** Full HD light/dark stills and videos only; retain
  unrelated functional/protocol/math regressions. Inspect screenshots before
  updating README artifacts. Build the resulting release binary.

`navigation.visual_profile = "pixel_tablet_2025"` selects the coherent built-in
layout even with an old complete config file. `"custom"` uses individual geometry
overrides. Neither mode rewrites user settings; appearance, fonts, icons, input
and animation preferences remain user-controlled.

## Current checkpoint — 2026-11-11

- Home, drawer, mixed-size quick controls and individual notification cards now
  use the Full HD composition. Home has a native-raster scalloped local-time clock;
  original application artwork remains intact. The Home indicator supports mouse
  return and release cancellation, including from recents.
- Shade rows now translate independently with expansion progress, preserving
  the parent spring's rebound. Their alpha is monotone; rendering and pointer
  inverse mapping use the same per-row displacement. Scrolling and reverse
  gestures reuse cached native-size text. A rendered-Wi-Fi hit regression checks
  pointer mapping against actual emitted layer coordinates.
- Recents now uses larger app-identity capsules and no redundant normal-state
  heading. Empty-state and split-selection instructions remain. The rest of its
  action/menu composition still needs reference work.
- The Full HD preview generator completed: 14 light/dark PNGs, each exactly
  1920×1080. Three 108-frame motion videos also decoded successfully at that
  resolution. Early shade/launcher frames and settled recents were inspected.
  Inspection found residual Home text during shade entry; backdrop opacity now
  reaches its endpoint before the staggered content finishes appearing.
- Final verification, including the backdrop-opacity adjustment: 249 CPU tests
  passed, 20 explicitly ignored; Clippy
  all-targets passed. The release binary and `--help`/`--check-config` passed.
  All three final motion videos passed full decoding and 1920×1080/108-frame
  checks (`target/validation/fullhd-video-verification.json`). The release build
  completed successfully; no build process remains pending.
- Window lifecycle (180 frames) and geometry/mode (144 frames) diagnostic videos
  were also regenerated at 1920×1080 and fully decoded. Evidence:
  `target/validation/fullhd-window-video-verification.json`. These use synthetic
  clients and do not establish real-application behavior or Pixel fidelity.

Evidence: `target/validation/fullhd-final-{tests,clippy,previews,motion,build}.log`;
images/videos: `target/visual-audit/`. These establish our output and input
behavior, not a verified match to Google's reference or physical frame pacing.
No installation, compositor restart, commit or publication was performed.

### Fidelity gaps that remain

Reference raster/video inspection is still unavailable: public Google image
fetches fail DNS resolution, and the connected BCD reader returned errors/timeouts.
Do not replace reference measurement with further speculative styling. Request
accessible screenshots and a short screen recording of the selected Pixel Tablet
2025 generation for Home, shade, recents and system panels.

The bundled typography/icons and abstract wallpaper are not verified Pixel assets.
Shade controls still reflect implemented Linux services; secondary system pages,
recents action menus, notification grouping/actions and complete window transition
choreography have not passed reference acceptance. V01–V07 remain incomplete.


## Deferred implementation handoff

Configure/commit-aware mode transitions and uniform split-buffer clipping are
implemented in the worktree. Latest CPU suite before this visual pass: 247 passed,
20 ignored; Clippy and two explicit EGL tests passed. Native-client execution
failed on Wayland socket writes (`Operation not permitted`). Mode-preview encoding
completed. These changes are included in the current release build but have
not received real-session acceptance. Keep the work; do not mark it complete.

## Historical foundation (superseded priorities and size matrix)

# Google Pixel Tablet redesign

This is the active product plan requested on 2026-11-03. The user explicitly
selected Google Pixel Tablet and then expanded the task to a complete shell
redesign, including windows, movement and transitions. Earlier cosmetic passes
are foundations, not completion of this goal. Read this file and `docs/TODO.md`
after context recovery. Preserve existing changes and the deleted release notes.

## Reference and scope

Use Google's Pixel Tablet interface as the visual and interaction reference,
adapted to native Linux applications. Home, drawer, taskbar, shade, recents,
window management and system menus must use one layout and motion language.
Keep functional controls, original app identities and saved workspace data.
Do not fake Android services, client capabilities or live validation.

## Work packages and acceptance

- [~] **T01 — Tablet composition.** Home with date/clock, adaptive shortcut grid,
  search and functional taskbar. Both themes and portrait/landscape layouts.
  Taskbar launch, restore, pin/unpin and recents access implemented; final visual
  composition and transitions between all surfaces still need review.
- [~] **T02 — Window lifecycle.** Opening expands from its source; Home/minimize
  returns to an app/taskbar destination; restoration reverses without flashes.
  Preserve unsaved work, focus, popup geometry, reduced motion and interruption.
- [~] **T03 — Tablet window policy.** Define primary app, dialog, split and
  freeform behavior. Coordinate maximize/fullscreen transitions with client
  configure/commit, keeping text proportions and correct input coordinates.
- [~] **T04 — Home/drawer choreography.** Shared movement of workspace, search,
  taskbar and app icons. Scroll/header behavior and reverse gestures remain usable.
- [ ] **T05 — System shade.** Coherent two-pane tablet layout, staged controls,
  notifications, brightness and subordinate pages; coordinate scrim, panel
  contours and content. Verify compact sizes and long labels.
- [~] **T06 — Recents and app switching.** Consistent live card composition,
  transition from/to the active app, dismissal, split selection and taskbar use.
  Preserve actual buffers and avoid duplicate windows or distorted content.
- [~] **T07 — Secondary surfaces.** Calendar, power, app menus, style page,
  status strip, hover/press and focus visuals follow the same hierarchy.
- [~] **T08 — Acceptance.** CPU/protocol/GPU checks as applicable; reference
  screenshots and motion sequences in both themes, multiple sizes, interruption
  and reduced motion; release binary. Record real-device checks separately.

## Current handoff

T01: wide Home now has search beside taskbar apps. The shelf's app region moves
to the center in app/recents mode, preserving spring position and velocity on
reversal. Home widgets fade out and stop accepting input while apps are mapped.
The taskbar capsule fades in away from wide Home; compact layouts retain it.
Shared geometry drives painting, hit testing and icon compression. Output resize
snaps the shelf into valid new coordinates. CPU checks cover 900/1280/1920-wide
shelves, 13 icons, reversal, reduced motion and resizing to 640×480.

T07: the tablet power menu is a centered modal with two large actions and a
separate logout row. Shared geometry drives scaled input; its scrim blocks status,
Home and windows while opening/closing. Outside dismissal consumes the press and
release even with reduced motion. Entrance/dismissal use the panel spring policy.
Static light/dark previews include the power menu at all four reference sizes.
Calendar, context menus and their transitions still need the final common pass.

T02: presentation-only minimize departures now render retained client surface
trees after immediate unmap/input/focus removal. Restore reverses the same spring
and opacity curve. Clicks on departing windows/popups are consumed. Reduced motion,
client destruction, output resize and entering recents clear departures. CPU tests
cover aspect ratio, presentation gating, endpoint opacity and reversal continuity.
The new real-client test compiles but execution failed at Wayland socket flush
with `Operation not permitted` (`target/validation/lifecycle-protocol.log`).
Synthetic video: `target/visual-audit/tablet-window-lifecycle.mp4`, 640×400, 6 s.

T03: `navigation.tablet_maximize_apps = true` makes resizable primary apps start
in the work area. Parented dialogs and size-limited clients stay floating; explicit
fullscreen/maximized requests win. Late parent assignment restores automatically
maximized windows. Geometry transitions for subsequent maximize/fullscreen still
need implementation; do not mark T03 done based on startup policy alone.

T04: Home now recedes/fades uniformly with drawer progress; cached rasters are
reused and closing overlays block click-through. This still needs visual review
alongside the unified Home shelf and final search/drawer composition.
The existing motion generator now includes actual Home layers under the drawer.

Latest full suite: 245 passed, 17 ignored; Clippy all-targets passed. Evidence lives
under `target/validation/tablet-ui-{tests,clippy,previews,motion,build}.log`.
The 56-image static sweep and all three 108-frame shell motion videos completed;
the videos and 180-frame window-lifecycle fixture pass full ffmpeg decoding. Wide
Home, narrow/wide power menus, wide shade and drawer transition frames were
visually inspected. Both explicit offscreen EGL clipping/transform tests passed.
README PNGs and shade GIF have been refreshed from these synthetic artifacts.

Final release build (including the last recents/Home fix), `--help` and
`--check-config` completed successfully. Logs:
`target/validation/tablet-ui-{final-build,help,config}.log`; binary:
`target/release/materialand`. All build/preview sessions from this checkpoint are
finished. The static previews have the same final geometry; the last fix affects
live recents/Home coordination, covered by the additional CPU regression.
No installation/restart/publication.

T06 integration: Home widget visibility now depends on mapped applications;
recents controls its own crossfade. Taskbar capsule visibility has a separate
spring, so returning from recents does not fade Home twice or reveal a blank frame.

### Next integration work

- T02: minimize now follows the currently painted taskbar icon after each animation
  tick. An interrupted opening blends its old Home/drawer origin toward this moving
  destination with a flat-ended opacity curve, preserving the starting pose. CPU
  endpoint/reversal-origin checks pass; exercise multiple native windows and restore
  mid-flight in a real session. `follow_departure_destinations` runs after dock motion.
- T03/U08/U10: window modes currently configure and map the new location immediately;
  `commit_resize` only handles interactive edge anchoring. Add configure/commit-aware
  mode transitions, preserve uniform buffer proportions, and test stale commits and
  rapid reversal. `split_pose` currently interpolates width/height independently.
- T05/T06: final shade/subpage and recents choreography review remains; inspect
  existing implementations before replacing already working behavior.
- T07/T08: ensure modal scrims are not composited twice during theme transitions;
  power actions unavailable in nested mode should have clear disabled feedback.
- Final acceptance still needs native application interaction and real presentation.

## Completion rule

Do not label the complete redesign finished when only one package is done.
Keep package status and evidence current. Synthetic painter previews establish
layout and trajectories, not physical frame pacing or client compatibility.
