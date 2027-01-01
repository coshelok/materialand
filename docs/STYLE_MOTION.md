# Wallpaper & style in the Android shade

Open Quick Settings and click the Style disc. With the keyboard, use End,
then Enter or Space. Tab and Shift+Tab now include the disc after all
configured switches. Back or Escape returns to the previous scroll offset.
Right-clicking the Home background enters Style directly with the shade's
own opening motion. The initial quick controls stay hidden on that path.

The starting contour is the painted circle inside the visible slot. The
label and margins remain part of the tap target. The two native-size pages
share the shade's existing two-entry cache. A rounded GPU clip expands from
the disc to the panel, revealing text at its final scale. Opacity follows
the first part of the same progress curve. The split notification panel
and the scrim are drawn once. The Style tool has a separate small texture
so moving focus to it does not repaint the control panel.

The transition uses the sheet stiffness and shade speed. Damping is at least
critical to keep the crop inside its destination. Back retains spring velocity
and swaps the two scroll offsets. During expansion, only sufficiently visible
points inside the reveal can hit Style. During dismissal, the outgoing page
blocks controls underneath. The row translations of a moving parent shade are
undone after this screen-space mask test. Reduce motion settles the current
target immediately.

## Verification

Run the following checks separately from visual acceptance.

```sh
cargo test --locked --offline android_style
cargo test --locked --offline android_shade_user_tiles_share_order_visibility_scroll_and_keyboard
cargo test --locked --offline style_page_routes_palettes_without_toggling_hidden_quick_controls
```

The keyboard regression now visits Style before wrapping to the first
switch, while retaining the checks for scroll restoration and opening Sound.
The mask tests cover Full HD, short and narrow panels, rapid reversal, scroll
ownership, reduced motion, native source sizes and reuse of the cached pages.

For interactive acceptance at 1920 × 1080, open Style with the pointer,
press Escape while the circle is growing and repeat via End and Enter. Keep
the notification column in view. Check dark and light text near the reveal
edge and compare entering directly from Home. Repeat with a short window and
a scrolled grid. These are manual checks, separate from the renderer fixtures.

At this checkpoint both Style motion regressions, the keyboard traversal and
the legacy tablet routing check passed. The broader `shade` filter passed 19
tests. Both skipped offscreen EGL shader checks also passed when run separately
with `EGL_PLATFORM=surfaceless` and `LIBGL_ALWAYS_SOFTWARE=1`. Mesa warned it
could not force software rendering on an explicitly selected device. These
checks establish geometry and shader behavior only. See
`target/android-experience/style-{check,allshade,egl}.log` in this checkout.
