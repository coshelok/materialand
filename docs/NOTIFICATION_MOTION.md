# Notification motion on the Android desktop

## References and adaptation

[Google's May 2025 Material 3 Expressive announcement](https://blog.google/products-and-platforms/platforms/android/material-3-expressive-android-wearos-launch/)
describes a small response from adjacent notifications during a drag.
[AOSP SystemUI SwipeHelper](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/packages/SystemUI/src/com/android/systemui/SwipeHelper.java)
(main, blob `13cd2c538f3f781f924d4a074ef1f09364dcb2ee`) tracks horizontal
velocity, checks its direction, and gives return motion an initial velocity.
[Compose spring guidance](https://developer.android.com/develop/ui/compose/animation/customize)
explains why preserving velocity matters during a change of target.
[Android notification design](https://developer.android.com/design/ui/mobile/guides/home-screen/notifications)
informs the sender symbols, timestamps, group headers and launcher dots.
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

## Wide Android layout, 2027-01-02

The right column floats above the blurred backdrop. An ordinary message
uses a 132 px pitch, with 44 px more for actions. A group shares its
sender header. Each subsequent message uses 36 px less. The summary and
its timestamp stay together, and folding preserves the total count.
Ordinary cards have an 8 px gap, reduced to 3 px inside a group.

Dragging can take the whole card past the column edge. When the newest
message leaves, the next child gains the header and stays in the same
group position. The gap closes by the net difference in list height.
Expansion, collapse and closing a card reuse visible row crops. Reversing
a disclosure preserves spring velocity. Clear all dismisses visible rows
from the bottom up when the column becomes empty. A new snapshot, a
change in media or a resize cancels outdated crops. Replacements apply
immediately.

One status symbol per sender appears beside the clock, with a dot for
overflow. Launcher dots follow application identities in Home, the taskbar
and All apps. Quiet mode suppresses the marks and keeps the messages.
Reduce motion snaps the decoration and disclosure springs.

In the 1920 × 1080 nested session, a private D-Bus service accepted
scripted `notify-send` calls using example titles and installed desktop
IDs. Inspected light and dark frames for four messages, swipe promotion,
rapid folding, scrolling eight messages to the end and unfolding nine
of eleven messages from one sender. Captures used an instrumented copy of
the nested backend. No host notification history was read or cleared.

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
messages with the native shell painter. Physical-device gesture verification
remains separate from both the fixtures and the nested session.
