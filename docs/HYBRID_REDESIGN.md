# PixelOS layout with Material styling

## Active brief — 2026-11-21

Rebuild the landscape shell around the Pixel Tablet Material 3 Expressive
composition. Use Material 3 for component styling and Bliss OS for pointer and window
behavior on laptops. Compare light and dark surfaces at 1920×1080.

1. Match the [Pixel Tablet shade](https://storage.googleapis.com/gweb-uniblog-publish-prod/original_images/Pixel_Tablet_Material-Expressive_04.png).
   Put frequent device controls on the left, brightness in one place and
   identifiable, content-sized notifications with supported actions on the right.
   Move shell preferences to secondary navigation.
2. Give Home a sparse initial workspace, widgets and favorites. Keep the full
   searchable app catalog in the drawer. Check sparse and populated workspaces.
3. Make application content dominant in Recents. Expose actions for the chosen
   window and check real client content, pointer use and keyboard navigation.
   Use the [Bliss desktop mode](https://docs.blissos.org/knowledgebase/frequently-asked-questions/desktop-mode/)
   as the laptop interaction reference.
4. Check partial drags, reversals, dismissal and neighbor movement in motion.
   Compare paired reference and implementation frames before judging fidelity.
   Record real presentation timing separately from synthetic previews.

## Composition and acceptance

- [~] **H01 Shared components:** coherent typography, tonal surfaces, rounded
  cards, spacing and interaction states across every shell surface.
- [~] **H02 Home and drawer:** Android app grid, search, widgets, taskbar and
  pagination, with consistent Material icon containers and labels.
- [~] **H03 Shade and notifications:** Android two-column arrangement with Material
  component styling; clear hierarchy, brightness, connection pages, notification
  actions and empty/error states. Preserve matching input geometry.
- [~] **H04 Recents and windows:** coherent cards, headers, window controls,
  app launch/minimize/restore, split and modal transitions.
- [~] **H05 Secondary surfaces:** calendar, power, style, menus, tooltips and
  status bar must use the same visual system.
- [ ] **H06 Motion:** coordinated spring movement, reversals, notification
  displacement, scrolling and reduced-motion endpoints. No text stretching.
- [ ] **H07 Acceptance:** inspect light/dark Full HD stills and motion; run
  regressions and build. Separate synthetic output from real-session evidence.

## Implementation checkpoint

The first component pass introduces `src/shell/material.rs`: shared 20/28 title,
16/24 body and 14/20 label styles, 24 px card radius and 12 px card gap. These
adapt the inspected theme hierarchy to Android-sized controls; they are deliberate
hybrid choices rather than measured screenshot dimensions.

Quick controls retain their Android arrangement and reversible state morphing,
with quieter inactive surfaces and shared type. Notification cards are 136 px
high with a compact app header, title and body hierarchy. App-grid labels share
the body style. All 249 CPU tests passed (20 explicitly ignored), and Clippy
all-targets passed. The first static-preview and release-build processes did not
leave terminal success evidence; the secondary pass below replaces that attempt.
Logs: `target/validation/hybrid-material-{tests,clippy,previews,build}.log`.
The regenerated light Home and shade images were inspected at 1920×1080:
labels and card text fit, large controls remain distinct, and no text overlaps
were observed in these fixtures. Dark output and final process completion still
need verification. Existing motion videos predate this pass; do not present them
as validation of the new card spacing.

### Secondary-surface pass

Power now shares the 24 px card shape and Material title/body hierarchy.
Wi-Fi/Bluetooth device rows have tonal card backgrounds, radio icons and
consistent name/status typography. Their existing row geometry and actions are
preserved. Full HD fixture coverage now includes both connection pages, with a
long SSID to expose truncation problems. Fixtures never perform radio actions.

The previous build/preview handles disappeared without terminal success in their
logs; their completion must not be assumed. The secondary pass passed 249 CPU
tests and Clippy before the additional preview fixtures. Release preview work
completed successfully in `target/validation/hybrid-secondary-final-previews.log`
(4.48 s rendering). Light Wi-Fi, dark shade and dark Power were visually inspected:
text fits the cards without overlap. All 18 PNGs have 1920×1080 dimensions.
The first connection-page render exposed excessive empty header space. The next
pass replaces its inherited clock/brightness area with a compact header, shared
by painting, input routing, scroll limits and reveal bands. A Full HD regression
checks the first visible network before and after scrolling: 250 CPU tests and
Clippy pass. Rendering evidence is tracked in
`target/validation/hybrid-compact-previews.log`: completed successfully (5.00 s
rendering). The light Wi-Fi image was inspected: the first row now begins at
y=250 rather than y=366, with readable status text and no heading overlap.
Process 67921 is finished. Next substantive work is H02 Home/drawer composition,
followed by the remaining H05 surfaces and H04/H06 choreography.
The release test executable was rebuilt; the standalone release application has
not been rebuilt for this secondary pass. No preview/build processes remain live.

The rest of the shell still contains older styling. H01–H07 are incomplete.
Blur/depth, notification drag/reflow, secondary panels and complete motion
choreography remain work; do not substitute a style-token pass for the full goal.

### Home and drawer composition — 2026-11-12

At Full HD, Home now provides eight columns and three shortcut rows beneath a
smaller widget region. Saved workspace identities remain under the existing
placement mechanism; the persistent-position regressions pass. The drawer keeps
its wide grid but caps the centered search capsule at 960 px and aligns its
Material section title with the grid. This separates navigation from app content.

Static and motion fixtures share 32 applications, exercising a full Home page,
pagination and four drawer rows. A new geometry/input regression checks all 24
visible Home cells: 251 CPU tests pass. Clippy, static/motion rendering and release
build evidence are tracked in `target/validation/hybrid-grid-final-*.log`.
Final 251 CPU tests and Clippy passed. All 18 static PNGs are Full HD; the three
108-frame motion videos passed full decoding (see
`target/validation/hybrid-grid-video-verification.json`). Light Home/drawer, dark
drawer and a moving drawer frame were inspected: three Home rows and four drawer
rows fit without text overlap. Explicit Material icon names now retain their
glyphs instead of collapsing to the generic apps symbol; installed artwork still
uses the existing icon loader.

The release binary was rebuilt successfully; `--help` and `--check-config` passed.
Processes 40304 and 49906 are finished. No installation, session restart, commit
or publication occurred. These synthetic checks do not establish live frame
pacing. Next: finish calendar/app-menu styling and recent-window presentation,
then the remaining depth and motion work. This pass does not complete the goal.

### Calendar and app menus — 2026-11-12

Calendar is now 440×520, with a distinct month surface, 44 px navigation buttons,
40 px week spacing and shared body/label typography. The app menu is 320×192 with
56 px rows and consistent selected/unselected foregrounds. The built-in visual
profile also applies these two surfaces to legacy full configuration files;
custom mode remains opt-out. The animated-calendar input regression now derives
button coordinates from configuration instead of old fixed pixel positions.

251 CPU tests and Clippy pass (`hybrid-panels-final-{tests,clippy}.log`). Added
Full HD previews for calendar and both app-menu selection states in both themes.
Initial light renders were inspected: month navigation, six week rows and menu
labels fit. Calendar fixture time was then made deterministic to match the
status bar; updated preview generation completed successfully in
`target/validation/hybrid-panels-final-previews.log` (96.83 s). The dark calendar
was inspected with matching 14:32 time and readable month/date hierarchy.
The standalone binary still
predates this panel pass. H05 and the complete redesign remain in progress.

### Recent-app controls — 2026-11-12

Recent cards now use the shared body typography for identity and labeled Material
capsules for Split/Close. The painter and pointer router use the same footer-local
rectangles, including rounded corners and card scaling; gaps no longer trigger
Close. A regression checks both actions and the inert corners/gap.
252 CPU tests and Clippy passed; preview generation completed successfully
(`target/validation/hybrid-recents-*.log`). The light Full HD six-card grid was
inspected: identity and footer capsules fit without touching the taskbar.
These use synthetic client bodies; live application snapshots are not verified.

### Palette cards

The style page exposed tiny labels and color samples in an otherwise large
tablet layout. Palette cards now use 88 px height, shared 16 px body text,
larger swatches and an explicit selected checkmark. The two static palette-fit
tests now use the required 1920×1080 viewport; small-height scrolling remains
covered separately. Verification is tracked in `hybrid-palettes-*.log`.

### Verified checkpoint and reveal alignment — 2026-11-12

The final palette checkpoint passed 252 CPU tests, Clippy, release preview
generation and standalone release build (`target/validation/pixel-final-*.log`).
All 24 PNGs are 1920×1080. Light and dark style pages were inspected: nine cards,
swatches, labels and selection marks fit. The release binary passed
`--check-config`. Session 53866 finished successfully.

Subsequent inspection found that style-page animation bands started at the quick
tile grid, rather than the palette grid. This split cards between independently
translated strips during expansion. Bands now start at `palette_top`; a regression
requires every complete palette card to belong to one band. All 253 CPU tests and
Clippy pass (`hybrid-reveal-{tests,clippy}.log`). The standalone binary and static
previews predate this final reveal fix. Motion rendering and live-session checking
of the fix remain pending. H06 remains incomplete.
