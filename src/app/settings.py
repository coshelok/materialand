"""Wayland settings client for the Materialand session that launched it."""
import concurrent.futures
import json
import re
from functools import partial
import os
import shutil
import socket
import subprocess
import sys
import tomllib

import gi

# The executable bundles these resources with the script. Import them
# normally when running settings.py directly from the source tree.
if "UI_CSS" not in globals():
    from settings_ui import PAGE_ICONS, RU, UI_CSS

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("PangoCairo", "1.0")
gi.require_version("Graphene", "1.0")
gi.require_version("Gsk", "4.0")
from gi.repository import Gdk, Gio, GLib, Graphene, Gsk, Gtk, PangoCairo

try:
    gi.require_version("Adw", "1")
    from gi.repository import Adw
except (ValueError, ImportError):
    Adw = None

workers = concurrent.futures.ThreadPoolExecutor(max_workers=3)
PAGES = {
    "Appearance": ("android", "appearance", "colors", "wallpaper", "fonts", "typography"),
    "Taskbar": ("smart_dock", "navigation", "dock", "statusbar"),
    "Desktop & apps": ("home", "launcher", "apps", "app_menu"),
    "Windows": ("window", "overview", "split"),
    "Keyboard & pointer": ("shortcuts", "input", "cursor", "drag"),
    "Motion": ("motion",),
    "Notifications & controls": ("notifications", "shade", "quick_settings", "calendar", "power", "brightness"),
    "Advanced": ("shape", "state", "shadow", "floating_dock", "switch", "topbar", "panels"),
}
SYSTEM = ("Displays", "Sound", "Network", "Bluetooth", "Power")
# In Android mode present the day-to-day settings first. Remaining geometry,
# compatibility profiles and individual color tokens stay searchable, and are
# constructed only when their section is expanded.
ANDROID_PAGES = {
    "Appearance": (
        ("Home", ("android.wallpaper", "android.clock", "android.show_timer", "android.show_player")),
        ("Colors", ("appearance.palette_source", "appearance.color_mode", "appearance.theme",
                    "appearance.variant", "appearance.seed")),
        ("Interface", ("android.navigation", "android.language", "fonts.scale", "fonts.family",
                       "fonts.symbols", "appearance.reduce_motion")),
        ("Custom wallpaper", ("appearance.wallpaper", "appearance.wallpaper_mode",
                              "appearance.wallpaper_x", "appearance.wallpaper_y")),
    ),
    "Taskbar": (
        ("Navigation", ("android.navigation", "navigation.tablet_maximize_apps")),
        ("Dock", ("dock.icon_size", "dock.gap", "dock.height")),
        ("Statusbar", ("statusbar.font_size", "statusbar.icon_size", "statusbar.height")),
    ),
    "Desktop & apps": (
        ("App icons", ("apps.themed_icons", "apps.icon_shape", "apps.label_size")),
        ("Home", ("home.show_search", "home.show_labels", "home.show_clock", "home.show_date",
                  "home.clock_side", "home.timer_first", "home.max_columns", "home.max_rows")),
        ("Launcher", ("launcher.show_labels", "launcher.fullscreen", "launcher.max_columns")),
    ),
    "Windows": (
        ("Apps", ("navigation.tablet_maximize_apps", "window.width", "window.height")),
        ("Overview", ("overview.grid_columns", "overview.grid_rows", "overview.grid_threshold")),
        ("Split", ("split.minimum_width", "split.divider_width", "split.divider_hit_width")),
    ),
    "Keyboard & pointer": (
        ("Touchpad", ("input.touchpad.tap_to_click", "input.touchpad.tap_drag",
                      "input.touchpad.drag_lock", "input.touchpad.disable_while_typing",
                      "input.touchpad.invert_scroll", "input.touchpad.kinetic_scroll")),
        ("Cursor", ("cursor.size",)),
        ("Shortcuts", ("shortcuts.home", "shortcuts.launcher", "shortcuts.shade", "shortcuts.overview",
                       "shortcuts.terminal", "shortcuts.theme", "shortcuts.close")),
    ),
    "Notifications & controls": (
        ("Notifications", ("notifications.history_limit", "notifications.default_seconds")),
        ("Shade", ("shade.fullscreen",)),
    ),
}

COUNT_RANGES = {
    "android.tile_columns": (1, 3), "shade.wide_columns": (2, 6),
    "home.max_rows": (1, 16), "home.max_columns": (1, 16), "launcher.max_columns": (1, 16),
    "overview.grid_rows": (1, 4), "overview.grid_columns": (1, 6),
}
CHOICES = {
    "fonts.family": ["auto", "google_sans", "roboto"],
    "fonts.symbols": ["auto", "rounded", "classic"],
    "appearance.palette_source": ["system", "local"],
    "appearance.color_mode": ["auto", "light", "dark"],
    "appearance.theme": ["dark", "light"],
    "appearance.variant": ["Tonal spot", "Vibrant", "Expressive", "Content", "Fidelity", "Rainbow", "Fruit salad", "Neutral", "Monochrome"],
    "navigation.mode": ["android", "smart_dock", "tablet", "desktop"],
    "android.clock": ["digital", "analog"],
    "android.navigation": ["buttons", "gestures"],
    "android.wallpaper": ["bloom", "horizon", "tonal", "image"],
    "appearance.wallpaper_mode": ["fill", "fit", "center"],
    "home.clock_side": ["left", "right"],
    "apps.icon_shape": ["squircle", "circle", "rounded_square"],
    "motion.preset": ["expressive", "standard", "responsive", "smooth", "legacy"],
    "android.language": ["auto", "en", "ru"],
}
MOTION_MAIN = ("appearance.reduce_motion", "motion.preset", "motion.speed", "motion.bounce",
               "motion.large_speed", "motion.interaction_speed", "motion.effects_speed")
SETTING_NAMES = {
    "navigation.tablet_maximize_apps": "Expand apps to fill the screen",
    "dock.height": "Taskbar height", "dock.icon_size": "App icon size", "dock.gap": "Icon spacing",
    "statusbar.font_size": "Clock and battery text", "statusbar.icon_size": "Status icon size",
    "statusbar.height": "Status bar height", "launcher.fullscreen": "Expanded app drawer",
    "window.width": "Initial window width", "window.height": "Initial window height",
    "overview.grid_columns": "Preview columns", "overview.grid_rows": "Preview rows",
    "overview.grid_threshold": "Minimum screen width for grid",
    "split.minimum_width": "Minimum app width", "split.divider_width": "Divider width",
    "split.divider_hit_width": "Divider touch area",
    "cursor.size": "Pointer size", "shortcuts.terminal": "Terminal",
    "shortcuts.theme": "Switch theme", "shortcuts.close": "Close window",
    "notifications.default_seconds": "Default timeout in seconds",
    "shade.fullscreen": "Expanded shade", "fonts.directory": "Font directory",
    "fonts.family": "Shell typeface", "fonts.symbols": "System icons",
    "apps.icon_shape": "Icon background shape", "fonts.scale": "Text scale",
    "appearance.wallpaper": "Wallpaper file", "appearance.wallpaper_mode": "Image layout",
    "home.clock_side": "Clock and date position", "home.timer_first": "Place timer before media",
    "motion.speed": "Overall speed", "motion.bounce": "Rebound",
    "motion.large_speed": "Windows, Recents and panels", "motion.interaction_speed": "Press response",
    "motion.effects_speed": "Visual effects",
    "android.navigation": "System navigation",
    "android.clock": "Home clock", "android.wallpaper": "Home wallpaper",
    "android.language": "Shell language",
    "android.show_timer": "Home focus timer", "android.show_player": "Home media controls",
    "navigation.mode": "Desktop layout", "appearance.color_mode": "Color mode", "appearance.palette_source": "Color source",
    "smart_dock.tiles": "Smart Dock quick settings tiles",
    "android.tiles": "Android quick settings tiles",
    "android.compact_tiles": "Compact switches",
    "android.tile_columns": "Columns of full tiles",
    "appearance.theme": "Local color mode", "appearance.seed": "Local seed color",
    "appearance.variant": "Local palette variant", "smart_dock.tray": "System tray order",
}
SETTING_HINTS = {
    "navigation.tablet_maximize_apps": "Dialogs and fixed-size windows stay floating.",
    "apps.themed_icons": "Use wallpaper colors on Home and the taskbar. All apps keeps the original colors.",
    "overview.grid_threshold": "Use the carousel on narrower screens.",
    "input.touchpad.drag_lock": "Lift your finger to keep dragging. Tap again to release.",
    "input.touchpad.kinetic_scroll": "Let lists coast after a two-finger scroll.",
    "notifications.default_seconds": "Applies when the app sets no timeout. Use 0 to keep notifications.",
    "android.wallpaper": "Select Image after choosing a wallpaper file.",
    "appearance.wallpaper": "Choose a PNG, JPEG or WebP up to 32 MiB. Select Image above to display it.",
    "motion.preset": "Preview a preset before applying it. Explicit spring settings take priority.",
    "fonts.directory": "A directory with Regular.ttf and optional Medium.ttf and Bold.ttf takes priority over the built-in typeface.",
    "appearance.palette_source": "Use the system palette or generate colors from a local seed.",
    "appearance.color_mode": "Follow the system or choose a light or dark palette.",
    "appearance.theme": "Used for local colors or when the system palette is unavailable.",
    "appearance.variant": "Choose how the seed color shapes the local palette.",
    "appearance.seed": "Enter a hex color such as #6750A4 or leave empty to sample the wallpaper.",
    "appearance.reduce_motion": "Skip transitions and spring effects.",
}
ANDROID_SWITCHES = {
    "dark_mode": "Dark theme", "night_light": "Night light",
    "quiet": "Do not disturb", "reduce_motion": "Reduce motion",
}
ANDROID_TILE_KEYS = ("android.tiles", "android.tile_columns", "android.compact_tiles")
ORDERED_CONTROLS = {
    "android.tiles": {
        "wifi": "Wi-Fi", "bluetooth": "Bluetooth", "sound": "Audio output",
        **ANDROID_SWITCHES,
    },
    "android.compact_tiles": ANDROID_SWITCHES,
    "smart_dock.tiles": {
        "settings": "Settings", "night_light": "Night light", "sound": "Sound",
        "brightness": "Brightness", "wifi": "Wi-Fi", "bluetooth": "Bluetooth",
    },
    "smart_dock.tray": {
        "notifications": "Notifications", "wifi": "Wi-Fi", "bluetooth": "Bluetooth",
        "battery": "Battery", "clock": "Clock",
    },
}
CHOICE_NAMES = {"smart_dock": "Smart Dock", "tablet": "Tablet", "desktop": "Classic desktop", "system": "System palette", "local": "Local palette"}
CHOICE_NAMES.update({"android": "Android on PC", "buttons": "Three buttons", "gestures": "Gesture handle", "en": "English", "ru": "Русский"})
CHOICE_NAMES["google_sans"] = "Google Sans"


def load_ui_fonts():
    directory = os.environ.pop("MATERIALAND_UI_FONTS", "")
    font_map = PangoCairo.FontMap.get_default()
    symbols = False
    if directory and hasattr(font_map, "add_font_file"):
        for stem in ("GoogleSans-Regular", "GoogleSans-Medium", "GoogleSans-Bold",
                     "Roboto-Regular", "Roboto-Medium", "Roboto-Bold", "MaterialSymbolsRounded"):
            path = os.path.join(directory, stem + ".ttf")
            if os.path.isfile(path):
                try:
                    if font_map.add_font_file(path) and stem == "MaterialSymbolsRounded":
                        symbols = True
                except GLib.Error:
                    pass
    return symbols


def tr(label, context=None):
    if not getattr(Gio.Application.get_default(), "russian", False):
        return label
    return RU.get((context, label), RU.get(label, label))


def setting_name(key):
    return SETTING_NAMES.get(key, key.split(".")[-1].replace("_", " ").capitalize())


def choice_name(choice, key=None):
    return tr(CHOICE_NAMES.get(choice, choice.replace("_", " ").capitalize()), key)


def rpc(op, **args):
    path = os.environ.get("MATERIALAND_SETTINGS_SOCKET")
    if not path:
        raise RuntimeError("Open Settings from the Materialand session")
    with socket.socket(socket.AF_UNIX) as stream:
        stream.settimeout(7)
        stream.connect(path)
        stream.sendall(json.dumps(dict(op=op, **args)).encode() + b"\n")
        with stream.makefile("rb") as reader:
            reply = json.load(reader)
    if "error" in reply:
        raise ValueError(reply["error"])
    return reply["result"]


def command(*args):
    result = subprocess.run(args, capture_output=True, text=True, timeout=25, env=dict(os.environ, LC_ALL="C"))
    if result.returncode:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip() or "Command failed")
    return result.stdout.strip()


def flatten(values, prefix=""):
    for name, value in values.items():
        path = prefix + name
        if isinstance(value, dict):
            yield from flatten(value, path + ".")
        elif path != "schema_version":
            yield path, value


def button(label, action):
    widget = Gtk.Button(label=tr(label), valign=Gtk.Align.CENTER)
    if label == "↶":
        widget.set_icon_name("edit-undo-symbolic")
        widget.set_tooltip_text(tr("Restore default"))
        widget.add_css_class("reset")
    widget.connect("clicked", lambda *_: action())
    return widget


def rounded(snapshot, color, x, y, width, height, radius):
    rect = Graphene.Rect().init(x, y, width, height)
    # init_from_rect returns a borrowed pointer. Keep its owner alive.
    clip = Gsk.RoundedRect()
    clip.init_from_rect(rect, radius)
    snapshot.push_rounded_clip(clip)
    snapshot.append_color(color, rect)
    snapshot.pop()


class Toggle(Gtk.Switch):
    """Keep GTK's keyboard, drag, state and accessibility behavior."""
    def do_snapshot(self, snapshot):
        Gtk.Switch.do_snapshot(self, snapshot)
        # Follow the real handle during an in-flight drag or reversal.
        knob = self.get_last_child()
        if not knob or knob.get_css_name() != "slider":
            return
        ok, bounds = knob.compute_bounds(self)
        if not ok or bounds.get_width() < 12:
            return
        color = self.get_color() if hasattr(self, "get_color") else self.get_style_context().get_color()
        cx = bounds.get_x() + bounds.get_width() / 2
        cy = bounds.get_y() + bounds.get_height() / 2
        def segment(x, y, length, angle):
            snapshot.save()
            snapshot.translate(Graphene.Point().init(cx + x, cy + y))
            snapshot.rotate(angle)
            rounded(snapshot, color, -length / 2, -1.1, length, 2.2, 1.1)
            snapshot.restore()
        if self.get_state():
            segment(-3.6, 1.8, 7.6, 45)
            segment(2, 0, 13, -45)
        else:
            segment(0, 0, 12, 45)
            segment(0, 0, 12, -45)


class MotionPreview(Gtk.Widget):
    """Illustrate the three live spring tracks returned by the compositor."""
    def __init__(self):
        super().__init__(height_request=94, hexpand=True)
        self.tracks = (0., 0., 0.)
        self.colors = {}

    def do_snapshot(self, snapshot):
        app = self.get_root().get_application()
        if not app.palette:
            return
        if self.colors.get("palette") is not app.palette:
            self.colors = {"palette": app.palette}
            for name in ("accent", "on_accent", "accent_bg", "selected", "tertiary", "on_tertiary"):
                color = Gdk.RGBA()
                color.parse(app.palette[name])
                self.colors[name] = color

        def box(role, x, y, w, h, r):
            rounded(snapshot, self.colors[role], x - w / 2, y - h / 2, w, h, r)

        width = self.get_width() / 3
        if width <= 0:
            return
        press, panel, effect = self.tracks
        snapshot.save()
        snapshot.translate(Graphene.Point().init(0, self.get_height() / 2))
        zoom = min(1., width / 154)
        snapshot.scale(zoom, zoom)
        center = width / (2 * zoom)

        # A filled button changes shape and compresses around its center.
        scale = 1 - (1 - app.values.get("motion.press_scale", .9)) * press
        box("accent", center, 0, 112 * scale, 56 * scale, 28 - 14 * press)
        box("on_accent", center, 0, 21 * scale, 3 * scale, 1.5)
        box("on_accent", center, 0, 3 * scale, 21 * scale, 1.5)

        # Keep the three examples centered at rest and under reversal.
        x = 3 * center
        height = 40 + 44 * panel
        box("selected", x, 0, 134, height, 20)
        box("accent_bg", x, -22 * panel, 114, 20, 10)
        box("accent", x - 19, -22 * panel, 76, 20, 10)
        if panel > 0:
            snapshot.push_opacity(min(1., panel))
            for dx, role in ((-30, "accent"), (30, "tertiary")):
                box(role, x + dx, 20 - 5 * panel, 54, 32 * panel, 14)
            snapshot.pop()

        # The opacity spring blends a moon into daylight without overshoot.
        x = 5 * center
        box("tertiary", x, 0, 68, 68, 34)
        box("on_tertiary", x, 0, 32, 32, 16)
        box("tertiary", x + 7, -6, 28, 28, 14)
        if effect > 0:
            snapshot.push_opacity(min(1., effect))
            box("accent", x, 0, 68, 68, 34)
            box("on_accent", x, 0, 24, 24, 12)
            snapshot.translate(Graphene.Point().init(x, 0))
            for _ in range(8):
                box("on_accent", 0, -20, 3, 7, 1.5)
                snapshot.rotate(45)
            snapshot.pop()
        snapshot.restore()


class Settings(Gtk.Application):
    def __init__(self):
        super().__init__(application_id="org.materialand.Settings", flags=Gio.ApplicationFlags.HANDLES_COMMAND_LINE)
        self.values = {}
        self.live = {}
        self.editors = {}
        self.initializing = True
        self.hints = {}
        self.page = "Appearance"
        self.sequence = 0
        self.palette = None
        self.russian = False
        self.symbols = load_ui_fonts()
        self.page_labels = {}
        self.rows = None
        self.last_page = None
        self.last_query = ""
        self.pin_rows = None
        self.destination = None
        self.polling = False
        self.advanced_motion = False
        self.expanded = set()
        self.display_info = None
        page = Gio.SimpleAction.new("open-page", GLib.VariantType.new("s"))
        page.connect("activate", lambda _, value: self.navigate(value.get_string()))
        self.add_action(page)

    def do_command_line(self, invocation):
        args = invocation.get_arguments()
        # Presenting the first window can select the first sidebar row.
        # Keep the requested page independent of those selection callbacks.
        destination = args[1] if len(args) > 1 else "Appearance"
        self.navigate(destination)
        return 0

    def navigate(self, destination):
        self.activate()
        if self.initializing:
            self.destination = destination
        else:
            # The compositor is animating the task from its launcher result.
            # Do not crossfade a stale page on top of that transition.
            transition = self.content.get_transition_type()
            self.content.set_transition_type(Gtk.StackTransitionType.NONE)
            try:
                self.open_destination(destination)
            finally:
                self.content.set_transition_type(transition)

    def do_activate(self):
        if self.props.active_window:
            if not self.initializing:
                self.props.active_window.present()
            return
        self.window = Gtk.ApplicationWindow(application=self, title="Materialand Settings")
        self.window.set_default_size(1120, 780)
        root = Gtk.Overlay()
        header = Gtk.HeaderBar()
        self.app_title = Gtk.Label(label="Settings")
        self.app_title.add_css_class("app-title")
        header.pack_start(self.app_title)
        self.search = Gtk.SearchEntry(placeholder_text="Find a setting", width_chars=32)
        self.search.connect("search-changed", self.search_changed)
        keys = Gtk.EventControllerKey()
        keys.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
        keys.connect("key-pressed", self.back_from_pins)
        self.window.add_controller(keys)
        header.set_title_widget(self.search)
        self.window.set_titlebar(header)
        main = Gtk.Box(spacing=16, vexpand=True)
        root.set_child(main)
        self.sidebar = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE, width_request=340)
        self.sidebar.add_css_class("sidebar")
        for index, page in enumerate((*PAGES, *SYSTEM)):
            glyph, fallback = PAGE_ICONS[page]
            item = Gtk.Box(spacing=16)
            if self.symbols:
                icon = Gtk.Label(label=glyph)
                icon.add_css_class("symbol")
            else:
                icon = Gtk.Image.new_from_icon_name(fallback)
                icon.set_pixel_size(22)
            icon.add_css_class("nav-icon")
            icon.add_css_class(f"category-{index}")
            item.append(icon)
            label = Gtk.Label(label=page, xalign=0, wrap=True)
            self.page_labels[page] = label
            item.append(label)
            self.sidebar.append(item)
        side = Gtk.ScrolledWindow(child=self.sidebar)
        side.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        main.append(side)
        self.content = Gtk.Stack(hexpand=True, vexpand=True, hhomogeneous=False, vhomogeneous=False,
                                 transition_type=Gtk.StackTransitionType.CROSSFADE,
                                 transition_duration=170)
        main.append(self.content)
        self.message = Gtk.Label(wrap=True, max_width_chars=60)
        self.message_close = Gtk.Button(icon_name="window-close-symbolic")
        self.message_close.connect("clicked", lambda _: self.notice(""))
        self.message_timeout = None
        bar = Gtk.Box(spacing=16)
        bar.add_css_class("snackbar")
        bar.append(self.message)
        bar.append(self.message_close)
        self.snackbar = Gtk.Revealer(child=bar, halign=Gtk.Align.CENTER, valign=Gtk.Align.END,
                                     transition_type=Gtk.RevealerTransitionType.SLIDE_UP)
        root.add_overlay(self.snackbar)
        self.sidebar.connect("row-selected", self.select)
        self.window.set_child(root)
        self.provider = Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), self.provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        self.refresh()

    def start_page(self, page):
        if self.last_page == page:
            while self.body.get_first_child():
                self.body.remove(self.body.get_first_child())
            return
        self.last_page = page
        self.body = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2,
                            margin_top=8, margin_bottom=28, margin_start=16, margin_end=24)
        child = self.body
        if Adw is not None:
            child = Adw.Clamp(child=self.body, maximum_size=1140, tightening_threshold=860)
        scroll = Gtk.ScrolledWindow(child=child)
        # Keep the previous page just long enough to fade into the new one.
        while self.content.get_first_child() != self.content.get_visible_child():
            self.content.remove(self.content.get_first_child())
        self.content.add_child(scroll)
        self.content.set_visible_child(scroll)

    def notice(self, text, error=False):
        if self.message_timeout is not None:
            GLib.source_remove(self.message_timeout)
            self.message_timeout = None
        if text:
            self.message.set_text(text)
            self.message_close.set_tooltip_text(tr("Dismiss"))
            self.message_close.set_visible(error)
        self.snackbar.set_reveal_child(bool(text))
        if text and not error:
            def hide():
                self.message_timeout = None
                self.snackbar.set_reveal_child(False)
                return False
            self.message_timeout = GLib.timeout_add(1700, hide)

    def background(self, work, success, finished=None):
        def done(future):
            def deliver():
                try:
                    success(future.result())
                except Exception as exc:
                    self.notice(str(exc), error=True)
                finally:
                    if finished:
                        finished()
                return False
            GLib.idle_add(deliver)
        workers.submit(work).add_done_callback(done)

    def refresh(self):
        # Map once the initial palette and page are available. Presenting an
        # empty window first gives GTK time to paint a white frame in dark mode.
        remaining = 2
        def ready():
            nonlocal remaining
            remaining -= 1
            if remaining or not self.initializing:
                return
            self.initializing = False
            try:
                self.open_destination(self.destination or "Appearance")
                self.destination = None
            finally:
                self.window.present()
                GLib.timeout_add_seconds(2, self.poll_session)

        def loaded(document):
            self.values = dict(flatten(tomllib.loads(document)))
            if self.initializing:
                self.values.update(self.live)
            section = ""
            self.hints.clear()
            for line in document.splitlines():
                header = re.fullmatch(r"\[([\w.]+)\]", line.strip())
                if header:
                    section = header[1]
                comment = re.match(r"^([\w]+)\s*=.*?\s+#\s*(.+)$", line)
                if comment:
                    self.hints[f"{section}.{comment[1]}"] = comment[2]
            self.render()
        self.background(lambda: rpc("get"), loaded, ready)
        self.background(lambda: rpc("palette"), self.apply_colors, ready)

    def apply_colors(self, colors):
        self.live = colors.pop("live", {})
        redraw = False
        if self.values:
            for key, value in self.live.items():
                if self.values.get(key) == value:
                    continue
                self.values[key] = value
                if self.pin_rows is not None:
                    continue
                if key == "appearance.reduce_motion" and self.page == "Motion" and not self.last_query:
                    redraw = True
                if key == "appearance.palette_source" and self.page == "Appearance" and not self.last_query:
                    redraw = True
                if key in ANDROID_TILE_KEYS and self.page == "Notifications & controls" and not self.last_query:
                    redraw = True
                if key in self.editors:
                    # Preserve scroll, keyboard focus and unfinished text in
                    # other rows. Updating a control must not write it back.
                    widget, handler, choices = self.editors[key]
                    with widget.handler_block(handler):
                        if choices is None:
                            widget.set_active(value)
                        elif value in choices:
                            widget.set_selected(choices.index(value))
        if self.palette == colors:
            if redraw:
                self.render()
            return
        self.palette = colors
        settings = Gtk.Settings.get_default()
        if settings.find_property("gtk-interface-color-scheme"):
            scheme = Gtk.InterfaceColorScheme.DARK if colors["dark"] else Gtk.InterfaceColorScheme.LIGHT
            settings.set_property("gtk-interface-color-scheme", scheme)
        else:
            settings.set_property("gtk-application-prefer-dark-theme", colors["dark"])
        self.content.set_transition_duration(170 if colors["motion"] else 0)
        settings.set_property("gtk-enable-animations", colors["motion"])
        family = '"Google Sans", "Roboto"' if colors["google_sans"] else '"Roboto"'
        badges = []
        for index, page in enumerate((*PAGES, *SYSTEM)):
            bg, fg = colors["badges"][page]
            badges.append(f".category-{index} {{ background: #{bg:06x}; color: #{fg:06x}; }}")
        css = UI_CSS % dict(colors, family=family, size=round(18 * colors["scale"]), badges_css="\n".join(badges))
        self.provider.load_from_data(css.encode())
        if self.russian != colors["ru"]:
            self.russian = colors["ru"]
            self.app_title.set_text(tr("Settings"))
            self.window.set_title(tr("Settings"))
            self.search.set_property("placeholder-text", tr("Find a setting"))
            for page, label in self.page_labels.items():
                label.set_text(tr(page))
            redraw = True
        if redraw:
            self.render()

    def poll_session(self):
        if self.polling or not self.window.get_mapped():
            return True
        self.polling = True
        displays = self.page == "Displays" and not self.search.get_text()

        def read():
            return rpc("palette"), rpc("display") if displays else None

        def update(result):
            colors, display = result
            self.apply_colors(colors)
            if display is not None and display != self.display_info and self.page == "Displays":
                self.render()

        self.background(read, update, lambda: setattr(self, "polling", False))
        return True

    def select(self, _list, row):
        if row:
            self.page = (*PAGES, *SYSTEM)[row.get_index()]
            self.search.set_text("")
            self.render()

    def row(self, title, widget=None, subtitle=None, *, literal=False):
        if self.rows is None or self.body.get_last_child() != self.rows:
            self.rows = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
            self.body.append(self.rows)
        box = Gtk.Box(spacing=12)
        box.add_css_class("setting-row")
        labels = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True, valign=Gtk.Align.CENTER)
        name = Gtk.Label(label=title if literal else tr(title), xalign=0, wrap=True)
        name.add_css_class("name")
        labels.append(name)
        if subtitle:
            detail = Gtk.Label(label=tr(subtitle), xalign=0, wrap=True, margin_top=3)
            detail.add_css_class("detail")
            labels.append(detail)
        box.append(labels)
        if widget:
            widget.set_valign(Gtk.Align.CENTER)
            box.append(widget)
            name.set_mnemonic_widget(widget)
            if isinstance(widget, Gtk.Switch):
                box.add_css_class("switch-row")
                labels.set_cursor_from_name("pointer")
                click = Gtk.GestureClick(button=1)
                def release(_click, count, x, y):
                    if count == 1 and labels.contains(x, y) and widget.get_sensitive():
                        widget.activate()
                click.connect("released", release)
                labels.add_controller(click)
        self.rows.append(box)
        return box

    def save(self, key, raw=None):
        # Keep the interface at full contrast while the server validates
        # the edit. Avoid a one-frame grey flash on every switch press.
        self.window.set_can_target(False)
        def update():
            return rpc("reset", key=key) if raw is None else rpc("set", key=key, value=raw)
        def saved(_):
            self.notice(tr("Saved"))
        def finish():
            self.window.set_can_target(True)
            self.refresh()
        self.background(update, saved, finish)

    def ordered_controls(self, key, visible):
        labels = ORDERED_CONTROLS[key]
        sizes = key == "android.compact_tiles"
        hint = ("Enable half-width icons with labels below. Hidden switches keep their size."
                if sizes else "Drag the handle or use the arrows. Hidden items appear last.")
        self.row(setting_name(key), button("Reset", lambda: self.save(key)), hint)

        def move(index, step):
            updated = visible.copy()
            other = index + step
            updated[index], updated[other] = updated[other], updated[index]
            self.save(key, json.dumps(updated))

        def toggle(_control, enabled, item):
            updated = visible + [item] if enabled else [v for v in visible if v != item]
            self.save(key, json.dumps(updated))
            return True

        def drop(target, token, _x, _y, index):
            # Reject drops from other processes, other editors and stale rows.
            event = target.get_current_drop()
            if event is None or event.get_drag() is None or not token.startswith(key + "/"):
                return False
            item = token[len(key) + 1:]
            if item not in visible or visible != self.values.get(key):
                return False
            updated = visible.copy()
            updated.remove(item)
            updated.insert(index, item)
            if updated != visible:
                self.save(key, json.dumps(updated))
            return True

        for i, item in enumerate(visible + [v for v in labels if v not in visible]):
            active = i < len(visible)
            row = self.row(labels[item])
            if active and not sizes:
                grip = Gtk.Image.new_from_icon_name("list-drag-handle-symbolic")
                grip.set_tooltip_text(tr("Drag to reorder") + " · " + tr(labels[item]))
                grip.set_cursor_from_name("grab")
                source = Gtk.DragSource(actions=Gdk.DragAction.MOVE)
                source.set_content(Gdk.ContentProvider.new_for_value(key + "/" + item))
                grip.add_controller(source)
                row.prepend(grip)
                target = Gtk.DropTarget.new(str, Gdk.DragAction.MOVE)
                target.connect("drop", drop, i)
                row.add_controller(target)
                for step, arrow, direction in [(-1, "↑", "Move up"), (1, "↓", "Move down")]:
                    control = button(arrow, partial(move, i, step))
                    control.set_tooltip_text(tr(direction) + " · " + tr(labels[item]))
                    control.set_sensitive(0 <= i + step < len(visible))
                    row.append(control)
            switch = Toggle(active=active, valign=Gtk.Align.CENTER)
            if active and key.endswith(".tiles") and len(visible) == 1:
                switch.set_sensitive(False)
                switch.set_tooltip_text(tr("Keep at least one tile visible"))
            switch.connect("state-set", toggle, item)
            row.append(switch)

    def choose_wallpaper(self):
        picker = Gtk.FileChooserNative.new(tr("Wallpaper file"), self.window, Gtk.FileChooserAction.OPEN, tr("Choose"), tr("Cancel"))
        images = Gtk.FileFilter()
        images.set_name("PNG, JPEG, WebP")
        for mime in ("image/png", "image/jpeg", "image/webp"):
            images.add_mime_type(mime)
        picker.add_filter(images)

        def selected(dialog, response):
            file = dialog.get_file() if response == Gtk.ResponseType.ACCEPT else None
            if file and file.get_path():
                self.save("appearance.wallpaper", json.dumps(file.get_path(), ensure_ascii=False))
            dialog.destroy()
        picker.connect("response", selected)
        picker.show()

    def motion_preview(self, preset):
        panel = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        panel.add_css_class("setting-row")
        demo = MotionPreview()
        panel.append(demo)
        labels = Gtk.Box(homogeneous=True)
        for name in ("Press", "Panel", "Effect"):
            label = Gtk.Label(label=tr(name))
            label.add_css_class("detail")
            labels.append(label)
        panel.append(labels)
        self.rows.append(panel)
        sequence = self.sequence
        callback = None

        def play(samples):
            nonlocal callback
            if not samples or self.sequence != sequence:
                return
            if callback is not None:
                panel.remove_tick_callback(callback)
            start = None

            def tick(widget, clock):
                nonlocal start, callback
                if sequence != self.sequence:
                    return False
                now = clock.get_frame_time()
                if start is None:
                    start = now
                frame = min((now - start) * 240 // 1_000_000, len(samples) - 1)
                demo.tracks = samples[frame] if frame < len(samples) - 1 else (0., 0., 0.)
                demo.queue_draw()
                if frame == len(samples) - 1:
                    callback = None
                    return False
                return True
            callback = panel.add_tick_callback(tick)

        def preview():
            selected = CHOICES["motion.preset"][preset.get_selected()]
            self.background(lambda: rpc("motion-preview", preset=selected), play)
        play_button = button("Preview movement", preview)
        play_button.set_halign(Gtk.Align.CENTER)
        panel.append(play_button)

    def motion_page(self):
        if not self.values:
            return
        for key in MOTION_MAIN:
            if key == "motion.preset":
                options = CHOICES[key]
                control = Gtk.DropDown.new_from_strings([choice_name(v) for v in options])
                control.set_selected(options.index(self.values[key]))
                row = self.row("Motion preset", control, SETTING_HINTS[key])
                row.append(button("Apply", lambda: self.save("motion.preset", json.dumps(options[control.get_selected()]))))
                row.append(button("↶", lambda: self.save("motion.preset")))
                if not self.values["appearance.reduce_motion"]:
                    self.motion_preview(control)
            else:
                self.editor(key, self.values[key])

        def toggle():
            self.advanced_motion = not self.advanced_motion
            self.render()
        more = button("Hide advanced motion" if self.advanced_motion else "Show advanced motion", toggle)
        more.add_css_class("more")
        self.body.append(more)
        if self.advanced_motion:
            for key, value in self.values.items():
                overview = key.startswith("overview.") and key.endswith(("_stiffness", "_damping"))
                if (key.startswith("motion.") or overview) and key not in MOTION_MAIN:
                    self.editor(key, value)

    def setting_hint(self, key):
        if key in SETTING_HINTS:
            return SETTING_HINTS[key]
        if self.russian and setting_name(key) in RU:
            return None
        return self.hints.get(key)

    def editor(self, key, value):
        if key in ORDERED_CONTROLS:
            self.ordered_controls(key, value)
            return
        name = setting_name(key)
        hint = self.setting_hint(key)
        if key == "appearance.theme" and self.values.get("appearance.palette_source") == "local":
            name, hint = "Color mode", None
        if (key.startswith("motion.") and key.endswith("speed")) or key in ("motion.bounce", "fonts.scale"):
            lower, upper = {"motion.bounce": (0., 1.5), "fonts.scale": (0.85, 1.25)}.get(key, (0.5, 2.))
            control = Gtk.SpinButton.new_with_range(lower, upper, 0.05)
            control.set_digits(2)
            control.set_value(value)
            box = self.row(name, control, self.setting_hint(key))
            box.append(button("Apply", lambda: self.save(key, str(round(control.get_value(), 2)))))
            box.append(button("↶", lambda: self.save(key)))
            return
        if key in COUNT_RANGES or key in CHOICES or key.startswith("shortcuts."):
            if key in COUNT_RANGES:
                lo, hi = COUNT_RANGES[key]
                choices = list(range(lo, hi + 1))
                labels = [str(n) for n in choices]
            elif key.startswith("shortcuts."):
                occupied = {v for k, v in self.values.items() if k.startswith("shortcuts.") and k != key}
                choices = [c for c in [*"abcdefghijklmnopqrstuvwxyz", "Return", "Tab"] if c not in occupied]
                labels = ["Super + " + ("Enter" if c == "Return" else c.upper() if len(c) == 1 else c)
                          for c in choices]
            else:
                choices = CHOICES[key]
                labels = [choice_name(c, key) for c in choices]
            control = Gtk.DropDown.new_from_strings(labels)
            control.set_selected(next((i for i,s in enumerate(choices) if str(s).lower()==str(value).lower()), 0))
            handler = control.connect("notify::selected", lambda w,*_: self.save(key,json.dumps(choices[w.get_selected()])))
            self.editors[key] = (control, handler, choices)
        elif isinstance(value, bool):
            control = Toggle(active=value, valign=Gtk.Align.CENTER)
            # GTK updates the track with the handle. The server readback
            # restores the previous value if validation or writing fails.
            handler = control.connect("state-set", lambda _w, state: self.save(key, json.dumps(state)) or False)
            self.editors[key] = (control, handler, None)
        else:
            control = Gtk.Entry(width_chars=18, max_width_chars=28, valign=Gtk.Align.CENTER)
            control.set_text(value if isinstance(value,str) else json.dumps(value))
            control.connect("activate",lambda w: self.save(key,json.dumps(w.get_text()) if isinstance(value,str) else w.get_text()))
            control.set_tooltip_text(tr("Press Enter to apply"))
        box = self.row(name, control, hint)
        if self.values.get("navigation.mode") != "android" or self.page in self.expanded or self.search.get_text():
            box.set_tooltip_text(key + ("\n" + self.hints[key] if key in self.hints else ""))
        if key == "appearance.wallpaper":
            box.append(button("Browse…", self.choose_wallpaper))
        reset = button("↶", lambda: self.save(key))
        reset.set_tooltip_text(tr("Restore default"))
        box.append(reset)

    def heading(self, text):
        heading = Gtk.Label(label=text, xalign=0)
        heading.add_css_class("group-title")
        self.body.append(heading)

    def android_page(self, sections):
        visible = set()
        for title, keys in sections:
            keys = [key for key in keys if key in self.values]
            if title == "Colors" and self.values.get("appearance.palette_source") == "local":
                keys = [key for key in keys if key != "appearance.color_mode"]
            if not keys:
                continue
            self.heading(tr(title))
            for key in keys:
                self.editor(key, self.values[key])
            visible.update(keys)

        page = self.page
        def toggle():
            self.expanded.symmetric_difference_update({page})
            self.render()
        more = button("Hide extra settings" if page in self.expanded else "More settings", toggle)
        more.add_css_class("more")
        self.body.append(more)
        return visible

    def render(self):
        if self.initializing:
            return
        self.editors.clear()
        if self.pin_rows is not None:
            self.pin_rows = None
            self.search.set_property("placeholder-text", tr("Find a setting"))
        self.sequence += 1
        query = self.search.get_text().strip().lower()
        self.last_query = query
        self.start_page("search" if query else self.page)
        self.rows = None
        title = Gtk.Label(label=tr("Search results" if query else self.page), xalign=0)
        title.add_css_class("page-title")
        self.body.append(title)
        if not query and self.page == "Motion":
            self.motion_page()
            return
        if not query and self.page in SYSTEM:
            self.system(self.page)
            return
        if not query and self.page == "Keyboard & pointer":
            self.row("Hardware input", subtitle="Device options apply on reconnect in a direct session.")
        if not query and self.page=="Taskbar":
            self.row("Pinned applications", button("Manage", self.manage_pins))
            if "navigation.mode" in self.values:
                self.editor("navigation.mode", self.values["navigation.mode"])
        if not query and self.page == "Notifications & controls":
            mode = self.values.get("navigation.mode")
            keys = ANDROID_TILE_KEYS if mode == "android" else ("smart_dock.tiles",) if mode == "smart_dock" else ()
            for key in keys:
                if key in self.values:
                    self.editor(key, self.values[key])
        visible = set()
        if not query and self.values.get("navigation.mode") == "android" and self.page in ANDROID_PAGES:
            visible = self.android_page(ANDROID_PAGES[self.page])
            if self.page not in self.expanded:
                return
        groups = PAGES.get(self.page, ())
        last_section = None
        def section_order(item):
            root = item[0].split(".")[0]
            return groups.index(root) if root in groups else len(groups)

        for key, value in sorted(self.values.items(), key=section_order):
            if key in visible or not query and key in (*ANDROID_TILE_KEYS, "smart_dock.tiles"):
                continue
            if not query and self.page == "Taskbar" and key == "navigation.mode":
                continue
            if key == "navigation.visual_profile":
                continue
            section = key.rsplit(".", 1)[0]
            hint = self.hints.get(key, "")
            if "legacy" in hint.lower() and "unused" in hint.lower():
                continue
            if query:
                terms = [key, key.replace("_", " "), setting_name(key), SETTING_HINTS.get(key, hint)]
                if key in ("smart_dock.tiles", "android.tiles"):
                    terms.append("Quick settings tiles")
                terms.extend(ORDERED_CONTROLS.get(key, {}).values())
                terms.extend(CHOICES.get(key, ()))
                terms.extend(choice_name(choice, key) for choice in CHOICES.get(key, ()))
                if query not in " ".join([*terms, *(tr(v) for v in terms)]).lower():
                    continue
            elif section.split(".")[0] not in groups:
                continue
            if section != last_section:
                caption = " · ".join(tr(v.replace("_", " ").title()) for v in section.split("."))
                if caption != tr(self.page) or query or last_section:
                    self.heading(caption)
                last_section = section
            self.editor(key, value)
        if query:
            for page in SYSTEM:
                if query in page.lower() or query in tr(page).lower():
                    self.row(page,button("Open",lambda p=page:self.open_page(p)))

            if self.rows is None:
                self.row("No matches")

    def search_changed(self, entry):
        query = entry.get_text().strip().lower()
        if self.pin_rows is not None:
            found = False
            for name, row in self.pin_rows:
                row.set_visible(query in name)
                found |= row.get_visible()
            self.pin_empty.set_visible(not found)
        elif query != self.last_query:
            self.render()

    def back_from_pins(self, _keys, key, *_):
        if self.pin_rows is None or key not in (Gdk.KEY_Back, Gdk.KEY_Escape):
            return False
        if self.search.get_text():
            self.search.set_text("")
        else:
            self.open_page("Taskbar")
        return True

    def manage_pins(self):
        self.sequence += 1
        self.editors.clear()
        seq = self.sequence
        self.start_page("pins")
        self.rows = None
        bar = Gtk.Box(spacing=8, margin_bottom=14)
        back = Gtk.Button(icon_name="go-previous-symbolic", valign=Gtk.Align.CENTER)
        back.add_css_class("back")
        back.set_tooltip_text(tr("Taskbar"))
        back.connect("clicked", lambda _: self.open_page("Taskbar"))
        bar.append(back)
        title = Gtk.Label(label=tr("Pinned applications"), xalign=0, wrap=True)
        title.add_css_class("page-title")
        bar.append(title)
        self.body.append(bar)
        self.pin_rows = []
        self.pin_empty = Gtk.Label(label=tr("No matches"), visible=False)
        self.search.set_property("placeholder-text", tr("Find an app"))

        def show(apps):
            if self.sequence != seq:
                return
            theme = Gtk.IconTheme.get_for_display(self.window.get_display())
            def pin(control, want, identity):
                if not control.get_sensitive():
                    return True
                control.set_sensitive(False)
                def finish():
                    control.set_active(control.get_state())
                    control.set_sensitive(True)
                self.background(lambda: rpc("pin", app=identity, pinned=want), control.set_state, finish)
                return True
            # Start with current pins. Keep positions stable while toggling.
            for identity, name, pinned, icon_name in sorted(apps, key=lambda a: not a[2]):
                control = Toggle(active=pinned, valign=Gtk.Align.CENTER)
                control.connect("state-set", pin, identity)
                row = self.row(name, control, literal=True)
                if icon_name and "/" not in icon_name and theme.has_icon(icon_name):
                    icon = Gtk.Image.new_from_icon_name(icon_name)
                    icon.set_pixel_size(32)
                else:
                    icon = Gtk.Label(label=name[:1].upper())
                icon.add_css_class("app-art")
                row.prepend(icon)
                self.pin_rows.append((name.lower(), row))
            self.body.append(self.pin_empty)
            self.search_changed(self.search)
        self.background(lambda: rpc("apps", icons=True), show)

    def open_destination(self, destination):
        if destination in (*PAGES, *SYSTEM):
            self.open_page(destination)
        else:
            self.search.set_text(tr(destination))
            self.render()

    def open_page(self, page):
        row = self.sidebar.get_row_at_index((*PAGES, *SYSTEM).index(page))
        if self.sidebar.get_selected_row() != row:
            self.sidebar.select_row(row)  # row-selected renders the new page
            return
        self.select(self.sidebar, row)

    def system(self,page):
        seq = self.sequence
        def load(work, done):
            self.background(work, lambda result: done(result) if seq==self.sequence else None)
        def act(work):
            self.background(work,lambda _:self.render())
        def external(title, program):
            control=button("Open",lambda:subprocess.Popen([program]))
            control.set_sensitive(bool(shutil.which(program)))
            self.row(title,control)
        def choose(label, values, current, apply):
            if not values:
                self.row(label,subtitle="No devices available")
                return
            control = Gtk.DropDown.new_from_strings([name for name,_ in values])
            control.set_selected(next((i for i,(_,v) in enumerate(values) if v==current),0))
            self.row(label,control).append(button("Apply",lambda:act(partial(apply, values[control.get_selected()][1]))))
        if page == "Displays":
            def show(info):
                self.display_info = info
                self.row("Current output", subtitle=f"{info['width']} × {info['height']} · {info['refresh']/1000:g} Hz")
                if info["nested"]:
                    self.row("Nested session",subtitle="The host controls resolution and refresh rate. Resize the Materialand window to change its work area.")
                    return
                values=[(f"{w} × {h} · {r/1000:g} Hz",[w,h,r]) for w,h,r in info["modes"]]
                choose("Display mode",values,[info['width'],info['height'],info['refresh']],lambda mode:rpc("mode",mode=mode))
                if info.get("pending"):
                    self.row("Reverts automatically after 15 seconds",button("Keep mode",lambda:act(lambda:rpc("confirm"))))
            load(lambda:rpc("display"),show)
        elif page=="Sound":
            self.row("Audio devices",subtitle="Changes affect the host audio session.")
            def devices(kind, default):
                entries = json.loads(command("pactl", "-f", "json", "list", kind))
                names = [(d.get("description") or d["name"], d["name"]) for d in entries]
                return names, command("pactl", default) if names else ""

            def volume_control(volume):
                scale=Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL,0,100,1)
                scale.set_size_request(150,-1)
                scale.set_value(min(100,round(float(volume.split()[1])*100)))
                self.row("Volume",scale).append(button("Apply",lambda:act(partial(command,"wpctl","set-volume","@DEFAULT_AUDIO_SINK@",f"{int(scale.get_value())}%"))))

            load(lambda: devices("sinks", "get-default-sink"),
                 lambda result: choose("Output", *result, lambda name: command("pactl", "set-default-sink", name)))
            if shutil.which("wpctl"):
                load(lambda: command("wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"), volume_control)
            load(lambda: devices("sources", "get-default-source"),
                 lambda result: choose("Input", *result, lambda name: command("pactl", "set-default-source", name)))
            external("Profiles and per-app volume", "pavucontrol")
        elif page=="Network":
            self.row("NetworkManager",subtitle="Changes affect the host network.")
            load(lambda:command("nmcli","-t","-f","NAME","connection","show").splitlines(),
                 lambda names:[self.row(n,button("Connect",lambda n=n:act(lambda:command("nmcli","connection","up","id",n)))) for n in names])
            external("Add or edit a network","nm-connection-editor")
        elif page=="Bluetooth":
            self.row("Bluetooth devices",subtitle="Changes affect the host Bluetooth adapter.")
            external("Discover and pair devices","blueman-manager")
            def show_devices(lines):
                for line in lines:
                    fields=line.split(" ",2)
                    if len(fields)==3:
                        _,addr,name=fields
                        self.row(name,button("Connect",lambda a=addr:act(lambda:command("bluetoothctl","connect",a))))
            load(lambda:command("bluetoothctl","devices","Paired").splitlines(),show_devices)
        elif page=="Power":
            self.row("Power profile",subtitle="Applies to this PC.")
            def show_profiles(data):
                names, active=data
                choose("Profile",[(n,n) for n in names],active,lambda n:command("powerprofilesctl","set",n))
            def profiles():
                import re
                names=re.findall(r"^\s*\*?\s*(balanced|power-saver|performance):",command("powerprofilesctl","list"),re.M)
                return names,command("powerprofilesctl","get")
            load(profiles,show_profiles)
            def light(value):
                scale=Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL,2,100,1)
                scale.set_size_request(150,-1)
                scale.set_value(round(value*100))
                self.row("Brightness",scale).append(button("Apply",lambda:act(partial(rpc,"brightness",value=scale.get_value()/100))))
            load(lambda:rpc("brightness"),light)


if __name__ == "__main__":
    sys.exit(Settings().run(["materialand-settings", *sys.argv[1:]]))
