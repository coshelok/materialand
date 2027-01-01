# Window and Recents motion

## Design references

The Android launcher reference is public AOSP Quickstep. The
[transition manager at ce03c9972b](https://android.googlesource.com/platform/packages/apps/Launcher3/+/ce03c9972b/quickstep/src/com/android/launcher3/QuickstepTransitionManager.java)
applies a uniform matrix to the window and computes its crop and corner radius
separately. The [spring animation at 18c53ac26b](https://android.googlesource.com/platform/packages/apps/Launcher3/+/18c53ac26b/quickstep/src/com/android/quickstep/util/RectFSpringAnim.java)
updates a moving destination from the current coordinates. Its
[velocity handling at 533abfb443](https://android.googlesource.com/platform/packages/apps/Launcher3/+/533abfb4438a7becbffbcca169edb5a318aa9dcc/quickstep/src/com/android/quickstep/util/RectFSpringAnim.java)
also limits the influence of a fling. These are implementation references.
They establish neither the exact behavior of the proprietary Pixel Launcher
nor performance on Pixel devices.

Materialand retains native Wayland client geometry, its analytic Rust springs
and the existing GLES surface tree. A pointer can reverse direction during a
transition. A live client can commit an entirely different size. Both cases
require a distinct **visible contour** and **scaled content bounds**.

## From the icon to the client

- `src/shell/window_motion/entrance.rs` computes a shared path for launch,
  minimize and restore. The icon-to-window aspect correction, vertical lift
  and corner radius now approach zero with zero slope at landing. The long
  axis unfolds later. The same geometry runs backwards. A launch with no
  known icon starts centered. Opacity starts at zero, fades in with the
  configured initial contribution and gain, and reaches one even at low gain.
- `WindowPose::cover` scales both axes equally and centers the result.
  `visible_rect()` returns the crop when present. The shader receives the
  corner radius in screen coordinates. Decorations, popups and subsurfaces
  share the parent transform. The clip goes away at rest so native popups
  can again extend outside the parent.
- For icon entrances and Recents, the excess over normalized progress one
  passes through a smooth saturation function. The cap is the smaller of
  `motion.overshoot_limit - 1` and eight logical pixels divided by maximum
  edge or dimension travel. This preserves the slope at landing when
  rebound is enabled. The cap applies to the interpolated contour. It does
  not bound a separate resize spring, a moving endpoint or a pointer drag.
- `src/graphics/windows.rs` and `src/graphics/overview.rs` acknowledge a
  built group only after Smithay supplies client elements. The existing
  presentation gate still waits for the backend. A pending offscreen card
  can supply its first group before normal culling resumes. DRM also
  accepts an unchanged scene already on screen. This bookkeeping cannot
  prove that every individual pixel was visible to a user.
- `src/desktop/mode_transition.rs` provides one endpoint for drawing, input
  and Recents. Maximize, fullscreen and split continue to use the committed
  frame and the current resize contour. Temporary rounding eases away over
  the final 48 logical pixels of maximum edge error. Retuning window and
  Recents spring coefficients preserves the value and velocity.

## Overview and input

- `src/desktop/overview/presentation.rs` takes the current desktop contour,
  opacity and radius, including an in-flight launch. Reversing an exit keeps
  the existing camera and items. A stable reference aspect fixes each slot
  for the session while newly committed buffers uniformly cover that slot.
  The invisible endpoint of a minimized client is clipped to its slot too.
- Recency determines slot placement. The overlap order follows the mapped
  desktop windows. An in-flight departure retains its desktop order above
  the stack for the session. Previously minimized items fade in behind it.
  Rendering traverses
  this order back to front and input traverses it in reverse. The temporary
  lookup uses Smithay 0.7 Window equality and hashing by immutable window ID.
- Home immediately followed by Recents keeps the departure spring alive.
  At progress zero a visible client retains its exact crop, alpha and radius.
  As the client fades during reveal, the start contour and radius approach
  those of the transparent slot with a smooth weight based on client opacity
  and reveal progress. Retiring the departure leaves the same visible pose.
  An early selection lets the existing spring reverse. A settled overview
  exit can skip the entrance. The two scene branches remain exclusive and
  the presentation gate also tracks offscreen departures.
- The Android command strip accepts clicks from 25% opacity. Cards use
  their actual rounded contour above 1% alpha. A dismissing card cannot
  activate another card under it. The desktop grid and row transform the
  cached footer and undo that same transform for pointer events, including
  the rounded translation, vertical drag and bounded rebound. A client
  covering its own footer has priority. `RectF::contains_rounded` uses local
  half extents like `rounded.frag`, avoiding inverted floating-point clamp
  bounds on fractional circles and capsules.
- Drag displacement is applied after interpolation. Samples use event
  timestamps, a 24 ms velocity filter and a 4000 px/s limit. Equal timestamps
  accumulate displacement. A pause over 100 ms expires momentum. Horizontal
  release projects 75 ms ahead, capped at 0.4 slot, and converts px/s to
  slots/s for the camera spring. Vertical release drives return or dismissal.
  Only the existing offscreen dismissal path sends the close request. A
  client ignoring it remains reachable after the response timeout.

## Reproduction and follow-up

Run from the checkout. The first command uses CPU geometry and motion tests.
The second needs ffmpeg. The third needs permission to pass file descriptors
between real Wayland clients and the in-process server.

```sh
cargo test --locked --offline -- desktop::overview shell::window_motion graphics::window_transform graphics::overview fractional_capsule_hit
cargo test --locked --offline -- --ignored --test-threads=1 write_tablet_window_lifecycle_preview write_tablet_geometry_motion_preview
cargo test --locked --offline -- --ignored --test-threads=1 android_home_to_recents_carries_departures android_recents_entered_mid_launch android_recents_pans_pairs split_with_delayed_buffers minimizing_unmaps_input
```

The synthetic light-theme 1920 × 1080 fixture produces
`target/visual-audit/tablet-window-lifecycle.{mp4,csv}` and
`tablet-window-{index}.png`. Check the circle for stretching, the crop
at frames 0–4 and the reversals near frames 36, 40, 83, 87, 90, 104, 127, 131,
135 and 156. The second minimize begins at frame 80. The following reveal
changes direction twice before returning to Home.
The CSV separates scaled content from visible bounds. Two simulated 60 Hz
steps feed each 30 fps movie frame. The companion
`tablet-window-modes.{mp4,csv}` and `tablet-window-mode-{index}.png`
exercise size changes. Neither fixture measures compositor frame pacing.

Still check a nested session with a slow client, CSD and SSD popups, a delayed
split commit, overlapping windows, minimized selection before the overview
finishes opening and Home immediately followed by Recents. The new handoff
has CPU coverage. The real-client regression still needs
file descriptor transfers over a Wayland socket. Also inspect both themes,
touchpad release, keyboard focus and actual DRM presentation at high refresh.
