# Ownership and rendering contracts

```mermaid
flowchart LR
    App[Application runtime] --> Nested[Winit backend]
    App --> DRM[DRM backend]
    Nested --> Desktop[Desktop state]
    DRM --> Desktop
    Input[Input target selection] --> Desktop
    Protocol[Wayland adapters] --> Desktop
    Desktop --> Windows[Window manager]
    Desktop --> Output[Output model]
    Desktop --> Shell[Shell components]
    Windows --> Scene[Scene groups]
    Shell --> Scene
    Scene --> Nested
    Scene --> DRM
```

## Windows and coordinates

`WindowManager` owns the mapped Smithay space, registered window metadata/properties, focus and resize transactions. Creating an XDG toplevel registers a window; the initial empty commit triggers configuration. Its first committed buffer maps and focuses it. Committing a null buffer unmaps it. A minimized window remains registered while absent from the mapped space.

`SurfaceSpace` is the coordinate authority. A window location refers to its XDG geometry, while the surface origin is that location minus the geometry offset inside the client buffer. Rendering and hit testing use the same origin. Surface-tree hit offsets are added to the global origin before delivery to Smithay. Popup surfaces are hit-tested without first clipping to their parent's geometry.

Input selects one target in scene order: shell overlays/chrome, a client surface, a decoration, or the desktop. Scroll shares this selection. Client grabs retain additional button events. Consumed button/key presses are paired with consumed releases; physical keycodes identify swallowed keys even when modifiers/layouts change. Seat suspension cancels grabs and releases tracked input state.

Resize requests configure a size while retaining the committed window placement. A `ResizePlacement` moves an anchored edge only after the client acknowledges and commits the requested state. Position calculations use the client's actual geometry and respect its size limits.

Closing a normal window sends the protocol request immediately. Its content and
input remain available until the client unmaps or destroys it, so save dialogs and
cancelled closes do not vanish behind a compositor fade. Exit animation requires
a snapshot after a confirmed unmap; live clients are never hidden speculatively.

### Window frames

A server-decorated window contributes a title image and up to three
shadow strips. Their local rectangles abut outside the client. A title
change reuses the clean header background and the edge buffers. A height
change rebuilds the edges. Moving the window only changes the origins.
Maximized and split frames lose the exterior shadow. Fullscreen and
client-decorated windows have no server frame. Real client surfaces,
including protruding popups, take precedence over a resize margin.

Moving a maximized or split window starts with a threshold. The restore
anchor keeps the horizontal fraction and titlebar offset under the
pointer. While waiting for the new buffer, motion updates the pending
placement. A late commit uses the latest pointer target.

### Keyboard window switching

Alt+Tab snapshots recent window identities and the remaining managed
windows with committed buffers. The layout pages at most five cards.
The renderer caches the panel separately from each live surface tree.
Geometry offsets are removed before a uniform fit. The rounded mask
clips subsurfaces and detached menus stay out of the preview.

During selection the original keyboard focus stays in place. The normal
commit happens after Smithay delivers the final Alt release. Enter or
a matching pointer release can commit early. If the selected client
disappears, the picker closes without jumping to a new target. Both
seat suspension and nested focus loss cancel the chord and pair releases
only with presses previously delivered to clients.

### Split sizing

The split choice keeps the first window and the requested side together.
The partner gets focus whichever side it occupies. The divider range
intersects both clients' minimum and maximum sizes inside the work area.
Root commits can change those limits. If no pair fits, both windows return
to normal placement.

Pointer drags place the divider directly. Repeated keyboard nudges add to
the spring's target. The compositor configures the destination once per
input batch and animates the visible contour independently. A delayed
buffer keeps its aspect ratio and cannot receive a click intended for its
future bounds. After an acknowledged resize, a smaller cell-aligned buffer
uses its actual geometry for both rendering and hit testing.

## Scene and outputs

`Layers` accepts groups in back-to-front order. Each group is already front-to-back. Final assembly reverses groups, never the surface elements inside an individual window. Decorations sit behind the complete client surface tree within the same window group. Popup/subsurface order therefore survives composition of overlapping windows.

Window entrances uniformly transform the entire surface/decorations group on the GPU while clients retain their native protocol size. The origin is the launch icon when a matching launch is pending, otherwise the window center. Entrance time starts after its first frame is presented. A focused launching window is composited above the outgoing launcher; panels and menus stay in front. Clicks on the moving frame finish the entrance and are consumed so controls at invisible final coordinates cannot activate. Once settled, surface coordinates and normal input delivery apply directly. Client cursor surfaces retain their own buffer scale and hotspot; named cursors have a raster fallback.

The output model describes an upright, scale-1 logical desktop. Winit's framebuffer orientation is handled by its own damage tracker, independently of protocol output metadata. DRM selects the highest progressive millihertz refresh at the preferred resolution. Nested mode tracks its host monitor's reported rate. `set_output_mode` updates output metadata, desktop size, pointer bounds and maximized/fullscreen placement together.

Radial theme reveals clip cached shell textures with a GLES fragment shader. Draw-time source/destination mapping keeps the circle in screen coordinates during clipping, panel scaling and window entrances. A failed shader compilation falls back to a crossfade. The shader override is scoped to one draw; client surfaces retain their own colors. Home and sheet caches retain both palette endpoints, so switching between them does not rasterize or upload the same pixels every frame. Scaled overlays sample their full native source texture instead of treating the destination size as a source crop.

DMA-BUF import requests are completed only after the active renderer validates the buffer. A changed GPU format set replaces the advertised global while preserving disabled old globals for existing clients.

## Direct-session lifetime

The DRM backend owns the seat, libinput/udev sources, pending GPU initialization and the active output. Input source registration succeeds as a unit. Pause removes timers/device sources and drops scanout; resume rebuilds renderer/output state from the seat. Connector-change events keep an unchanged output alive and recreate it when the selected connector/mode changes.

`FrameState` permits one submitted frame. Rendering synchronizes its fence, queues once, and waits for vblank before acknowledging scanout and releasing client frame callbacks. While a flip is pending, redraw requests only mark the scene dirty: they neither arm an animation timer nor advance springs. The page-flip callback advances and renders the next pose immediately. A no-damage frame may release callbacks for content already presented and uses a refresh-derived timer when more animation work remains. Idle wakeups maintain the clock. Both backends paint the final settled pose, and the animation clock limits its first step after idle to one display interval.

Once motion is active, analytic springs consume the full elapsed time, including
missed frames. Window entrances separately guard only their first presented step;
later steps must not impose a 30 Hz or 20 Hz simulation-time cap.

The listening socket, output and GPU are separate resources. Dropping/reopening a GPU preserves Wayland clients and desktop state. A private session bus has the compositor process lifetime and isolates normal D-Bus activation from a parent desktop.

`config/default.toml` is the source of built-in design values. Before fonts, devices and windows are initialized, a partial user `config.toml` is merged and validated into one immutable typed design snapshot. Layout, rendering, input geometry, window placement, typography, Material roles and motion constructors consume that snapshot. A short read lock clones the shared snapshot. The Settings listener validates edits and decodes wallpaper assets outside the frame loop. `config::design::profiles` resolves the selected layout and preset before merging user keys. The live snapshot includes scaled springs and typography. Never apply the layout or multiply coefficients a second time.

Settings cancels stale pointer targets on geometry changes and reflows clients when reserved space changes. The wallpaper cache keeps one opaque endpoint and at most one fading buffer. A reverse swaps them, complements opacity and reverses its derivative. A third palette retains the dominant endpoint. A resize or reduced motion discards the old endpoint. The app drawer keeps its search text separate from the header and limits reusable result buffers by count and bytes.

Detailed contracts are in [window transforms and Recents](WINDOW_MOTION.md), [notification motion](NOTIFICATION_MOTION.md), [Quick Settings](QUICK_SETTINGS.md) and [the UX review](UX_REVIEW.md).

Light/dark mode, palette and reduced motion save to the same TOML document. Preference writes reread the user file, validate it, change only those keys and preserve other values and comments. The legacy `appearance` file migrates when the new file is absent. Appearance, dock pins and home shortcuts share atomic file replacement under the XDG configuration directory. See [Design configuration](DESIGN.md) for the schema and update contract.

Appearance uses one background writer with a single pending slot for the newest
choice. File I/O runs outside the queue lock; completion revisions prevent stale
results from changing the current error status. A normal shutdown drains the
last request. The shade header keeps errors and a Retry action until the latest
write succeeds. Completion is currently polled by the shared ticker. Pins and
workspace persistence still run synchronously. Theme input handlers change the
model and queue persistence; scene assembly prepares visible raster caches on
demand. Cold frame costs are separate from input-handler latency.

## Boundaries retained from the original implementation

Smithay continues to own protocol validation, buffer/surface-tree handling, keyboard state and low-level device APIs. Material color computation, raster drawing and widget appearance were split into dedicated components rather than replaced with another graphics toolkit. Existing visual and utility tests were retained alongside new contract tests.

## Tablet shell and system services

`desktop::overview` owns recent-window selection and transition springs; its `card_motion` module keeps per-window row positions and vertical drag velocity across pointer release and list removal. A dismissed card leaves the output before sending one normal close request; the surviving cards retain their drawn positions while springs move them into the gap. An ignored or canceled close returns the card after the configured timeout. `graphics::overview` composites existing live client buffers, including minimized clients. Frame callbacks resume while those previews are visible. Recent windows are actual Wayland clients, not a separate background-task model.

`desktop::split` owns a two-window pair, saved normal geometry, divider ratio and entry motion. It configures real client sizes and tiled/resizing states, while GPU transforms bridge the transition until buffers catch up. Divider input takes priority over the paired clients' overlapping CSD/borders; unrelated windows and client popups retain priority. Inner-edge resize requests adjust the pair, and an off-center grab preserves its pointer offset. Both panes and the visible divider use shared clamped boundaries. Client input is consumed while displayed geometry differs from committed geometry. Ending the pair restores the normal sizes and locations; output changes reflow it when minimum sizes still fit.

`input::shortcut_drag` owns pointer thresholds, edge dwell and drops. `config::Workspace` writes sparse identity/anchor entries atomically before the in-memory model changes. `shell::home::workspace` resolves cell occupancy and output-size collisions; drops preserve gaps and animate only displaced icons. Overlay entry releases pointer grabs without re-entering keyboard dispatch. Shared geometry is used by rendering and hit testing.

`system` owns a bounded worker channel, periodic Linux battery reads, NetworkManager queries and BlueZ ObjectManager calls. Rendering only consumes snapshots and queues actions. Sequence numbers keep stale polling results from completing a newer action; real service state controls switches. Individual battery/network/Bluetooth modules and command timeouts remain separate from shell painting.

`input::gestures` snapshots the active shell layer at swipe begin. Inverse gestures dismiss their owner; blocked transitions and unrelated panels cannot fall through to global navigation. Libinput device-add events apply the configured tapping preferences, including hotplugged touchpads.

`shell::statusbar` shares cached palette endpoints and hit geometry for the compact tablet status strip. Its height feeds the common work-area inset. `notifications` registers a session-local D-Bus server after the private bus starts; a background worker owns socket I/O and close signals. The compositor consumes revisioned snapshots and renders the shade list without making synchronous D-Bus calls.

## Desktop experience additions

`system::worker` owns one persistent system-bus connection for NetworkManager
and BlueZ, publishes revisioned snapshots and wakes the event loop through
`app::Wake`. Audio output selection and MPRIS use separate workers. MPRIS
queries run while the media area of the shade or the Home player slot is
visible. Home verifies the media revision again on release.
External radio commands still share
the system worker, so one slow command can delay another action.

The session focus timer tracks an Instant deadline. A delayed tick catches
up to that deadline. The Home dial and media transport use separate
buffers. At Full HD a countdown change updates the 392 × 200 dial while
preserving the wallpaper, clock, shortcuts and player. With the card
hidden, only changes to the status label need a redraw. Completion
queues a local notification until the notification store is available.

`app::catalog` scans desktop metadata once for initial identities. The worker
decodes artwork, coalesces inotify events for 180 ms and sends complete
snapshots through a bounded channel. A missing root is watched through
its closest existing ancestor. An incomplete watch set is retried after
30 seconds. Both backends receive wakeups through a calloop ping.

A changed catalog cancels stale pointer targets, keeps the query and
rebinds pins and workspace entries by desktop ID. Artwork changes alone
invalidate cached pixels without resetting input. Watchers cover application
directories, excluding external icon themes and symlink targets outside
those trees. Discovery accepts UTF-8 relative IDs up to 16 directories deep
and individual symlinked files. It skips directory symlinks. Desktop entries
and extra field expansions are each bounded to 1 MiB. Icon files have a
16 MiB limit, PNG dimensions are capped at 4096 per side, and retained icon
pixels are limited to 32 MiB per snapshot.

`shell::search` builds typed app, window and Settings results. Window entries
follow the focused-window history and are rebuilt from the current dock items;
selecting one restores or focuses the actual window instead of matching a title
string at activation time. The app menu snapshots declared `.desktop` actions
and open windows when it opens, so a client closing during selection cannot
redirect the click to another row.

Notification actions, grouping and quiet mode are part of the revisioned shade
snapshot. The compositor validates the notification generation before sending
an action signal over the private session bus. Group collapse state and quiet
mode stay in memory for the session; quiet mode retains incoming messages for
Clear all. Media transport commands follow the player's advertised capabilities
and never block rendering.


`ResultLayout` maps each slot to its tile or list row, icon bounds and
scroll range. Picking inverts the sheet transform. The search row cache
retains only visible slots. A closing sheet drops input immediately and
retains the results until motion settles.

`input::process` spawns and reaps each child on a worker. Launch IDs let
the compositor discard the correct pending animation on failure. The
notification store owns the local diagnostic even if its session bus is
unavailable. The diagnostic uses the display label and a fixed error
description, exit code or signal. It excludes argv, the environment,
child output and raw system error messages.
