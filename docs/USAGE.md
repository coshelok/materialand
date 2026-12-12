# Using Materialand

[Back to the overview](../README.md) · [Configuration](CONFIGURATION.md)

## Keyboard and gestures

| Input | Action |
| --- | --- |
| Tap `Super` (Win), or `Super+H` | Show home and minimize open windows |
| Taskbar app-menu button or `Super+P` | Open the launcher; type to search apps, windows and settings, Enter to launch, Escape to close |
| Three-finger swipe up | Open the launcher; close the shade when it is open |
| Three-finger swipe down | Open the shade; close the launcher when it is open |
| Three-finger swipe left or right | Switch to the previous task on release |
| Escape, keyboard Back or mouse Back | Go back one step in the shell. Applications receive the key or button when no panel is open |
| Four-finger swipe up | Open recent apps |
| Four-finger swipe down | Close recent apps |
| `Super+Tab` / `Super+S` | Toggle recent apps / system shade |
| `Super+BackSpace` | Leave split screen and restore both windows |
| `Super+Enter` | Open a terminal |
| `Super+D` | Open Appearance with the system palette, or switch the local light/dark theme |
| `Super+Q` | Close the focused window |
| Desktop clock, date, or tray clock | Open date, time and calendar |
| Bell / Wi-Fi / Bluetooth in the system tray | Open notifications / networks / paired devices |

## Layout and navigation

Smart Dock places apps on the left and system controls on the right. Click the battery area to open quick settings, or press `Super+S`. Choose **Settings** for desktop, input and hardware preferences. A maximized client fits above the bottom panel. An application requesting fullscreen gets the complete output. The panel returns when the client exits fullscreen.

The optional tablet layout uses a compact Android-style status strip at the top (time, notifications, radios and battery), with a floating taskbar for pinned and running applications at the bottom. A bare Super press returns home on release; using Super in a shortcut does not trigger Home. Ordinary windows reserve space for the status strip and taskbar; fullscreen applications hide both. The taskbar slides away as the shade or app drawer opens, and remains usable in recent apps. Right-click an app and choose Pin to taskbar or Unpin from taskbar; home shortcuts remain independent. Escape dismisses the current overlay.

Selecting an app from its pin, desktop shortcut or launcher entry brings back
its most recently used window, including after Home. Other windows of that app
stay available separately. A horizontal three-finger swipe switches between
the last two tasks. Back cancels the first selection in split setup before
closing recent apps.

## Search

Typing in the launcher searches app names, open-window titles and Settings
pages. Results are ordered by exact, prefix and substring matches. Arrow keys
move through them; Enter launches an app, restores and focuses a window, or
opens the matching Settings page. Backspace deletes the last character; Escape
or Back closes the launcher.

## Gesture ownership

Gestures belong to the panel visible when they start. Three fingers down closes an open launcher without opening the shade; three fingers up closes the shade without opening the launcher or recents. Four fingers down closes recents. Other global swipes inside a panel are ignored. A closing animation cannot turn the same action into another overlay. Global swipe directions do not change with scroll inversion.

Three-finger shade/drawer gestures and four-finger recents gestures track movement
before release. Hold still to hold the panel, or reverse direction to bring it back.
Release settles it using distance and recent velocity; a pause clears the fling.
Cancelling the gesture restores its starting state. With Reduce motion enabled,
the action happens at the end of the gesture without intermediate motion.

The shade reveals downward from its top edge: header, brightness, tile rows, then
notification content. These phases follow expansion progress, including reversal;
text and icons keep their native size.

## Touchpad input

Touchpad tapping, tap-and-drag and drag lock are enabled by default in direct sessions. One-finger tap clicks; two-finger tap opens a context menu. Tap, then touch again and move to drag icons, windows, recent-app cards, split dividers or sliders without pressing the pad. Drag lock lets you reposition the finger during a drag; tap again to finish. Two-finger scrolling is explicitly selected when supported, and accidental input while typing is suppressed.

Launcher and shade lists follow two-finger motion directly, then coast on release. Touch the pad again or click to stop; reduced motion disables coasting. A scroll remains attached to its original list, including the two shade columns. Home pages turn once per horizontal two-finger gesture. Native applications retain their own scrolling and inertia. These controls act at the pointer; the touchpad is not mapped to absolute screen coordinates. Nested sessions use the host's tapping/device settings and depend on which gesture events it forwards.

## Recent apps and split screen

On wide, sufficiently tall outputs, recent apps use a two-row tablet grid; compact outputs use a carousel. Scroll or use arrow keys, click a preview to restore it, and use its close button or drag it upward to close it. The card continues upward after release; once it leaves the screen, the app receives a normal close request and neighboring cards slide into the gap. A short drag returns smoothly. Applications may still ask to save work; a card returns if its app ignores or cancels closing. Click the split icon under one preview, then click another preview or its split icon to complete the pair. Click the first icon again to cancel. If the apps need more room, the first selection stays active so you can choose another app. Drag the divider or either adjacent inner window edge to resize both panes; right-click the divider or maximize either app to leave split screen.

## App shortcuts and windows

Right-click an app in the launcher, taskbar or home grid. The first two rows
manage its taskbar pin and home shortcut. The following rows show the actions
listed in its `.desktop` file, then its open windows in recent-use order.
Selecting a window brings it forward, restoring it if minimized. An action
such as **New window** starts the command supplied by the app.

Scroll inside a long menu or use the arrow keys. Home and End select the
first and last rows. Press Enter to activate or Escape to dismiss.

## Home shortcuts

Right-click an app to add/remove its home shortcut. Drag an icon to any free cell, or drag it from the launcher onto home. Empty cells stay empty; dropping onto another shortcut swaps the two. Hold an icon near the right edge to create another page. Positions persist in `workspace.json`; existing home shortcuts migrate from `home-apps`, which is kept intact. On taller displays, the date above the shortcut grid opens the calendar. Wide landscape layouts also show a large clock in that header. The grid is centered and limited in width; saved empty cells and shortcut positions are preserved.

## Quick settings and notifications

In Smart Dock, open **Settings → Notifications & controls** to [rearrange tiles or hide them](images/smart-dock-tiles.png). The **Taskbar** page has the same controls for tray icons. Choose **Sound** in the shade to see the current playback device, select a different output or open full sound settings. Back returns to the tiles.

Wi-Fi and Bluetooth tiles show actual service state. Click a tile to toggle the radio; its chevron opens available Wi-Fi networks or paired Bluetooth devices. The shade also shows battery percentage and charging state. In the wide tablet layout, quick settings and notifications sit side by side with independent scrolling. On compact outputs, the status-strip bell opens the notification page. Notifications support individual dismissal, Clear all, named and default actions, grouping by app, collapse/expand and quiet mode. See [System controls](SYSTEM_CONTROLS.md) for dependencies and connection setup.

When a media player is active, the shade shows its title and artist above the
notifications. Use previous, play/pause and next; unavailable transport controls
stay disabled. The player is not queried while the shade is closed.

## App icons

App icons come from the `Icon` field of installed `.desktop` entries, including absolute paths and installed icon themes. Home, launcher, dock, server-side titlebars and recent apps share these images; missing or unreadable icons retain their Material fallback. PNG and SVG decode directly at startup and are cached, so scrolling and animations do not reload image files. Legacy image formats use GdkPixbuf.
