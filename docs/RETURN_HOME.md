# Returning to Home

The live-session report identified two separate problems. Pressing Home
could displace the shortcuts downwards. Leaving Recents could send a preview
towards its old desktop rectangle before it headed to the dock.

## Behavior

- Pressing Home on the workspace can return to page one without restarting
  the vertical entrance. When a client is already leaving, another Home
  press leaves the existing movement alone.
- In the Android layout with navigation buttons, the dock moves between the
  Home shelf and the app row using the same spring as its surface. For the
  default 60 px margin and 6 px inline inset this removes an instantaneous
  54 px change. Drawing, hit testing and the minimize destination use that
  offset. Returning from Recents starts the shelf movement immediately.
- Home from Recents captures each live card's crop, opacity, radius and
  stacking order before unmapping the client. A card recedes around its own
  center with a small lift. The exit reaches 86% of its initial dimensions
  as opacity reaches zero. The same Recents spring drives the reveal of the
  workspace. A live surface is still scaled uniformly to cover the contour.
  The compositor retains no screenshot. Clients remain accessible in Recents.
- The backing surface fades with its card, and the title pill keeps its
  measured width while closing. A moving carousel can resume from the
  visible pose if reopened. Selecting a window during that recovery starts
  with the current crop and ends at the committed desktop geometry. The
  separate launch animation is suppressed for this handoff.
- Back continues to return to the previous task. Home does not send an
  application close request. Reduced motion skips the temporary card path.

## Verification

Run the geometry checks separately from the native client test.

```sh
cargo test --locked --offline -- home_exit_recedes android_home_keeps_dock
cargo test --locked --offline -- --ignored --test-threads=1 android_recents_home_keeps_live_cards android_home_to_recents_carries_departures android_recents_entered_mid_launch
```

The first command checks pose continuity, stack-independent geometry, changing
aspect ratios, dock hit testing, reversal and reduced motion. The second
requires file descriptor transfers over a Wayland socket. Its two-client
scenario changes selection, presses Home during the pan, reopens Recents and
activates a client before the transition ends.

For visual acceptance at 1920 × 1080, open two real clients and record the
Home press from the desktop and from Recents, then repeat midway through a
pan. Check the first and last frames, the fading application label and the
dock's vertical movement. Repeat quickly in both directions. Inspect
overlap with the navigation buttons during the shelf movement, fullscreen,
split and resize requests during minimize. Repeat with reduced motion.
CPU regressions cannot rate the visual result or presentation latency.
