#!/usr/bin/env python3
"""The 1.6 papers (owner's call, 2026-12-01): a photo of ONI 1.6 migrates onto the 2.0 chain with its own values and prints
on the paper of the face that rendered it, a look fitted as the Frontier's is on its table, here on pairs of renders: each
photo by ONI 1.6.0 against the same photo on ONI Flat, the pure inversion, read with the same values.

The look is a paper's: each layer's dye amount over the window's share, the dyes' 3 x 3 crosstalk, no floor, the light
on the working primaries, then the app lays the share 0 on black and 1 on white. Each layer's curve is the median density
1.6.0 printed at each share of its channel, falling as the share rises; the crosstalk the 3 x 3 in density that best lays
every pixel on its target, the curves unmixed through it so a grey keeps its densities.

Run: scripts/oni-16-papers.py <key> <name> <1.6 renders> <ONI Flat renders> <ids file>, which writes
crates/oni-settings/stocks/<key>.json; the renders are `w h` then f32 RGB, linear Rec. 2020, a file an id."""
import json
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
NODES, LOW, HIGH = 256, -0.5, 1.5
SHARES = np.linspace(LOW, HIGH, NODES)
# The least light a fitted print holds, 4 of density, and the pixels read of each pair.
FLOOR_LIGHT, SAMPLES = 1e-4, 40000
GREY_SHARE = 1.055 * 0.184 ** (1 / 2.4) - 0.055


def load(path):
    b = Path(path).read_bytes()
    n = b.index(b"\n")
    w, h = map(int, b[:n].split())
    return np.frombuffer(b[n + 1:], dtype="<f4").reshape(h * w, 3)


def code(light):
    light = np.clip(light, 0, None)
    return np.where(light <= 0.0031308, 12.92 * light, 1.055 * light ** (1 / 2.4) - 0.055)


def pairs(targets, inputs, ids):
    rng = np.random.default_rng(16)
    xs, ys = [], []
    for i in ids:
        a, b = Path(targets) / f"{i}.f32", Path(inputs) / f"{i}.f32"
        if not (a.exists() and b.exists()):
            continue
        y, x = load(a), load(b)
        if y.shape != x.shape:
            continue
        pick = rng.choice(len(y), min(SAMPLES, len(y)), replace=False)
        xs.append(code(x[pick]))
        ys.append(np.clip(y[pick], FLOOR_LIGHT, None))
    return np.concatenate(xs), np.concatenate(ys)


def curve(share, density):
    """The median density at each share's node, filled where none falls and falling as the share rises."""
    step = SHARES[1] - SHARES[0]
    at = np.clip(np.round((share - LOW) / step).astype(int), 0, NODES - 1)
    med = np.full(NODES, np.nan)
    for n in range(NODES):
        hit = density[at == n]
        if len(hit) >= 20:
            med[n] = np.median(hit)
    known = ~np.isnan(med)
    med = np.interp(SHARES, SHARES[known], med[known])
    return np.minimum.accumulate(med)


def printed(curves, mix, shares):
    amounts = np.stack([np.interp(shares[:, c], SHARES, curves[:, c]) for c in range(3)], -1)
    light = 10.0 ** -(amounts @ mix.T)
    at = lambda s: 10.0 ** -(np.array([np.interp(s, SHARES, curves[:, c]) for c in range(3)]) @ mix.T)
    black, white = at(0.0), at(1.0)
    return np.clip((light - black) / (white - black), 0, None)


def fit(x, y):
    density = -np.log10(y)
    plain = np.stack([curve(x[:, c], density[:, c]) for c in range(3)], -1)
    # The crosstalk: each channel's density as a mix of the three layers' amounts, a grey's kept by unmixing.
    amounts = np.stack([np.interp(x[:, c], SHARES, plain[:, c]) for c in range(3)], -1)
    mix = np.linalg.lstsq(amounts, density, rcond=None)[0].T
    curves = np.minimum.accumulate(plain @ np.linalg.inv(mix).T, axis=0)
    return plain, mix, curves


def de(a, b):
    m = np.array([[0.636958, 0.144617, 0.168881], [0.2627, 0.677998, 0.059302], [0.0, 0.028073, 1.060985]])
    white = np.array([0.95047, 1.0, 1.08883])

    def lab(rgb):
        xyz = np.clip(rgb, 0, None) @ m.T / white
        f = np.where(xyz > 216 / 24389, np.cbrt(xyz), (24389 / 27 * xyz + 16) / 116)
        return np.stack([116 * f[:, 1] - 16, 500 * (f[:, 0] - f[:, 1]), 200 * (f[:, 1] - f[:, 2])], -1)

    return np.linalg.norm(lab(a) - lab(b), axis=1)


def main():
    key, name, targets, inputs, ids_file = sys.argv[1:6]
    ids = [l.strip() for l in Path(ids_file).read_text().splitlines() if l.strip()]
    x, y = pairs(targets, inputs, ids)
    plain, mix, curves = fit(x, y)
    identity = np.eye(3)
    flat, alone, mixed = de(np.clip(y, 0, 1), np.clip(x, 0, 1) ** 2.2), de(y, printed(plain, identity, x)), de(y, printed(curves, mix, x))
    print(f"{name}: {len(ids)} photos, {len(x)} pixels; ΔE76 median on ONI Flat ~{np.median(flat):.2f}, its curves alone {np.median(alone):.2f}, with its crosstalk {np.median(mixed):.2f}")
    use_mix = np.median(mixed) < np.median(alone)
    curves, mix = (curves, mix) if use_mix else (plain, identity)
    latitude = round(2.4 / (np.log(10) * GREY_SHARE), 6)
    # Its own ends, the light it lays on the window's black and white, which the lifts' tracks mark.
    own = lambda s: [round(float(v), 6) for v in 10.0 ** -(mix @ np.array([np.interp(s, SHARES, curves[:, c]) for c in range(3)]))]
    paper = {
        "oni": "paper", "format": 1, "key": key, "name": name, "brand": "ONI",
        "look": {
            "axis": [LOW, HIGH],
            "curves": [[round(float(v), 7) for v in row] for row in curves],
            "crosstalk": [[round(float(v), 7) for v in row] for row in mix],
            "floor": [0.0, 0.0, 0.0],
            "primaries": identity.tolist(),
            "latitude": latitude,
            "rests": {"compression": 0.0, "sauce": 0.0 if key == "frontier-16" else 1.0, "black": own(0.0), "white": own(1.0)},
            "provenance": {"baked": "scripts/oni-16-papers.py", "pairs": len(ids), "crosstalk": bool(use_mix)},
        },
    }
    path = ROOT / "crates/oni-settings/stocks" / f"{key}.json"
    path.write_text(json.dumps(paper, indent=1, ensure_ascii=False) + "\n")
    print(f"written {path}")


if __name__ == "__main__":
    main()
