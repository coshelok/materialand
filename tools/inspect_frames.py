"""Review a Materialand nested inspection run. All times are CPU observations."""
import argparse
import csv
import math
from pathlib import Path


def percentile(sample, p):
    return sorted(sample)[math.ceil(len(sample) * p / 100) - 1]


def show(label, sample):
    if sample:
        pts = [p for p in (50, 95, 99) if len(sample) >= 100 / (100 - p)]
        summary = " ".join(f"p{p} {percentile(sample, p) / 1000:.3f}" for p in pts)
        print(f"{label:29} n {len(sample):5}   {summary} max {max(sample) / 1000:.3f} ms")


def summarize(rows, captured):
    swaps = [r for r in rows if r["submit_us"]]
    idle = [r for r in rows if not r["active"] and not r["scene_us"]]
    first, last = rows[0], rows[-1]
    elapsed = last["start_us"] - first["start_us"]
    cpu = last["cpu_us"] - first["cpu_us"]
    count = sum(int(r["image"]) for r in rows)
    print(f'{first["width"]:.0f}x{first["height"]:.0f} nominal {first["millihz"]/1000:g} Hz')
    print(f"{len(rows)} ticks, {len(idle)} idle, {len(swaps)} submissions, {count} captured")
    if elapsed > 0:
        print(f'{elapsed/1e6:.3f} s, process CPU {cpu/1e6:.3f} s ({cpu*100/elapsed:.2f}% of one core), peak RSS {last["peak_kib"]/1024:.1f} MiB')
    if captured:
        print("Recording enabled. Readback and the PNG worker affect timings.")
    if not swaps:
        return
    print(f'First submitted tick in selection {swaps[0]["submit_us"]/1000:.3f} ms')
    show("Animation and services tick", [r["tick_us"] for r in swaps])
    for label, end, begin in [
        ("Bind, imports and scene", "scene_us", "tick_us"),
        ("Renderer CPU", "render_us", "scene_us"),
        ("Readback", "copy_us", "render_us"),
        ("Submit call", "submit_us", "copy_us"),
    ]:
        if label == "Readback" and not count:
            continue
        show(label, [r[end] - r[begin] for r in swaps if label != "Readback" or r["image"]])
    show("Start to submit return", [r["submit_us"] for r in swaps])
    show("Dispatched input to submit", [
        r["start_us"] + r["submit_us"] - r["input_us"] for r in swaps if r["inputs"]])
    # Never join disjoint gestures or clock updates into a continuous sequence.
    intervals = [(b["start_us"] + b["submit_us"] - a["start_us"] - a["submit_us"], a["millihz"])
                 for a, b in zip(rows, rows[1:])
                 if a["active"] and a["submit_us"] and b["submit_us"]]
    show("Adjacent active submissions", [delta for delta, _ in intervals])
    print("Gaps above 1.5 nominal intervals", sum(d * hz > 1.5e9 for d, hz in intervals))
    print("Submission is not display presentation. Input starts at Winit dispatch.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("--rows", nargs=2, type=int, metavar=("FIRST", "LAST"))
    parser.add_argument("--motion", action="store_true")
    args = parser.parse_args()
    with (args.run / "frames.csv").open() as f:
        rows = [{k: float(v) for k, v in r.items()} for r in csv.DictReader(f) if r.get("split")]
    captured = any(r["image"] for r in rows)
    if args.rows:
        first, last = args.rows
        rows = [r for r in rows if first <= r["row"] <= last]
    if not rows:
        parser.error("No complete trace rows")
    if args.motion:
        fields = "row start_us inputs image windows page home_y dock_y drawer shade style recents opening leaving widgets split".split()
        print(" ".join(fields))
        for r in rows:
            if r["inputs"] or r["submit_us"]:
                print(" ".join(f"{r[f]:g}" if f != 'start_us' else str(int(r[f])) for f in fields))
    else:
        summarize(rows, captured)


if __name__ == "__main__":
    main()
