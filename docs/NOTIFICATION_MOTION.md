# Notification motion on the Android desktop

## References and adaptation

[Google's May 2025 Material 3 Expressive announcement](https://blog.google/products-and-platforms/platforms/android/material-3-expressive-android-wearos-launch/)
describes a small response from adjacent notifications during a drag.
[AOSP SystemUI SwipeHelper](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/packages/SystemUI/src/com/android/systemui/SwipeHelper.java)
(main, blob `13cd2c538f3f781f924d4a074ef1f09364dcb2ee`) tracks horizontal
velocity, checks its direction, and gives return motion an initial velocity.
[Compose spring guidance](https://developer.android.com/develop/ui/compose/animation/customize)
explains why preserving velocity matters during a change of target.
These are references for interaction design. Pixel timing, haptics and physical
input latency were not measured.

Materialand keeps the desktop's 88 logical pixel travel threshold. A drag
of at least 48 px can also dismiss with outward speed above 800 px/s.
A reversal of at least 420 px/s inward cancels a dismissal. The pointer
filter uses the same 24 ms time constant as direct panel pulls, rejects speeds
older than 100 ms and limits input to 4000 px/s. These are desktop choices.

## Rendering and lifetime

- The cursor owns the horizontal displacement. Only immediate neighbors
  move with it, up to half a card gap. With Reduce motion the dragged row
  follows the cursor and decorations settle immediately.
- Releasing short of dismissal transfers the measured horizontal velocity
  to a responsive spring. Re-grabbing uses its visible displacement.
  `motion.notification_speed` retunes both return and reflow without replacing
  position or velocity.
- A held row can defer one latest snapshot containing additions. Replacement,
  withdrawal or an incompatible history change invalidates the gesture.
  The notification service rechecks the ID and generation under its lock.
- The exit reuses a crop of the old list only if the service removed the
  expected row and all surviving identities still agree in order. A gesture
  ending before the first painted drag frame has no crop and snaps on update.
  A concurrent insertion at release also favors showing the current snapshot.
- The new list is rasterized once on revision change. Crops above and below
  the gap then shift relative to the final scroll offset, including at the
  end of the list. Media and notification picking undo those same shifts.
  The gap and rounded corners are inactive. During shade entry the swipe is
  applied before splitting the cached layers into reveal bands.

## Local checks and continuation

Run from the checkout.

```sh
cargo test --locked --offline -- notice notifications shade_reveal
cargo test --locked --offline write_android_notice_frames -- --ignored --nocapture
cargo test --locked --offline real_session_bus_delivers_replaces_and_withdraws_notifications -- --ignored --nocapture
```

The focused run on 2026-12-30 passed 22 checks with three opt-in tests
skipped. Coverage includes 30–240 Hz return trajectories, paused and reversed
flicks, incoming items, replacement generations, input during reveal and
scroll boundaries at 1920 × 1080 and 720 × 420. The edge regression originally
released before capturing a drag frame. It now renders that frame, asserts a
cached crop exists and checks hits throughout the reflow. A separate test
covers the no-frame branch.

The private D-Bus opt-in failed at startup. Running `dbus-run-session -- true`
confirmed Unix socket binding returned `Operation not permitted`. No client
delivery or device claims follow from these checks.

The renderer fixture writes `target/visual-audit/android-swipe-{00..11}-{light,dark}.png`.
Frames 00–05 cover rest, drag, reversal, return and settlement. Frames 06–11
cover the opposite drag, dismissal, reflow and final pose. These use synthetic
messages with the native shell painter. The next steps are real device
gesture tests, group expansion, replacement and Clear all transitions and
simultaneous multi-row animation. Those operations still update atomically.
