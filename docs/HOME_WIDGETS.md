# Home widgets

On the Android desktop, press **F2** on Home or use **Style → Widgets**.
Drag a thumbnail to a free area, or select it to find a free position.
Selecting an existing widget selects its instance on its current page.
The picker shows the shell's own rendered previews. It includes a digital
and analog clock, date, focus timer, MPRIS player, battery and local cards.
There is one instance per ID. The player and battery reflect service
availability. No service data is fabricated.

Move by dragging the body. Resize by dragging the bottom right corner.
A drop on another widget or a shortcut is cancelled. Escape during a drag
restores the original position or the picker if the drag started there.
Adding a widget requires no grid rearrangement. The editing controls occupy
the area normally used by navigation, search and the dock.

| Key | Catalog | Placement |
|---|---|---|
| Arrows | Move between thumbnails | Nudge by 12 px, hold Shift to resize |
| Tab, Shift+Tab | Next or previous thumbnail | Select on this page |
| PgUp, PgDn | Previous or next catalog page | Move the selection to another page, or change page with no selection |
| Enter, Space | Choose | Save the layout |
| Escape | Return to placement | Discard edits |
| Insert, F2 | | Reopen the catalog |
| +, − | | Grow or shrink |
| Delete | | Remove the selected instance |

Click the background to deselect. **Reset** followed by **Done** restores
the automatic layout from the current Home preferences. Cancel leaves
the previous file intact.

## A local card

Copy [today.json](../examples/widgets/today.json) into
`$XDG_CONFIG_HOME/materialand/widgets/` (default
`~/.config/materialand/widgets/`). Open the catalog again to reload definitions.
A widget ID is the filename before `.json`, with 1–64 ASCII letters, digits,
underscores or hyphens. The reserved built-in IDs are `clock`, `analog`,
`date`, `focus`, `player` and `battery`.

```json
{
  "title": "Today",
  "text": "{date} · {time}",
  "icon": "event",
  "tone": "tertiary"
}
```

The title is required, up to 48 characters. Text accepts up to 160 characters
and interpolates `{date}`, `{time}` and `{battery}` when drawn. The optional
icon uses a Material symbol name. Tone can be primary, secondary, tertiary
or surface. Files have a 16 KiB limit. Unknown fields, control characters,
symbolic links and non-regular files are rejected. Reading is bounded to
128 candidate JSON files and 32 accepted definitions. These are local,
declarative widgets. They run no arbitrary commands, access no network
and require no polling or Android runtime.

## Persistence and interaction

`widgets.json` next to config.toml stores a version, a list of IDs, zero-based
page numbers, fractions of available travel per axis and uniform scale from
0.65 to 1.65. The format allows 32 placements. It is separate from the
shortcut workspace. Saving checks the previous contents under the config
lock and uses an atomic write. Repair a malformed or externally modified
layout before retrying. Opening the picker leaves the original workspace
in place until a user makes a choice. Drawing, hit testing and resize handles
share the same transform. Pure movement reuses the rendered texture.

[Android widget discovery](https://developer.android.com/design/ui/mobile/guides/widgets/discovery-promotion)
informed the picker and choice of actual content for previews.
[Widget styling](https://developer.android.com/design/ui/mobile/guides/widgets/style)
informed the relationship between container and content colors.

Run `cargo test --locked --offline android_board_` and
`cargo test --locked --offline widget_layout_` for behavioral checks.
`cargo test --locked --offline -- --ignored write_android_board_frames`
writes renderer previews. Inspect actual dragging, resize and save on a new
nested profile before drawing conclusions about usability.
