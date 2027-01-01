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
from gi.repository import Gdk, Gio, GLib, Gtk, PangoCairo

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


def tr(label):
    app = Gio.Application.get_default()
    return RU.get(label, label) if getattr(app, "russian", False) else label


def setting_name(key):
    return SETTING_NAMES.get(key, key.split(".")[-1].replace("_", " ").capitalize())


def choice_name(choice):
    return tr(CHOICE_NAMES.get(choice, choice.replace("_", " ").capitalize()))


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


class Settings(Gtk.Application):
    def __init__(self):
        super().__init__(application_id="org.materialand.Settings", flags=Gio.ApplicationFlags.HANDLES_COMMAND_LINE)
        self.values = {}
        self.hints = {}
        self.page = "Appearance"
        self.sequence = 0
        self.palette = None
        self.russian = False
        self.symbols = load_ui_fonts()
        self.page_labels = {}
        self.rows = None
        self.last_page = None
        self.polling = False
        self.advanced_motion = False
        self.display_info = None

    def do_command_line(self, invocation):
        args = invocation.get_arguments()
        # Presenting the first window can select the first sidebar row.
        # Keep the requested page independent of those selection callbacks.
        destination = args[1] if len(args) > 1 else "Appearance"
        self.activate()
        if destination in (*PAGES, *SYSTEM):
            self.open_page(destination)
        else:
            self.open_page("Appearance")
            self.search.set_text(destination)
            self.render()
        return 0

    def do_activate(self):
        if self.props.active_window:
            self.props.active_window.present()
            return
        self.window = Gtk.ApplicationWindow(application=self, title="Materialand Settings")
        self.window.set_default_size(1120, 780)
        root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        header = Gtk.HeaderBar()
        self.app_title = Gtk.Label(label="Settings")
        self.app_title.add_css_class("app-title")
        header.pack_start(self.app_title)
        self.search = Gtk.SearchEntry(placeholder_text="Find a setting", width_chars=32)
        self.search.connect("search-changed", lambda *_: self.render())
        header.set_title_widget(self.search)
        self.window.set_titlebar(header)
        main = Gtk.Box(spacing=16, vexpand=True)
        root.append(main)
        self.sidebar = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE, width_request=340)
        self.sidebar.add_css_class("sidebar")
        for page in (*PAGES, *SYSTEM):
            glyph, fallback, tone = PAGE_ICONS[page]
            item = Gtk.Box(spacing=16)
            if self.symbols:
                icon = Gtk.Label(label=glyph)
                icon.add_css_class("symbol")
            else:
                icon = Gtk.Image.new_from_icon_name(fallback)
                icon.set_pixel_size(22)
            icon.add_css_class("nav-icon")
            icon.add_css_class(tone)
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
        self.message = Gtk.Label(xalign=0, wrap=True, margin_start=20, visible=False)
        self.message.connect("notify::label", lambda label, _: label.set_visible(bool(label.get_text())))
        root.append(self.message)
        self.sidebar.connect("row-selected", self.select)
        self.window.set_child(root)
        self.provider = Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), self.provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        self.refresh()
        self.window.present()
        GLib.timeout_add_seconds(2, self.poll_session)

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

    def background(self, work, success, finished=None):
        def done(future):
            def deliver():
                try:
                    success(future.result())
                except Exception as exc:
                    self.message.set_text(str(exc))
                finally:
                    if finished:
                        finished()
                return False
            GLib.idle_add(deliver)
        workers.submit(work).add_done_callback(done)

    def refresh(self):
        def loaded(document):
            self.values = dict(flatten(tomllib.loads(document)))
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
        self.background(lambda: rpc("get"), loaded)
        self.background(lambda: rpc("palette"), self.apply_colors)

    def apply_colors(self, colors):
        if self.palette == colors:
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
        css = UI_CSS % dict(colors, family=family, size=round(18 * colors["scale"]))
        self.provider.load_from_data(css.encode())
        if self.russian != colors["ru"]:
            self.russian = colors["ru"]
            self.app_title.set_text(tr("Settings"))
            self.window.set_title(tr("Settings"))
            self.search.set_property("placeholder-text", tr("Find a setting"))
            for page, label in self.page_labels.items():
                label.set_text(tr(page))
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

    def row(self, title, widget=None, subtitle=None):
        if self.rows is None or self.body.get_last_child() != self.rows:
            self.rows = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
            self.body.append(self.rows)
        box = Gtk.Box(spacing=12)
        box.add_css_class("setting-row")
        labels = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True, valign=Gtk.Align.CENTER)
        name = Gtk.Label(label=tr(title), xalign=0, wrap=True)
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
        self.rows.append(box)
        return box

    def save(self, key, raw=None):
        self.window.set_sensitive(False)
        def update():
            return rpc("reset", key=key) if raw is None else rpc("set", key=key, value=raw)
        def saved(_):
            self.message.set_text(tr("Saved"))
        def finish():
            self.window.set_sensitive(True)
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
                grip.set_tooltip_text("Drag to move " + labels[item])
                grip.set_cursor_from_name("grab")
                source = Gtk.DragSource(actions=Gdk.DragAction.MOVE)
                source.set_content(Gdk.ContentProvider.new_for_value(key + "/" + item))
                grip.add_controller(source)
                row.prepend(grip)
                target = Gtk.DropTarget.new(str, Gdk.DragAction.MOVE)
                target.connect("drop", drop, i)
                row.add_controller(target)
                for step, arrow, direction in [(-1, "↑", "up"), (1, "↓", "down")]:
                    control = button(arrow, partial(move, i, step))
                    control.set_tooltip_text(f"Move {labels[item]} {direction}")
                    control.set_sensitive(0 <= i + step < len(visible))
                    row.append(control)
            switch = Gtk.Switch(active=active, valign=Gtk.Align.CENTER)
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
        # The marker at 85% leaves room for spring overshoot. The native
        # compositor supplies positions, including any manual coefficients.
        tracks = []
        panel = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        panel.add_css_class("setting-row")
        for name in ("Press", "Panel", "Effect"):
            line = Gtk.Box(spacing=10)
            line.append(Gtk.Label(label=tr(name), width_chars=8, xalign=0))
            track = Gtk.ProgressBar(hexpand=True, valign=Gtk.Align.CENTER)
            line.append(track)
            tracks.append(track)
            panel.append(line)
        self.body.append(panel)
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
                for track, value in zip(tracks, samples[frame]):
                    track.set_fraction(min(1., max(0., 0.85 * value)))
                if frame == len(samples) - 1:
                    callback = None
                    return False
                return True
            callback = panel.add_tick_callback(tick)

        def preview():
            selected = CHOICES["motion.preset"][preset.get_selected()]
            self.background(lambda: rpc("motion-preview", preset=selected), play)
        panel.append(button("Preview movement", preview))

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
        if (key.startswith("motion.") and key.endswith("speed")) or key in ("motion.bounce", "fonts.scale"):
            lower, upper = {"motion.bounce": (0., 1.5), "fonts.scale": (0.85, 1.25)}.get(key, (0.5, 2.))
            control = Gtk.SpinButton.new_with_range(lower, upper, 0.05)
            control.set_digits(2)
            control.set_value(value)
            box = self.row(name, control, self.setting_hint(key))
            box.append(button("Apply", lambda: self.save(key, str(round(control.get_value(), 2)))))
            box.append(button("↶", lambda: self.save(key)))
            return
        if key in CHOICES:
            choices = CHOICES[key]
            control = Gtk.DropDown.new_from_strings([choice_name(choice) for choice in choices])
            control.set_selected(next((i for i,s in enumerate(choices) if s.lower()==str(value).lower()), 0))
            control.connect("notify::selected", lambda w,*_: self.save(key,json.dumps(choices[w.get_selected()])))
        elif isinstance(value, bool):
            control = Gtk.Switch(active=value, valign=Gtk.Align.CENTER)
            control.connect("state-set", lambda _w, state: self.save(key,json.dumps(state)) or True)
        else:
            control = Gtk.Entry(width_chars=18, max_width_chars=28, valign=Gtk.Align.CENTER)
            control.set_text(value if isinstance(value,str) else json.dumps(value))
            control.connect("activate",lambda w: self.save(key,json.dumps(w.get_text()) if isinstance(value,str) else w.get_text()))
            control.set_tooltip_text(tr("Press Enter to apply"))
        box = self.row(name, control, self.setting_hint(key))
        box.set_tooltip_text(key + ("\n" + self.hints[key] if key in self.hints else ""))
        if key == "appearance.wallpaper":
            box.append(button("Browse…", self.choose_wallpaper))
        reset = button("↶", lambda: self.save(key))
        reset.set_tooltip_text(tr("Restore default"))
        box.append(reset)

    def render(self):
        self.sequence += 1
        query = self.search.get_text().strip().lower()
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
        groups = PAGES.get(self.page, ())
        last_section = None
        def section_order(item):
            root = item[0].split(".")[0]
            return groups.index(root) if root in groups else len(groups)

        for key, value in sorted(self.values.items(), key=section_order):
            if not query and key in (*ANDROID_TILE_KEYS, "smart_dock.tiles"):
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
                terms = [key.replace("_", " "), setting_name(key), SETTING_HINTS.get(key, hint)]
                terms.extend(ORDERED_CONTROLS.get(key, {}).values())
                terms.extend(choice_name(choice) for choice in CHOICES.get(key, ()))
                if query not in " ".join([*terms, *(tr(v) for v in terms)]).lower():
                    continue
            elif section.split(".")[0] not in groups:
                continue
            if section != last_section:
                caption = " · ".join(tr(v.replace("_", " ").title()) for v in section.split("."))
                if caption != tr(self.page) or query or last_section:
                    heading = Gtk.Label(label=caption, xalign=0)
                    heading.add_css_class("group-title")
                    self.body.append(heading)
                last_section = section
            self.editor(key, value)
        if query:
            for page in SYSTEM:
                if query in page.lower() or query in tr(page).lower():
                    self.row(page,button("Open",lambda p=page:self.open_page(p)))

            if self.rows is None:
                self.row("No matches")

    def manage_pins(self):
        def show(apps):
            window=Gtk.Window(title=tr("Pinned applications"),transient_for=self.window,modal=True,default_width=440,default_height=520)
            items=Gtk.Box(orientation=Gtk.Orientation.VERTICAL,spacing=6,margin_start=12,margin_end=12)
            def pin(control, want, identity):
                if not control.get_sensitive():
                    return True
                control.set_sensitive(False)
                def finish():
                    control.set_active(control.get_state())
                    control.set_sensitive(True)
                self.background(lambda: rpc("pin", app=identity, pinned=want), control.set_state, finish)
                return True
            for identity,name,pinned in apps:
                row=Gtk.Box(spacing=12)
                row.append(Gtk.Label(label=name,xalign=0,hexpand=True))
                control=Gtk.Switch(active=pinned,valign=Gtk.Align.CENTER)
                control.connect("state-set",pin,identity)
                row.append(control)
                items.append(row)
            window.set_child(Gtk.ScrolledWindow(child=items))
            window.present()
        self.background(lambda:rpc("apps"),show)

    def open_page(self,page):
        self.page=page
        self.sidebar.select_row(self.sidebar.get_row_at_index((*PAGES, *SYSTEM).index(page)))
        self.search.set_text("")
        self.render()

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
