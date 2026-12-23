"""A colour negative's proportions as a camera under a white LED reads them: red and blue density over green's.

Each film's dyes and base from its data sheet, laid along its grey, are read by three drawn camera channels under a
drawn high-CRI LED near 6000 K; the slope through the bare film is its proportion. A drawing: real scans read blue shorter.
Usage: python3 docs/research/white-light/ratios.py
"""
import json
from pathlib import Path

import numpy as np

STOCKS = Path(__file__).resolve().parents[3] / "crates/oni-settings/stocks"
WL = np.arange(380.0, 781.0, 5.0)


def bell(mean, sigma):
    return np.exp(-0.5 * ((WL - mean) / sigma) ** 2)


# Drawn, not measured: Bayer channels near published peaks, and white LEDs of two phosphor mixes.
CAMERA = np.stack([bell(600, 28), bell(532, 38), bell(462, 28)])
LEDS = {
    "LED 6000 K, CRI 95": 0.95 * bell(450, 10) + 0.45 * bell(490, 28) + 0.85 * bell(545, 45) + 0.75 * bell(625, 48),
    "LED, more red": 0.8 * bell(450, 11) + 0.5 * bell(500, 35) + 0.8 * bell(560, 50) + 0.95 * bell(640, 42),
}


# ISO 5-3 Status M, as `scripts/datasheet-profiles.py` holds it: first wavelength, log response, slopes past each end.
STATUS_M = [
    (620.0, [2.109, 4.479, 5.000, 4.899, 4.578, 4.252, 3.875, 3.491, 3.099, 2.687, 2.269, 1.859, 1.449, 1.054, 0.654, 0.254], 0.260, -0.040),
    (470.0, [1.152, 2.207, 3.156, 3.804, 4.272, 4.626, 4.872, 5.000, 4.995, 4.818, 4.458, 3.915, 3.172, 2.239, 1.070], 0.106, -0.120),
    (410.0, [2.103, 4.111, 4.632, 4.871, 5.000, 4.955, 4.743, 4.343, 3.743, 2.990, 1.852], 0.250, -0.220),
]


def status_m():
    out = []
    for first, logs, before, after in STATUS_M:
        nodes = first + 10.0 * np.arange(len(logs))
        v = np.interp(WL, nodes, logs)
        v = np.where(WL < nodes[0], logs[0] + before * (WL - nodes[0]), v)
        v = np.where(WL > nodes[-1], logs[-1] + after * (WL - nodes[-1]), v)
        out.append(10.0 ** (v - 5.0))
    return np.array(out)


def films():
    """Every film the generic colour negative averages, by its key."""
    read = {}
    for path in STOCKS.glob("*.json"):
        film = json.loads(path.read_text()).get("film")
        if film:
            read[film["key"]] = film["profile"]["data"]
    mean = json.loads((STOCKS / "generic-color-negative.json").read_text())["dye_set"]["mean_of"]
    return {key: read[key] for key in mean}


def proportions(data, light):
    number = lambda rows: np.array([[np.nan if v is None else v for v in r] for r in rows], dtype=float)
    dyes, base = number(data["channel_density"]), number([[v] for v in data["base_density"]])[:, 0]
    known = ~np.isnan(dyes).any(axis=1) & ~np.isnan(base)
    weights = (CAMERA * light)[:, known]
    grey = np.array(data["density_curves"], dtype=float)
    grey = grey - grey[0]
    # The sheet's curves are Status M densities, so each dye is brought to a density of one in its own channel.
    dyes, own = dyes[known], status_m()[:, known]
    for c in range(3):
        for _ in range(60):
            dyes[:, c] /= -np.log10((own[c] * 10.0 ** -dyes[:, c]).sum() / own[c].sum())
    lit = 10.0 ** -(grey @ dyes.T + base[known]) @ weights.T
    d = -np.log10(lit / lit[0])
    use = (d[:, 1] > 0.15) & (d[:, 1] < 1.2)
    return (d[use] * d[use][:, 1:2]).sum(0) / (d[use][:, 1] ** 2).sum()


if __name__ == "__main__":
    for name, light in LEDS.items():
        rows = {k: proportions(d, light) for k, d in films().items()}
        print(name)
        for key, r in rows.items():
            print(f"  {key:22s} red {r[0]:.3f}  blue {r[2]:.3f}")
        mean, spread = np.mean(list(rows.values()), axis=0), np.std(list(rows.values()), axis=0)
        print(f"  {'mean':22s} red {mean[0]:.3f} ± {spread[0]:.3f}  blue {mean[2]:.3f} ± {spread[2]:.3f}")
