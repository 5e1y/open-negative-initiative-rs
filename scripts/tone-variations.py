#!/usr/bin/env python3
"""Each virtual negative keeps only its tone's variation on its family's mean (owner's call, 2026-11-30): a paper's curve,
the Tone block's, is the digital chain's one tone curve, and a film's own would add to it.

A film's grey curve, each layer's density above its least on log exposure about a grey, read as the share of its window
(its least density to its density where the sensor's saturation exposes it), is laid on the screen's code of the light
(the neutral film's, the identity of the pure inversion) plus what it departs from its family's mean in the same share:
a film equal to the mean develops the screen's code, the neutral film's own. Its least and white densities stay, so its
window does; its layers' departures from one another and its couplers stay, so its colour does. A colour negative's
family mean is six Kodak sheets' (the curve the neutral film carried), a black and white film's the black and white
sheets'. A slide is projected and keeps its curves.

The curve as fitted is kept as `tone`, the bake's source, so the bake runs again on itself; `curves` takes the result.
The references are derived again by `cargo run -p oni-pipeline --example stock_references`, which this script reads.

Run: scripts/tone-variations.py, then rebuild; the means it read are written to crates/oni-pipeline/tests/data for the check.
"""
import json
import subprocess
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
STOCKS = ROOT / "crates/oni-settings/stocks"
MEANS = ROOT / "crates/oni-pipeline/tests/data/tone-means.json"
# The light a scene grey lays and the sensor's saturation, as `film::GREY` and `film::saturation` hold them.
GREY, SATURATION = 0.184, 2.0 ** 0.48
WHITE = float(np.log10(SATURATION / GREY))
# The colour negatives whose sheets make their family's mean, the curve the neutral film once carried.
COLOUR_SOURCES = ["kodak_portra_160", "kodak_portra_400", "kodak_portra_800", "kodak_ektar_100", "kodak_gold_200", "kodak_ultra_max_400"]
NODES = 64


def code(light):
    light = np.asarray(light, dtype=float)
    return np.where(light <= 0.0031308, 12.92 * light, 1.055 * np.abs(light) ** (1 / 2.4) - 0.055)


def identity(le):
    """The screen's code of the light over the saturation at log exposure `le` about a grey."""
    return code(10.0 ** (np.asarray(le) - WHITE))


def mean_of(curves):
    """The mean density above its foot of `curves`, each (log exposure, density by layer), on the span all cover."""
    low, high = max(le[0] for le, _ in curves), min(le[-1] for le, _ in curves)
    grid = np.linspace(low, high, NODES)
    mean = np.mean([np.interp(grid, le, d[:, c]) for le, d in curves for c in range(d.shape[1])], axis=0)
    return grid, mean - mean[0]


def share(le, density, grid=None):
    """`density` on `le` as the share of its window, its least on 0 and its density at the white on 1."""
    density = np.asarray(density, dtype=float)
    low, white = density.min(), np.interp(WHITE, le, density)
    return (density - low) / (white - low), low, white


def stock_files():
    for path in sorted(STOCKS.glob("*.json")):
        if path.name.startswith("."):
            continue
        stock = json.loads(path.read_text())
        if stock.get("oni") == "film":
            yield path, stock


def blocks(stock):
    return [b for b in [stock.get("film")] + [d.get("film") for d in stock.get("developments", [])] if b]


def source(block, silver):
    """The block's grey curve as fitted, by layer, on its profile's log exposure."""
    data = block["profile"]["data"]
    if "tone" in block:
        return np.array(data["log_exposure"]), np.array(block["tone"], dtype=float)
    if silver:
        return np.array(data["log_exposure"]), np.repeat(np.array(data["density_curve"], dtype=float)[:, None], 3, axis=1)
    curves = block.get("curves") or data["sheet_density_curves"]
    return np.array(data["log_exposure"]), np.array(curves, dtype=float)


def varied(le, curve, mean_le, mean):
    """`curve` laid on the screen's code plus its departure from the family's `mean`, each layer on its own window."""
    mean_share = np.interp(le, mean_le, mean / np.interp(WHITE, mean_le, mean))
    out = np.empty_like(curve)
    for c in range(curve.shape[1]):
        s, low, white = share(le, curve[:, c])
        laid = identity(le) + s - mean_share
        out[:, c] = np.maximum.accumulate(low + laid * (white - low))
    return out


def main():
    kinds = {"colour-negative": "colour", "cine-negative": "colour", "black-and-white": "silver"}
    files = [(p, s) for p, s in stock_files() if s.get("type") in kinds]
    colour = []
    silver = []
    for path, stock in files:
        for b in blocks(stock):
            if b.get("neutral"):
                continue
            data = b["profile"]["data"]
            if kinds[stock["type"]] == "colour" and b["profile"]["info"]["stock"] in COLOUR_SOURCES:
                colour.append((np.array(data["log_exposure"]), np.array(data["sheet_density_curves"], dtype=float)))
            if kinds[stock["type"]] == "silver":
                silver.append(source(b, True))
    assert len(colour) == len(COLOUR_SOURCES), f"{len(colour)} colour sources"
    means = {"colour": mean_of(colour), "silver": mean_of([(le, d[:, :1]) for le, d in silver])}
    changed = []
    for path, stock in files:
        family = kinds[stock["type"]]
        mean_le, mean = means[family]
        touched = False
        for b in blocks(stock):
            if b.get("neutral"):
                continue
            le, curve = source(b, family == "silver")
            b["tone"] = [[round(float(v), 7) for v in row] for row in curve]
            b["curves"] = [[round(float(v), 7) for v in row] for row in varied(le, curve, mean_le, mean)]
            touched = True
        if touched:
            path.write_text(json.dumps(stock, indent=1, ensure_ascii=False) + "\n")
            changed.append(path)
    MEANS.write_text(json.dumps({k: {"log_exposure": [round(float(v), 7) for v in g], "density": [round(float(v), 7) for v in m]} for k, (g, m) in means.items()}, indent=1) + "\n")
    references = subprocess.run(["cargo", "run", "-q", "-p", "oni-pipeline", "--example", "stock_references", "--"] + [str(p) for p in changed],
                                cwd=ROOT, check=True, capture_output=True, text=True).stdout
    derived = json.loads(references)
    for path in changed:
        stock = json.loads(path.read_text())
        for b in blocks(stock):
            if b["key"] in derived.get(path.name, {}):
                r = derived[path.name][b["key"]]
                # Each number as an f32 writes itself, as the app reads and writes the reference.
                b["reference"] = {k: [float(str(np.float32(v))) for v in r[k]] for k in ("stops", "black", "white")}
        path.write_text(json.dumps(stock, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(changed)} films laid on their family's mean, {len(colour)} colour sheets and {len(silver)} black and white ones")


if __name__ == "__main__":
    main()
