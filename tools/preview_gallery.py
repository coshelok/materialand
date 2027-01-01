"""Index the native Full HD fixtures for local review. Never starts the shell."""
from html import escape
from pathlib import Path
import struct

OUTPUT = Path("target/visual-audit")
SCENES = (
    "home", "apps", "search", "empty", "shade", "notices", "empty-shade",
    "audio", "brightness", "colors", "calendar", "recents", "no-recents",
    "choose", "split", "power", "power-nested", "power-confirm",
    "shape-circle", "shape-squircle", "shape-rounded_square",
)
SEQUENCES = {"workspace": 7, "dock": 14, "menu": 9, "swipe": 12, "theme": 18}
CLIPS = ("android-motion", "tablet-window-lifecycle", "tablet-window-modes")
HEAD = """<!doctype html>
<html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Materialand • Full HD review</title>
<style>
:root {color-scheme:light dark; font: 1rem/1.45 system-ui,sans-serif}
body {max-width: 1680px; margin: auto; padding: 2vw}
h1 {margin-bottom: 0; font-size:clamp(2rem,4vw,4rem); letter-spacing:-.04em}
summary {font-size:1.35rem; padding:1rem 0; cursor:pointer}
details {border-top:1px solid GrayText}
section {display:grid; grid-template-columns:repeat(auto-fit,minmax(min(100%,520px),1fr)); gap:1rem}
img,video {display:block; width:100%; height:auto; border-radius:10px}
h3 {font-weight:550; margin-bottom:.45rem}
a:focus-visible {outline:3px solid Highlight; outline-offset:3px}
section a {display:block}
</style>
<h1>Materialand</h1>
<p>1920 × 1080 · Native shell fixtures · Light and dark<br>
Synthetic scenes and sample clients. Video timing follows the export clock.
Open a frame for the original resolution.</p>
"""


def image(file):
    with (OUTPUT / file).open("rb") as stream:
        header = stream.read(24)
    if header[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II", header[16:]) != (1920, 1080):
        raise ValueError(f"Regenerate Full HD preview {file}")
    return (f'<a href="{file}"><img width="1920" height="1080" loading="lazy" '
            f'src="{file}" alt="{escape(file)}"></a>')


def pair(label, template):
    frames = "".join(image(template.format(mode)) for mode in ("light", "dark"))
    return f"<h3>{escape(label)}</h3><section>{frames}</section>"


def gallery():
    yield HEAD
    for clip in CLIPS:
        video = OUTPUT / f"{clip}.mp4"
        if video.stat().st_size < 1000:
            raise ValueError(f"Incomplete clip {video}")
        yield f'<details><summary>{clip}</summary>'
        yield f'<video controls preload="none" src="{video.name}"></video>'
        if (csv := video.with_suffix(".csv")).is_file():
            yield f'<a href="{csv.name}">Trajectory CSV</a>'
        yield "</details>"
    yield '<details open><summary>Shell scenes</summary>'
    for scene in SCENES:
        yield pair(scene, f"android-{scene}-{{}}.png")
    for scene in ("windows", "switcher"):
        yield pair(scene, f"{scene}-{{}}-full.png")
    yield "</details>"
    for scene, count in SEQUENCES.items():
        yield f"<details><summary>{scene.capitalize()} · {count} frames per theme</summary>"
        for i in range(count):
            yield pair(f"{scene} {i:02}", f"android-{scene}-{i:02}-{{}}.png")
        yield "</details>"
    yield "</html>"


if __name__ == "__main__":
    page = OUTPUT / "index.html"
    page.write_text("\n".join(gallery()), encoding="utf-8")
    print(page.resolve())
