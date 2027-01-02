# Direct Home paging

A horizontal drag on the empty Android workspace moves the grid by the
pointer's displacement. It can stop between pages indefinitely. Pressing a
shortcut still starts its own shortcut interaction. Dragging on the bottom
system strip retains the task and navigation gestures.

On a direct session a horizontal two-finger scroll belongs to the workspace
under the pointer. A three-finger horizontal swipe also pages a multipage
Home when no windows are exposed. The existing task switch gesture remains
available over windows. Two-finger direction respects
`input.touchpad.invert_scroll`. Full travel on a pad is twice
`input.touchpad.swipe_distance`, matching the panel gestures. A pointer
uses the actual page width plus the configured page gap.

## Motion and ownership

- The held spring rests at the fractional position, so it neither chases a
  moving target nor drifts during a pause. The icons, manually placed widgets,
  and active indicator use the same position. Moving the indicator does not
  invalidate the cached full-size workspace.
- One interaction can reveal one neighbor in either direction. A reverse
  move leaves a clamped boundary immediately. Re-grabbing starts at the
  rendered position. Cancellation restores the destination from before the
  grab. Resize, changing layers and input reset interrupt the old gesture.
  Moving a widget has its own ownership and can visit an empty page.
- A filtered velocity in pages per second influences both the destination
  and the initial spring velocity. Samples older than 100 ms expire. The
  projection uses a 120 ms horizon bounded to 0.4 page. A quick reversal
  can cancel the turn. Near the destination the speed towards it is bounded
  by the remaining distance times 0.9 times the natural angular frequency.
  The page spring has a damping ratio of at least 0.9. This avoids a large
  excursion onto another desktop when lifting near a page boundary.
- Reduce motion keeps direct tracking and settles the release immediately.

The Android page mark follows the two-edge motion in
[Launcher3 PageIndicatorDots](https://android.googlesource.com/platform/packages/apps/Launcher3/%2B/73859d052104d841fdb8560e49d8a46c5bff93b1/src/com/android/launcher3/pageindicators/PageIndicatorDots.java).
The leading edge extends to the next page, then the trailing edge follows.
Both edges use the actual fractional page position. Approaching the
indicator with a pointer reveals the arrow controls. They also stay visible
while dragging a shortcut.

The initial press counts as the first velocity sample. Repeating the last
pointer coordinate at release leaves the previous speed and its age alone.
In a 1920 × 1080 nested session a short direct flick advanced the page, a
similar movement held for 250 ms returned to that page and a reverse flick
went back to the original page. These were scripted pointer events.

## Nested backend

Smithay 0.7 maps winit pixel scroll to a continuous axis and drops the
original TouchPhase. A separate Wayland axis stop reaches the nested window
as a zero vector in winit 0.30.13. Only an Android Home with multiple pages
and no exposed windows may start a horizontal drag through this fallback.
Vertical drift with zero horizontal movement leaves the page held. Clients,
other panels, and wheel clicks retain the normal event routing.

A host that omits a separate zero sample cannot reliably signal release
through this backend. There is deliberately no idle timeout, since a
stationary finger is allowed to hold the workspace. A click or key cancels
the held position. Use a horizontal pointer drag to check the interaction
in nested mode and validate physical fingers and gesture end events in
direct mode.

## Verification

Run the contract tests with

```sh
cargo test --locked --offline android_home_page_
cargo test --locked --offline input::touchpad_scroll
```

The six new cases use native compositor input handlers with supplied events.
They cover drag displacement, a stationary hold, reverse travel, cancellation,
a second device, split axis stops, stale velocities, release, re-grab, reduced
motion, resize, a widget destination, and the nested zero-vector convention.
The 99% release test used to reach 1.03048 pages on the first 60 Hz
simulation step. The regression checks a maximum of 1.004 at simulated
60, 144 and 240 Hz. These are trajectory samples. They do not measure screen
refresh, input lag or hardware frame pacing.

For interactive acceptance at 1920 × 1080, make a second page by moving a
widget there and saving. Pull left from a blank area, hold halfway for at
least two seconds, move backwards a little and release. Repeat with a quick
fling and catch the moving page. Check for any stationary second copy of
the widget, activation of a shortcut under the release point or a strip of
a third page. Repeat with a real touchpad in direct mode and with Reduce
motion. Verify that changing the output size or leaving the seat cancels a
partial gesture and that scrolling an application still reaches its window.
