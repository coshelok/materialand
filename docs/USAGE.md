# Using Materialand

[Back to the overview](../README.md) · [Configuration](CONFIGURATION.md)

## Keyboard and gestures

| Input | Action |
| --- | --- |
| Tap `Super` (Win), or `Super+H` | Show home and minimize open windows |
| Taskbar app-menu button or `Super+P` | Open the [launcher](#search) and start typing |
| Three-finger swipe up | Open the launcher; close the shade when it is open |
| Three-finger swipe down | Open the shade; close the launcher when it is open |
| Three-finger swipe left or right | Switch to the previous task on release |
| Escape, keyboard Back or mouse Back | Go back one step in the shell. Applications receive the key or button when no panel is open |
| Four-finger swipe up | Open recent apps |
| Four-finger swipe down | Close recent apps |
| `Alt+Tab` / `Alt+Shift+Tab` | Switch windows in recent-use order / reverse order |
| `Super+Tab` / `Super+S` | Toggle recent apps / system shade |
| `Super+↑` | Maximize the focused window |
| `Super+↓` | Leave fullscreen or split, restore a maximized window, or minimize a floating one |
| `Super+←` / `Super+→` | Choose a side for the focused window or focus that side in an existing pair |
| `Super+Shift+←` / `Super+Shift+→` | Move the divider by 5% of the work area |
| `Super+BackSpace` | Leave split screen and restore both windows |
| `Super+Enter` | Open a terminal |
| `Super+D` | Open Appearance with the system palette, or switch the local light/dark theme |
| `Super+Q` | Close the focused window |
| Desktop clock, date, or tray clock | Open date, time and calendar |
| Bell / Wi-Fi / Bluetooth in the system tray | Open notifications / networks / paired devices |

## Layout and navigation

In the default Android layout, press **Super** to return to
[Home](images/android-home-light.jpg). On a wide screen, search and
favorites share a row above Back, Home and Recents. When an app opens,
the taskbar moves to the center and the three buttons move to the right.
You can switch to a gesture handle in [Settings](CONFIGURATION.md#android-desktop).

- Start typing on Home to search, or drag up from empty space for All apps.
- Right-click empty space on Home for [Wallpaper & style](images/android-colors-light.jpg).
  Choose Bloom, Horizon or Tonal, pick a digital or analog clock, and
  select a color palette. Picking a swatch while the system palette is
  active switches to local colors. To follow the system again, choose
  **Settings → Appearance → Color source → System palette**. Back returns
  to quick settings.
- Drag down from the status strip for [quick settings and notifications](#quick-settings-and-notifications).
- Hold an app icon for actions or drag shortcuts between All apps, Home
  and the dock.

Selecting an app from its pin, desktop shortcut or launcher entry brings back
its most recently used window, including after Home. Other windows of that app
stay available separately. A horizontal three-finger swipe switches between
the last two tasks. Back cancels the first selection in split setup before
closing recent apps.

### Home widgets

On a wide Android desktop, the [timer and media controls](images/android-home-light.jpg)
sit beside the clock. Right-click the background and use **Wallpaper & style**
to hide either widget. Your shortcuts keep their positions.

- **Focus timer**. Choose 15, 25 or 45 minutes and press Play. Pause before
  choosing another duration. Reset returns to the start of the selected
  interval. While you work in a window, click the countdown beside the
  status clock to pause or resume. It shows seconds in the last minute.
  Hiding the widget keeps a running timer going until it finishes or the
  session ends. Completion adds a notification. Do not disturb silences
  the banner. Starting a timer leaves your notification preferences alone.
- **Media player**. When an MPRIS player is available, use Previous,
  Play/Pause or Next. The player determines which controls are available.
  Hiding the widget leaves the shade controls available.
- **Calendar**. Click the clock or date to open the [date picker](images/android-calendar-dark.jpg).
  Select a day to see the ISO week and distance from today. Dim dates
  lead into adjacent months. Left and Right move one day, Up and Down
  move a week, and Page Up and Page Down change the month. Press Home
  or click **Today** to return to the current date. Escape closes the panel.

### Power menu

Open the shade and click the power symbol in the top right of the
controls column. In the [Android power menu](images/android-power-light.jpg)
choose **Power settings** for the system profile or choose a session action.
Power off, restart and sign out each open a separate
[confirmation screen](images/android-power-confirm-dark.jpg).
Save your work first.

Use Tab, Shift+Tab or the arrows to select a button, then Enter or Space
to activate it. Confirmation starts with **Cancel** selected. Escape or
Back returns to the choices. Press it again or click outside to dismiss
the menu. In [windowed mode](images/android-power-nested-dark.jpg),
**Close window** ends only the nested session. The host power buttons
are disabled.

### Other layouts

Smart Dock, tablet and classic desktop remain selectable in Settings.

Smart Dock places apps on the left and system controls on the right. Click the battery area to open quick settings, or press `Super+S`. Choose **Settings** for desktop, input and hardware preferences. A maximized client fits above the bottom panel. An application requesting fullscreen gets the complete output. The panel returns when the client exits fullscreen.

The optional tablet layout uses a compact Android-style status strip at the top (time, notifications, radios and battery), with a floating taskbar for pinned and running applications at the bottom. A bare Super press returns home on release; using Super in a shortcut does not trigger Home. Ordinary windows reserve space for the status strip and taskbar; fullscreen applications hide both. The taskbar slides away as the shade or app drawer opens, and remains usable in recent apps. Right-click an app and choose Pin to taskbar or Unpin from taskbar; home shortcuts remain independent. Escape dismisses the current overlay.

## Search

Press **Super+P** to browse the app grid. **Windows** shows open and
minimized windows in recent-use order. **Settings** lists the available
pages. Start typing from the grid to search all three categories, or open
Windows or Settings first to search just that category.

In the [Android drawer](images/android-apps-light.jpg), drag along the
alphabet on the right to jump to a group of installed apps. Drag vertically
in a gap between icons to scroll a long list. At the top, drag down to
close the drawer.

Try `звук` for Sound or `dark theme` for Color mode. A query can combine
words from the name and keywords in any order. Exact and prefix matches
come first, followed by word starts, substrings, multi-word matches and
metadata. Enter on a window restores that specific window.

| Input | Result |
| --- | --- |
| `Tab` / `Shift+Tab` | Switch category and keep the query |
| Arrow keys / `Page Up` / `Page Down` | Move the selection by item, row or page |
| `Home` / `End` | Select the first or last item |
| `Enter` | Open the selected result |
| `Menu` / `Shift+F10` | Open an app's pin, shortcut, action and window menu |
| `Backspace` / `Ctrl+Backspace` | Remove the last grapheme or word |
| Clear button / `Ctrl+U` | Return to the app grid |
| `Esc` / Back | Dismiss a context menu, return to the grid, then close the launcher |

### Installed applications

MateriaLand watches the XDG application directories for installs, removals
and edits. Pins and Home shortcuts survive a missing entry and return when
the same desktop ID reappears. If the pins file cannot be read, fix it
and restart before changing pins.

The session uses `LC_ALL`, then `LC_MESSAGES`, then `LANG` for app and action
names. Translated apps remain searchable by their original names. The
launcher also searches generic names, keywords, desktop IDs and executable
names. Command arguments stay out of search. The Android shell supports English and Russian; other layouts retain their existing labels.

If a program cannot start, look for a five-second message or open the
notification shade to see the reason. Quiet mode suppresses the popup.
A nonzero exit or signal in the first two seconds is reported as an early
exit. A successful handoff to an existing app and later exits stay silent.

## Gesture ownership

Gestures belong to the panel visible when they start. Three fingers down closes an open launcher without opening the shade; three fingers up closes the shade without opening the launcher or recents. Four fingers down closes recents. Other global swipes inside a panel are ignored. A closing animation cannot turn the same action into another overlay. Global swipe directions do not change with scroll inversion.

Three-finger shade/drawer gestures and four-finger recents gestures track movement
before release. Hold still to hold the panel, or reverse direction to bring it back.
Release settles it using distance and recent velocity; a pause clears the fling.
Cancelling the gesture restores its starting state. With Reduce motion enabled,
the action happens at the end of the gesture without intermediate motion.

The drawer's leading corners flatten as it reaches the status strip, and
rows of icons appear in sequence. The shade reveals its header, sliders,
tile rows and notifications as you pull down. Both transitions follow the
drag in either direction. [Watch the Full HD preview](images/android-motion.mp4)

## Touchpad input

Touchpad tapping, tap-and-drag and drag lock are enabled by default in direct sessions. One-finger tap clicks; two-finger tap opens a context menu. Tap, then touch again and move to drag icons, windows, recent-app cards, split dividers or sliders without pressing the pad. Drag lock lets you reposition the finger during a drag; tap again to finish. Two-finger scrolling is explicitly selected when supported, and accidental input while typing is suppressed.

Launcher and shade lists follow two-finger motion directly, then coast on release. Touch the pad again or click to stop; reduced motion disables coasting. A scroll remains attached to its original list, including the two shade columns. Home pages turn once per horizontal two-finger gesture. Native applications retain their own scrolling and inertia. These controls act at the pointer; the touchpad is not mapped to absolute screen coordinates. Nested sessions use the host's tapping/device settings and depend on which gesture events it forwards.

## Switch windows

Hold **Alt** and tap **Tab** to see the last few windows, including
minimized ones. The first step selects the previous window. From Home it
selects the most recently active one. Keep holding Alt and use Tab,
Shift+Tab, the arrow keys or the scroll wheel. The header shows the full
selection's title and position in the list. A small dash marks a minimized
window. Its preview shows the last frame the app submitted.

Release **Alt**, press **Enter** or click a card to switch. **Esc** or
a click outside cancels. Selecting a preview never types Tab into the
application. In a nested session the host may reserve Alt+Tab. Use
**Super+Tab** for recent apps or **Super+P → Windows** to search by title.

## Recent apps and split screen

Open [Android Recents](images/android-recents-dark.jpg) with the square
navigation button or **Super+Tab**. The center card shows the selected
window in its original proportions.

| Action | How |
| --- | --- |
| Browse | Drag a card or the backdrop sideways, scroll, or use the arrows. **Home** and **End** jump to the first and last cards. |
| Restore | Click a preview or press **Enter** for the selected window. With no recent windows, **Enter** opens All apps. |
| Close | Drag a card up, choose **Close** below the selected card, or press **Delete**. A short drag springs back. The app can ask to save work or decline the close request. |
| Pair windows | Choose **Split screen** beneath the first window. Choose **Swap sides** to move it to the other side, then click a second preview or press **Enter**. **Cancel** clears the first choice. |

For a keyboard split, open two windows and press **Super+←** to put the
current window on the left. The overview suggests another window. Press
**Enter** to accept, or use the arrows to pick a different partner. A
minimized window stays minimized until selected. Use **Super+→** while
choosing to reverse the arrangement. **Esc** first cancels the side choice,
then closes recent apps. You can also start from a highlighted recent app.

Once paired, **Super+←** and **Super+→** move focus between the panes.
Add **Shift** to move the divider. Each app's minimum and maximum sizes
limit how far it can move. A fixed-size dialog may be unable to share
the screen. Pick another partner or cancel.

Drag the divider or either adjacent inner window edge to resize both
panes. Right-click the divider or maximize either app to leave split screen.

The other layouts retain a two-row grid when space permits and a carousel
on compact outputs. Use the split icon under a preview, then click a second
preview or its split icon. Click the first icon again to cancel.

## App shortcuts and windows

Double-click a Materialand titlebar to maximize or restore its window.
Drag the titlebar out of a maximized or split layout to float the window
under the pointer. To resize a floating window, aim just outside a side
or corner until the cursor changes. Apps that draw their own titlebar
handle their own buttons and double-clicks.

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

Press **Super+S** or pull down from the status strip. On wide screens
the [Android control center](images/android-shade-dark.jpg) has two
independently scrollable columns.

- Drag the brightness or volume slider. Click the speaker to mute or
  unmute. Choose **Audio output** to change the playback device. A
  control can be unavailable if its service or device is missing.
- Click Wi-Fi or Bluetooth to toggle the radio. The arrow at the right of
  each tile opens its network or device list. **Dark theme** switches
  the color mode.
- The four smaller controls are **Night light**, **Do not disturb**,
  **Reduce motion** and **Style**. Active switches change color and
  become more square. **Style** opens Wallpaper & style.
- Drag a notification sideways to dismiss it, use **Clear all** for the
  list, or choose **Manage** to open notification preferences. On compact
  screens, use the bell in the status strip to open the notification page.

In Smart Dock, open **Settings → Notifications & controls** to [rearrange tiles or hide them](https://github.com/coshelok/materialand/blob/v0.10.0/docs/images/smart-dock-tiles.png). The **Taskbar** page has the same controls for tray icons. Choose **Sound** in the shade to see the current playback device, select a different output or open full sound settings. Back returns to the tiles.

The tablet layout also shows quick settings and notifications side by side
when space permits. Notifications support grouping by app, expand and
collapse, named and default actions, and quiet mode. See
[System controls](SYSTEM_CONTROLS.md) for dependencies and connection setup.

When a media player is active, the shade shows its title and artist above the
notifications. The [Home media widget](#home-widgets) shares the same controls.
Polling stops when neither surface needs media information.

## App icons

App icons come from the `Icon` field of installed `.desktop` entries, including absolute paths and installed icon themes. Home, launcher, dock, server-side titlebars and recent apps share these images; missing or unreadable icons retain their Material fallback. Artwork loads in the background. A themed icon can appear while decoding. PNG and SVG decode directly and legacy formats use GdkPixbuf. An icon theme change outside the watched application folders may require a restart.
