"""Generate fixed, offline font assets from the pinned upstream variable fonts.

Usage and sources are in assets/fonts/README.md. Only this regeneration
tool needs libharfbuzz-subset. Neither cargo nor the compositor runs it.
"""
import ctypes as c
from hashlib import sha256
from pathlib import Path
import sys


SOURCES = {
    'GoogleSans.ttf': 'd0a87d835a944b8b40d0e82a5651bb59ab97b936a2aeed5946eb57e7b2a3a90a',
    'GoogleSansFlex.ttf': 'a9ac770798857d5e8ac593ced42b22e40a7c08cec98319f92b0eccc2783a77ba',
    'MaterialSymbolsRounded.ttf': '7e74e36533ccee12c2b81e75bfcf3ccf123d3bb7e7e46d65d94445f23db0c97c',
    'symbols.codepoints': 'a7404d9e5a1b63f496cf05ace45d386075886b5a7f123fba9f29527cb6006fde',
}


def harfbuzz():
    lib = c.CDLL("libharfbuzz-subset.so.0")
    ptr, uint = c.c_void_p, c.c_uint
    for name, result, *args in [
        ("blob_create_from_file_or_fail", ptr, c.c_char_p),
        ("face_create", ptr, ptr, uint),
        ("subset_input_create_or_fail", ptr),
        ("subset_input_set_flags", None, ptr, uint),
        ("subset_input_unicode_set", ptr, ptr),
        ("set_add_range", None, ptr, uint, uint),
        ("subset_input_pin_axis_location", c.c_int, ptr, ptr, uint, c.c_float),
        ("subset_or_fail", ptr, ptr, ptr),
        ("face_reference_blob", ptr, ptr),
        ("blob_get_data", ptr, ptr, c.POINTER(uint)),
        ("face_destroy", None, ptr),
        ("blob_destroy", None, ptr),
        ("subset_input_destroy", None, ptr),
    ]:
        fn = getattr(lib, "hb_" + name)
        fn.restype = result
        fn.argtypes = args
    return lib


def instance(source, dest, ranges, **settings):
    hb = harfbuzz()
    original = hb.hb_blob_create_from_file_or_fail(bytes(source))
    params = hb.hb_subset_input_create_or_fail()
    if not original or not params:
        raise RuntimeError(f"Cannot read {source}")
    face = hb.hb_face_create(original, 0)
    hb.hb_subset_input_set_flags(params, 1)  # No bytecode hinting in fontdue.
    keep = hb.hb_subset_input_unicode_set(params)
    for first, last in ranges:
        hb.hb_set_add_range(keep, first, last)
    for axis, value in settings.items():
        tag = int.from_bytes(axis.encode("ascii"), "big")
        if not hb.hb_subset_input_pin_axis_location(params, face, tag, value):
            raise ValueError(f"{source} has no axis {axis} at {value}")
    subset = hb.hb_subset_or_fail(face, params)
    if not subset:
        raise ValueError(f"Could not build {dest}")
    blob = hb.hb_face_reference_blob(subset)
    size = c.c_uint()
    data = hb.hb_blob_get_data(blob, c.byref(size))
    if not data or not size.value:
        raise ValueError(f"Empty {dest}")
    dest.write_bytes(c.string_at(data, size.value))
    print(f"{dest.name}  {size.value:,} bytes")
    hb.hb_blob_destroy(blob)
    hb.hb_face_destroy(subset)
    hb.hb_face_destroy(face)
    hb.hb_blob_destroy(original)
    hb.hb_subset_input_destroy(params)


def generate(src, dst):
    for name, digest in SOURCES.items():
        if sha256((src / name).read_bytes()).hexdigest() != digest:
            raise ValueError(f"Unexpected revision of {name}")
    dst.mkdir(parents=True, exist_ok=True)
    # Keep Latin, Greek, Cyrillic, Armenian, punctuation and common symbols.
    ui = [(0x20, 0x58F), (0x1A00, 0x2FFF), (0xA640, 0xA7FF), (0xFB00, 0xFB06),
          (0xFE20, 0xFE2F), (0xFFFC, 0xFFFD)]
    for name, weight, opsz in [("Regular", 400, 16), ("Medium", 530, 18), ("Bold", 680, 26)]:
        instance(src / 'GoogleSans.ttf', dst / f'GoogleSans-{name}.ttf',
                 ui, GRAD=0, wght=weight, opsz=opsz)
    instance(src / 'GoogleSansFlex.ttf', dst / 'GoogleSansFlex-Clock.ttf',
             [(0x20, 0x3A)], ROND=75, opsz=96, slnt=0, wdth=103, wght=590)
    codepoints = (src / 'symbols.codepoints').read_text().splitlines()
    points = sorted({int(row.split()[1], 16) for row in codepoints})
    instance(src / 'MaterialSymbolsRounded.ttf', dst / 'MaterialSymbolsRounded.ttf',
             [(i, i) for i in points], FILL=0, GRAD=0, wght=470, opsz=24)
    (dst / 'symbols.codepoints').write_text('\n'.join(codepoints) + '\n')


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: build_shell_fonts.py SOURCE_DIR DEST_DIR")
    generate(Path(sys.argv[1]), Path(sys.argv[2]))
