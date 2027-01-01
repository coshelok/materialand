"""Sample a unit step from rest. This measures a model, without a renderer."""
from math import cos, exp, sin, sqrt
from pathlib import Path
import tomllib

CONFIG = Path(__file__).resolve().parents[1] / "config"


def response(stiffness, damping, time):
    phase = sqrt(stiffness) * time
    if damping == 1:
        return 1 - (1 + phase) * exp(-phase)
    if damping > 1:
        a = sqrt(damping**2 - 1)
        return 1 - ((damping + a) * exp((-damping + a) * phase)
                    - (damping - a) * exp((-damping - a) * phase)) / (2*a)
    a = sqrt(1 - damping**2)
    return 1 - exp(-damping * phase) * (cos(a * phase) + damping / a * sin(a * phase))


def report(k, z):
    samples = [response(k, z, i / 10000) for i in range(20001)]
    last = max(i for i, x in enumerate(samples) if abs(x - 1) > 0.01)
    assert last < len(samples) - 1, "Extend the horizon for slower models"
    return f"{k:g}/{z:g} {(last+1)/10:.1f} ms {max(0, max(samples)-1)*100:.3f}%"


if __name__ == "__main__":
    layouts = [tomllib.loads((CONFIG / path).read_text())
               for path in ("legacy-motion.toml", "default.toml")]
    for section in ("motion", "overview"):
        for key in layouts[0][section]:
            if key.endswith("_stiffness"):
                damping = key.removesuffix("_stiffness") + "_damping"
                print(key.removesuffix("_stiffness"),
                      *(report(d[section][key], d[section][damping]) for d in layouts), sep=" | ")
    print("window (0.9)", *(report(d["motion"]["window_stiffness"], 0.9)
                            for d in layouts), sep=" | ")
