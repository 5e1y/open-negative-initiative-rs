#!/usr/bin/env python3
"""Ilford Multigrade FB Classic's seven grades, filters 00 to 5, as black and white papers: each a file in
crates/oni-settings/stocks/ holding its data sheet's characteristic curve as its profile and the look baked from it.

The curves are read off the sheet's own page 2, whose two charts are vectors: each grade's stroke, read on the chart's
frame (log E and density from 0 to 2.5), held where it would fall, laid on 256 log E nodes. A silver paper has one
image, neutral on a white base: its three channels are that one curve, its crosstalk and primaries the identity, no dye.

The bake lays grade 2 as every data sheet's paper (scripts/paper-looks.py): the window on its useful range, the bare film
on 0.9 Dmax and the window's white on D-min + 0.04 (ISO 6846), its middle tones lifted so a scene grey prints where ONI
Default prints it. Every other grade takes grade 2's span of log exposure and its lift, its own exposure moved until a
scene grey prints there too, so the grades part as the sheet's curves part and a harder grade prints harder (user's
call, awaiting the owner's word): each grade's own useful range would stretch every one to the window and cancel grade.

Run: scripts/silver-papers.py <the sheet's PDF>, which checks the PDF's SHA-256 and reads its page 2 through poppler's
pdftocairo. Needs numpy.
"""
import hashlib
import importlib.util
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
STOCKS = ROOT / "crates/oni-settings/stocks"
SHEET = {
    "data_sheet": "ILFORD MULTIGRADE FB CLASSIC, technical information, October 2013 (HARMAN technology)",
    "url": "https://www.macodirect.de/media/pdf/e3/d1/16/MG1K20_datenblatt_e%20.pdf",
    "sha256": "c0bb9a78a81b96059a8823f0244b6efcca24e5c5b8b9e251ce34f72272f624ac",
    "retrieved": "2026-12-02",
}
# The grades, softest first, each with the ISO range its sheet prints (page 1), which the trace is checked against.
GRADES = ["00", "0", "1", "2", "3", "4", "5"]
ISO_RANGE = dict(zip(GRADES, [170, 140, 110, 95, 80, 60, 50]))
# Each chart's frame on page 2, in points from the page's bottom left: its axes' 0 and 2.5, its strokes' scale, and
# which colour draws which grade; grades 4 and 5 have a chart of their own, on more exposure.
CHARTS = [
    {"x": (345.66, 526.68), "y": (629.84, 721.578), "scale": 1.091728,
     "grades": {"rgb(0%, 0%, 50.196838%)": "00", "rgb(100%, 0%, 100%)": "0", "rgb(0.392151%, 100%, 0%)": "1",
                "rgb(0%, 100%, 100%)": "2", "rgb(100%, 0%, 0%)": "3"}},
    {"x": (345.54, 526.62), "y": (466.64, 558.379), "scale": 1.10266,
     "grades": {"rgb(0%, 0%, 50.196838%)": "4", "rgb(100%, 39.607239%, 0%)": "5"}},
]
AXIS, NODES, PAGE_HEIGHT = 2.5, 256, 842.0
# A legend's sample stroke is one segment wider than a curve's: 8 points or more.
LEGEND_WIDTH = 8.0
# The grade whose useful range lays the window, and the share of net density whose log E speeds each grade's bracket.
ANCHOR, SPEED_DENSITY = "2", 0.6


def looks():
    """scripts/paper-looks.py, whose bake this one follows."""
    spec = importlib.util.spec_from_file_location("paper_looks", ROOT / "scripts/paper-looks.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def page_two(pdf):
    """Page 2 of the sheet at `pdf` as SVG text, once its hash is the one this file names."""
    digest = hashlib.sha256(Path(pdf).read_bytes()).hexdigest()
    if digest != SHEET["sha256"]:
        sys.exit(f"{pdf} is not the sheet this script reads: SHA-256 {digest}")
    with tempfile.TemporaryDirectory() as folder:
        out = Path(folder) / "page2.svg"
        subprocess.run(["pdftocairo", "-svg", "-f", "2", "-l", "2", str(pdf), str(out)], check=True)
        return out.read_text()


def traced(svg):
    """Each grade's stroke as (log E, density) points on its chart's axes, legends left out."""
    points = {}
    stroke = r'<path [^>]*stroke="(rgb[^"]+)"[^>]* d="([^"]+)" transform="matrix\(([^)]+)\)"'
    for m in re.finditer(stroke, svg):
        a, _, _, d, e, f = map(float, m[3].split(","))
        page = [(a * float(x) + e, PAGE_HEIGHT - (d * float(y) + f)) for x, y in re.findall(r"[ML] (-?[\d.]+) (-?[\d.]+)", m[2])]
        for chart in CHARTS:
            grade = chart["grades"].get(m[1])
            if grade is None or abs(a - chart["scale"]) > 1e-4:
                continue
            if len(page) == 2 and abs(page[1][0] - page[0][0]) > LEGEND_WIDTH:
                continue
            (x0, x1), (y0, y1) = chart["x"], chart["y"]
            points.setdefault(grade, []).extend(((x - x0) / (x1 - x0) * AXIS, (y - y0) / (y1 - y0) * AXIS) for x, y in page)
    return points


def curve(points):
    """A stroke's density on the nodes, held where the trace would fall and never under 0, the chart's floor."""
    xs, ys = np.array(sorted(set(points))).T
    log = np.linspace(0.0, AXIS, NODES)
    return log, np.maximum(np.maximum.accumulate(np.interp(log, xs, ys)), 0.0)


def iso_range(log, density):
    """The ISO 6846 range, x 100: the log E from 0.04 over D-min to 0.9 of the density over it."""
    net = density - density[0]
    at = lambda d: float(np.interp(d, net, log))
    return 100.0 * (at(0.9 * net[-1]) - at(0.04))


def profile(grade, log, density, svg_points):
    rounded = lambda v: round(float(v), 6)
    return {
        "info": {"stock": f"ilford_multigrade_fb_classic_{grade}", "name": "ILFORD MULTIGRADE FB CLASSIC", "manufacturer": "HARMAN technology (Ilford)",
                 "type": "paper", "densitometer": "visual", "grade": grade},
        "provenance": {
            **SHEET,
            "charts": ["page 2, characteristic curves, filters 00 to 3" if grade not in ("4", "5") else "page 2, characteristic curves, filters 4 and 5"],
            "measured": [
                f"the characteristic curve through MULTIGRADE filter {grade}, its stroke read off the sheet's vector chart ({svg_points} points)",
                "the development: MULTIGRADE developer 1+9, 2 minutes at 20 °C, glossy paper",
                f"its ISO range, R{ISO_RANGE[grade]} as printed; R{round(iso_range(log, density))} as traced",
            ],
            "inferred": [
                "the densities visual reflection densities, net of the base: the chart names neither",
                "one curve on the three channels, the crosstalk the identity: a silver image, neutral on a white base",
                "the density held where the trace would fall, and never under 0",
                "log E relative, as charted: grades 4 and 5 on their own chart, further exposed",
            ],
        },
        "data": {
            "log_exposure": [rounded(v) for v in log],
            "density_curves": [[rounded(v)] * 3 for v in density],
            "crosstalk": np.eye(3).tolist(),
        },
    }


def speed_point(sheet):
    """The log E where the sheet's density stands SPEED_DENSITY over its D-min."""
    return float(np.interp(SPEED_DENSITY, sheet.curves[:, 1], sheet.log))


class Grade:
    """One grade's curves on the window: its exposure at the bare film `exposure`, grade 2's `span` and its odds `gain`."""

    def __init__(self, bake, sheet, span, gain):
        self.bake, self.sheet, self.span, self.gain = bake, sheet, span, gain

    def curves(self, exposure):
        lifted = self.bake.odds_lifted(self.bake.SHARES, self.gain)
        return self.sheet.amounts(exposure - self.span * lifted[:, None] + np.zeros(3))

    def grey(self, exposure):
        """Where a scene grey prints, between the print's own black and white, as the app lays them."""
        b = self.bake
        light = b.look_light(self.curves(exposure), np.eye(3), self.sheet.floor, np.eye(3))
        at = lambda s: float(light(np.full(3, s)) @ b.LUMA)
        return (at(b.GREY_SHARE) - at(0.0)) / (at(1.0) - at(0.0))

    def placed(self, around, target):
        """The exposure within 0.3 log of `around` that prints a scene grey at `target`, by halving."""
        low, high = around - 0.3, around + 0.3
        rising = self.grey(high) > self.grey(low)
        if (self.grey(low) - target) * (self.grey(high) - target) > 0:
            sys.exit(f"no exposure within 0.3 log of {around:.3f} prints a scene grey at {target:.4f}")
        for _ in range(60):
            mid = 0.5 * (low + high)
            low, high = (mid, high) if (self.grey(mid) < target) == rising else (low, mid)
        return 0.5 * (low + high)


def look(bake, grade, exposure, anchor):
    b, rounded = bake, lambda rows: [[round(float(v), 7) for v in row] for row in rows]
    curves = grade.curves(exposure)
    light = b.look_light(curves, np.eye(3), grade.sheet.floor, np.eye(3))
    return {
        "axis": [b.LOW, b.HIGH],
        "curves": rounded(curves),
        "crosstalk": np.eye(3).tolist(),
        "floor": grade.sheet.floor.tolist(),
        "primaries": np.eye(3).tolist(),
        "latitude": round(float(grade.span), 7),
        # A neutral print has no chroma to compress.
        "rests": b.rests(light, 0.0),
        "lift": anchor["lift"],
        "provenance": {"baked": "scripts/silver-papers.py", "exposure": round(float(exposure), 7),
                       "anchor": f"grade {ANCHOR}'s useful range and lift, this grade's exposure laying a scene grey where ONI Default prints it"},
    }


def main():
    bake = looks()
    svg = page_two(sys.argv[1])
    points = traced(svg)
    profiles = {}
    for g in GRADES:
        log, density = curve(points[g])
        profiles[g] = profile(g, log, density, len(points[g]))
        print(f"grade {g}: ISO range R{iso_range(log, density):.1f} traced, R{ISO_RANGE[g]} printed, Dmax {density[-1]:.3f}")
    sheets = {g: bake.Sheet(p["data"]) for g, p in profiles.items()}
    two = sheets[ANCHOR]
    white, black = two.useful_range(np.zeros(3))
    span = black - white
    unlifted = {"axis": [bake.LOW, bake.HIGH], "curves": two.amounts(black - span * bake.SHARES[:, None] + np.zeros(3)).tolist(),
                "crosstalk": np.eye(3).tolist(), "floor": two.floor.tolist(), "primaries": np.eye(3).tolist()}
    anchor = bake.middle_lifted(unlifted)
    gain = bake.STOP_ODDS ** anchor["lift"]
    # Where ONI Default prints a scene grey: its share's odds raised by Exposure at +1.5 stops, as the bake's lift reads it.
    default = bake.STOP_ODDS ** bake.MIDDLE_LIFT
    target = float(bake.decoded(np.array(default * bake.GREY_SHARE / (1.0 + (default - 1.0) * bake.GREY_SHARE))))
    for g in GRADES:
        grade = Grade(bake, sheets[g], span, gain)
        exposure = black if g == ANCHOR else grade.placed(black + speed_point(sheets[g]) - speed_point(two), target)
        key = f"ilford-multigrade-fb-classic-{g}"
        paper = {"oni": "paper", "format": 1, "key": key, "name": f"Ilford Multigrade FB Classic {g}", "brand": "Ilford", "silver": True,
                 "canister": f"{key}.svg", "profile": profiles[g], "look": look(bake, grade, exposure, anchor)}
        (STOCKS / f"{key}.json").write_text(json.dumps(paper, indent=1, ensure_ascii=False) + "\n")
        print(f"grade {g}: exposure {exposure:.4f} on a span of {span:.4f}, a scene grey at {grade.grey(exposure):.4f} ({target:.4f})")


if __name__ == "__main__":
    main()
