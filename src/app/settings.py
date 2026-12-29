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

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, Gio, GLib, Gtk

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
    "appearance.palette_source": ["system", "local"],
    "appearance.color_mode": ["auto", "light", "dark"],
    "appearance.theme": ["dark", "light"],
    "appearance.variant": ["Tonal spot", "Vibrant", "Expressive", "Content", "Fidelity", "Rainbow", "Fruit salad", "Neutral", "Monochrome"],
    "navigation.mode": ["android", "smart_dock", "tablet", "desktop"],
    "android.clock": ["digital", "analog"],
    "android.navigation": ["buttons", "gestures"],
    "android.wallpaper": ["horizon", "bloom", "tonal"],
    "android.language": ["auto", "en", "ru"],
    "navigation.visual_profile": ["custom", "pixel_tablet_2025"],
}
SETTING_NAMES = {
    "android.navigation": "System navigation",
    "android.clock": "Home clock", "android.wallpaper": "Home wallpaper",
    "android.language": "Shell language",
    "android.show_timer": "Home focus timer", "android.show_player": "Home media controls",
    "navigation.mode": "Desktop layout", "appearance.color_mode": "Color mode", "appearance.palette_source": "Color source",
    "smart_dock.tiles": "Quick settings tiles",
    "appearance.theme": "Local color mode", "appearance.seed": "Local seed color",
    "appearance.variant": "Local palette variant", "smart_dock.tray": "System tray order",
}
SETTING_HINTS = {
    "appearance.palette_source": "Use the system palette or generate colors from a local seed.",
    "appearance.color_mode": "Follow the system or choose a light or dark palette.",
    "appearance.theme": "Used for local colors or when the system palette is unavailable.",
    "appearance.variant": "Choose how the seed color shapes the local palette.",
    "appearance.seed": "Enter a hex color such as #6750A4 or leave empty to sample the wallpaper.",
    "appearance.reduce_motion": "Skip transitions and spring effects.",
}
ORDERED_CONTROLS = {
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


def setting_name(key):
    return SETTING_NAMES.get(key, key.split(".")[-1].replace("_", " ").capitalize())


def choice_name(choice):
    return CHOICE_NAMES.get(choice, choice.capitalize())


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
    widget = Gtk.Button(label=label, valign=Gtk.Align.CENTER)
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
        self.polling = False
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
        self.window.set_default_size(940, 680)
        root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        header = Gtk.HeaderBar()
        self.search = Gtk.SearchEntry(placeholder_text="Find a setting")
        self.search.connect("search-changed", lambda *_: self.render())
        header.set_title_widget(self.search)
        self.window.set_titlebar(header)
        main = Gtk.Box(spacing=16, vexpand=True)
        root.append(main)
        sidebar = Gtk.ListBox(selection_mode=Gtk.SelectionMode.SINGLE)
        self.sidebar = sidebar
        sidebar.add_css_class("navigation-sidebar")
        for page in (*PAGES, *SYSTEM):
            sidebar.append(Gtk.Label(label=page, xalign=0, margin_top=8, margin_bottom=8, margin_start=12, margin_end=12))
        side = Gtk.ScrolledWindow(child=sidebar, min_content_width=222)
        side.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        main.append(side)
        self.body = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, margin_top=18, margin_bottom=18, margin_end=18)
        content = self.body
        if Adw is not None:
            content = Adw.Clamp(child=self.body, maximum_size=960, tightening_threshold=700)
        main.append(Gtk.ScrolledWindow(child=content, hexpand=True, vexpand=True))
        self.message = Gtk.Label(xalign=0, wrap=True, margin_start=16, margin_bottom=4)
        root.append(self.message)
        sidebar.connect("row-selected", self.select)
        self.window.set_child(root)
        self.window.present()
        self.provider=Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), self.provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        self.refresh()
        GLib.timeout_add_seconds(2, self.poll_session)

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
        css = """window, headerbar { background: %(background)s; color: %(on_surface)s; }
        .navigation-sidebar { background: %(sidebar)s; padding: 8px; }
        .navigation-sidebar row:selected, switch:checked { background: %(accent)s; color: %(on_accent)s; }
        .setting-row { background: %(card)s; border-radius: 12px; padding: 10px 14px; }
        button, entry, dropdown { border-radius: 10px; }""" % colors
        self.provider.load_from_data(css.encode())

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
            self.page = row.get_child().get_text()
            self.search.set_text("")
            self.render()

    def row(self, title, widget=None, subtitle=None):
        box = Gtk.Box(spacing=10, margin_top=3, margin_bottom=3)
        box.add_css_class("setting-row")
        labels = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True, valign=Gtk.Align.CENTER)
        labels.append(Gtk.Label(label=title, xalign=0, wrap=True))
        if subtitle:
            detail = Gtk.Label(label=subtitle, xalign=0, wrap=True)
            detail.add_css_class("dim-label")
            labels.append(detail)
        box.append(labels)
        if widget:
            box.append(widget)
        self.body.append(box)
        return box

    def save(self, key, raw=None):
        self.window.set_sensitive(False)
        def update():
            return rpc("reset", key=key) if raw is None else rpc("set", key=key, value=raw)
        def saved(_):
            self.message.set_text("Saved")
            self.refresh()
        self.background(update, saved, lambda: self.window.set_sensitive(True))

    def ordered_controls(self, key, visible):
        labels = ORDERED_CONTROLS[key]
        hint = "Smart Dock · Use the arrows to reorder visible items. New items appear last."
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

        for i, item in enumerate(visible + [v for v in labels if v not in visible]):
            active = i < len(visible)
            row = self.row(labels[item])
            if active:
                for step, arrow, direction in [(-1, "↑", "up"), (1, "↓", "down")]:
                    control = button(arrow, partial(move, i, step))
                    control.set_tooltip_text(f"Move {labels[item]} {direction}")
                    control.set_sensitive(0 <= i + step < len(visible))
                    row.append(control)
            switch = Gtk.Switch(active=active, valign=Gtk.Align.CENTER)
            if active and key == "smart_dock.tiles" and len(visible) == 1:
                switch.set_sensitive(False)
                switch.set_tooltip_text("Keep at least one tile visible")
            switch.connect("state-set", toggle, item)
            row.append(switch)

    def editor(self, key, value):
        if key in ORDERED_CONTROLS:
            self.ordered_controls(key, value)
            return
        name = setting_name(key)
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
            control.set_tooltip_text("Press Enter to apply")
        box = self.row(name, control, SETTING_HINTS.get(key, self.hints.get(key)))
        box.set_tooltip_text(key)
        reset = button("↶", lambda: self.save(key))
        reset.set_tooltip_text("Restore default")
        box.append(reset)

    def render(self):
        self.sequence += 1
        while self.body.get_first_child():
            self.body.remove(self.body.get_first_child())
        query = self.search.get_text().strip().lower()
        title = Gtk.Label(label="Search results" if query else self.page, xalign=0)
        title.add_css_class("title-1")
        self.body.append(title)
        if not query and self.page in SYSTEM:
            self.system(self.page)
            return
        if not query and self.page == "Appearance":
            self.row("Material colors", subtitle="Changes apply immediately to the desktop and Settings.")
        if not query and self.page == "Keyboard & pointer":
            self.row("Hardware input", subtitle="Device options apply on reconnect in a direct session.")
        if not query and self.page=="Taskbar":
            self.row("Pinned applications", button("Manage", self.manage_pins))
            if "navigation.mode" in self.values:
                self.editor("navigation.mode", self.values["navigation.mode"])
        if not query and self.page == "Notifications & controls" and "smart_dock.tiles" in self.values:
            self.editor("smart_dock.tiles", self.values["smart_dock.tiles"])
        groups = PAGES.get(self.page, ())
        last_section = None
        def section_order(item):
            root = item[0].split(".")[0]
            return groups.index(root) if root in groups else len(groups)

        for key, value in sorted(self.values.items(), key=section_order):
            if not query and key == "smart_dock.tiles":
                continue
            if not query and self.page == "Taskbar" and key == "navigation.mode":
                continue
            if not query and self.values.get("navigation.mode") == "smart_dock" and key in {
                "dock.height", "dock.icon_size", "dock.glyph_size", "dock.margin",
                "dock.padding", "dock.gap", "statusbar.height", "statusbar.padding",
            }:
                continue
            section = key.rsplit(".", 1)[0]
            hint = self.hints.get(key, "")
            if "legacy" in hint.lower() and "unused" in hint.lower():
                continue
            if query:
                terms = [key.replace("_", " "), setting_name(key), SETTING_HINTS.get(key, hint)]
                terms.extend(ORDERED_CONTROLS.get(key, {}).values())
                terms.extend(choice_name(choice) for choice in CHOICES.get(key, ()))
                if query not in " ".join(terms).lower():
                    continue
            elif section.split(".")[0] not in groups:
                continue
            if section != last_section:
                heading = Gtk.Label(label=section.replace("_", " ").replace(".", " · ").title(), xalign=0, margin_top=12)
                heading.add_css_class("heading")
                self.body.append(heading)
                last_section = section
            self.editor(key, value)
        if query:
            for page in SYSTEM:
                if query in page.lower():
                    self.row(page,button("Open",lambda p=page:self.open_page(p)))

    def manage_pins(self):
        def show(apps):
            window=Gtk.Window(title="Pinned applications",transient_for=self.window,modal=True,default_width=440,default_height=520)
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
