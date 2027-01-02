"""Run a staged Materialand and real GTK clients on a private Xvfb screen.

Only the host uses X11. Client connections and input delivery inside
Materialand use Wayland. Never connects to the caller's X or Wayland seat.
"""
import contextlib
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time

WIDTH, HEIGHT = 1920, 1080
BLUE, RED = (48, 118, 184), (211, 104, 75)
ALT, TAB, LOGO, LEFT, UP, ENTER, ESCAPE = 64, 23, 133, 113, 111, 36, 9


def gtk_client(label):
    import gi
    gi.require_version("Gtk", "3.0")
    from gi.repository import Gtk

    color = BLUE if label == "Ocean" else RED

    def draw(_area, ctx):
        ctx.set_source_rgb(*(v / 255 for v in color))
        ctx.paint()
        return True

    window = Gtk.Window(title=label)
    window.set_decorated(False)
    window.set_default_size(720, 440)
    area = Gtk.DrawingArea()
    area.connect("draw", draw)
    window.add(area)
    window.connect("destroy", Gtk.main_quit)
    window.show_all()
    Gtk.main()


def wait_for(description, probe, *processes, timeout=16):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        for process in processes:
            if process.poll() is not None:
                raise RuntimeError(f"{description} — PID {process.pid} exited {process.returncode}")
        value = probe()
        if value:
            print(f"PASS  {description}", flush=True)
            return value
        time.sleep(0.06)
    raise TimeoutError(description)


@contextlib.contextmanager
def child(*args, **kwargs):
    process = subprocess.Popen(args, **kwargs)
    try:
        yield process
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=4)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=4)


def session_env(home):
    env = {k: os.environ[k] for k in ("PATH", "LANG", "LD_LIBRARY_PATH") if k in os.environ}
    env.update(HOME=str(home), LIBGL_ALWAYS_SOFTWARE="1", GDK_BACKEND="wayland",
               GSK_RENDERER="cairo", GSETTINGS_BACKEND="memory", NO_AT_BRIDGE="1",
               GTK_A11Y="none", PYTHONUNBUFFERED="1", RUST_BACKTRACE="1")
    for key in ("XDG_RUNTIME_DIR", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME"):
        path = home / key
        path.mkdir(mode=0o700)
        env[key] = str(path)
    config = Path(env["XDG_CONFIG_HOME"]) / "materialand" / "config.toml"
    config.parent.mkdir()
    config.write_text('schema_version = 3\n[appearance]\nreduce_motion = true\npalette_source = "local"\n')
    return env


class Screen:
    def __init__(self, display, compositor, output):
        self.display, self.compositor, self.output = display, compositor, output
        self.root = display.screen().root
        self.last = []

    def window(self):
        for window in self.root.query_tree().children:
            info = window.get_geometry()
            if (info.width, info.height) == (WIDTH, HEIGHT) and window.get_wm_name() == "MateriaLand":
                return window
        return None

    def sample(self, x, y):
        from Xlib import X
        data = self.root.get_image(x, y, 1, 1, X.ZPixmap, 0xFFFFFFFF).data
        return tuple(data[2::-1])

    def check(self, description, *expectations, processes=()):
        def matches():
            self.last = [(x, y, self.sample(x, y)) for x, y, _ in expectations]
            return all(max(abs(a - b) for a, b in zip(color, want)) <= 6
                       for (_, _, color), (_, _, want) in zip(self.last, expectations))
        try:
            wait_for(description, matches, self.compositor, *processes)
        except Exception:
            print("Sampled", self.last, "expected", expectations, flush=True)
            raise

    def save(self, name):
        from PIL import Image
        from Xlib import X
        raw = self.root.get_image(0, 0, WIDTH, HEIGHT, X.ZPixmap, 0xFFFFFFFF)
        Image.frombytes("RGB", (WIDTH, HEIGHT), raw.data, "raw", "BGRX").save(self.output / (name + ".png"))

    def key(self, code, pressed):
        from Xlib import X
        from Xlib.ext import xtest
        xtest.fake_input(self.display, X.KeyPress if pressed else X.KeyRelease, code)
        self.display.sync()

    def chord(self, *codes):
        for code in codes:
            self.key(code, True)
        for code in reversed(codes):
            self.key(code, False)

    def pointer(self, x, y, end=None):
        from Xlib import X
        from Xlib.ext import xtest
        xtest.fake_input(self.display, X.MotionNotify, x=x, y=y)
        xtest.fake_input(self.display, X.ButtonPress, 1)
        if end is not None:
            for i in range(1, 5):
                xtest.fake_input(self.display, X.MotionNotify, x=x + (end[0] - x) * i // 4,
                                 y=y + (end[1] - y) * i // 4)
        xtest.fake_input(self.display, X.ButtonRelease, 1)
        self.display.sync()


def request(path, op, **args):
    with socket.socket(socket.AF_UNIX) as stream:
        stream.settimeout(8)
        stream.connect(str(path))
        stream.sendall(json.dumps(dict(op=op, **args)).encode() + b"\n")
        with stream.makefile("rb") as reader:
            return json.load(reader)["result"]


def run(binary, output):
    from Xlib import X, display, protocol

    output.mkdir(exist_ok=True, parents=True)
    with contextlib.ExitStack() as stack:
        home = Path(stack.enter_context(tempfile.TemporaryDirectory(prefix="ml-nested-")))
        env = session_env(home)
        spawn = lambda *a, **kw: stack.enter_context(child(*a, **kw))
        server = spawn("Xvfb", "-displayfd", "1", "-nolisten", "tcp", "-screen", "0",
                       f"{WIDTH}x{HEIGHT}x24", env=env, stdout=subprocess.PIPE)
        number = int(server.stdout.readline())
        host = f":{number}"
        connection = display.Display(host)
        stack.callback(connection.close)
        compositor = spawn(binary, "--nested", env=dict(env, DISPLAY=host, EGL_PLATFORM="x11"))
        screen = Screen(connection, compositor, output)
        window = wait_for("private X11 host window", screen.window, compositor, server)
        window.set_input_focus(X.RevertToParent, X.CurrentTime)
        connection.sync()
        assert connection.get_input_focus().focus.id == window.id
        wayland = f"materialand-{compositor.pid}"
        sock = Path(env["XDG_RUNTIME_DIR"]) / (wayland + ".settings")
        wait_for("private compositor settings socket", sock.is_socket, compositor)
        app_env = dict(env, WAYLAND_DISPLAY=wayland, MATERIALAND_SETTINGS_SOCKET=str(sock))
        try:
            palette = request(sock, "palette")
            assert not palette["dark"], palette
            wait_for("Home wallpaper", lambda: min(screen.sample(930, 110)) > 12, compositor)
            screen.save("01-home")
            blue = spawn(sys.executable, __file__, "--client", "Ocean", env=app_env)
            screen.check("first Wayland client fills work area", (360, 500, BLUE), (1560, 500, BLUE), processes=(blue,))
            red = spawn(sys.executable, __file__, "--client", "Canyon", env=app_env)
            clients = (blue, red)
            screen.check("second Wayland client takes focus", (360, 500, RED), (1560, 500, RED), processes=clients)
            screen.key(ALT, True)
            screen.chord(TAB)
            screen.check("live Alt+Tab thumbnails", (833, 537, RED), (1087, 537, BLUE), processes=clients)
            screen.save("02-switcher")
            screen.key(ALT, False)
            screen.check("Alt release restores first client", (360, 500, BLUE), (1560, 500, BLUE), processes=clients)
            screen.chord(LOGO, LEFT)
            # Full HD Recents now lays out both live previews side by side.
            # The left sample remains blue even though the chooser has opened.
            screen.check("split choice shows both live previews", (360, 500, BLUE), (1560, 500, RED), processes=clients)
            wait_for("split choice opened", lambda: all(
                screen.sample(x, 200) not in (BLUE, RED) for x in (360, 1560)
            ), compositor, *clients)
            screen.save("03-choose")
            screen.chord(ENTER)
            screen.check("side by side", (360, 500, BLUE), (1560, 500, RED), processes=clients)
            screen.save("04-pair")
            screen.pointer(960, 525, (1170, 525))
            screen.check("dragging divider resizes both clients", (1080, 500, BLUE), (1250, 500, RED), processes=clients)
            screen.chord(LOGO, LEFT)
            screen.chord(LOGO, UP)
            screen.check("focus left then expand", (360, 500, BLUE), (1560, 500, BLUE), processes=clients)
            screen.pointer(1783, 1032)
            wait_for("Home hides both tasks", lambda: screen.sample(360, 500) not in (BLUE, RED), compositor)
            screen.chord(ALT, TAB)
            screen.check("Alt+Tab from Home restores the latest task", (360, 500, BLUE), (1560, 500, BLUE), processes=clients)
        except Exception:
            screen.save("failure")
            raise
        event = protocol.event.ClientMessage(window=window, client_type=connection.intern_atom("WM_PROTOCOLS"),
                                             data=(32, [connection.intern_atom("WM_DELETE_WINDOW"), X.CurrentTime, 0, 0, 0]))
        window.send_event(event, event_mask=0)
        connection.flush()
        assert compositor.wait(timeout=10) == 0
        print("PASS  host window closed cleanly", flush=True)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--client":
        gtk_client(sys.argv[2])
    elif len(sys.argv) == 3:
        run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
    else:
        sys.exit("usage: python3 packaging/test_nested.py STAGED_BINARY OUTPUT_DIRECTORY")
