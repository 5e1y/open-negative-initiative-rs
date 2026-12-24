#!/usr/bin/env python3
"""Wraps each canister's flat label onto the shared can: `stocks/labels/<key>.svg` becomes `stocks/<key>.svg`.

A label is drawn flat, 380 × 368 (`labels/README.md`), then usvg turns its text into outlines and its transforms into
coordinates, and every point is laid on the cylinder of radius 12 about x = 24, seen a little from above: across, the
arc length s = (X − 190) / 10 lands at x = 24 + 12 sin(s / 12); down, y = 7.6 + Y · 35.4 / 368, lowered by 1.45 cos(s / 12) as
the label's foot is. Runs and curves are cut short across first, so a straight edge bends and no curve shows facets.

    python3 scripts/canister-wrap.py [key ...]     wraps the keys named, every label when none is
    python3 scripts/canister-wrap.py --check       fails while a can differs from its label wrapped

usvg must be on the PATH (`cargo install usvg`); the faces a label names are read from `assets/canister-fonts` alone.
"""

import math
import os
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STOCKS = ROOT / "crates/oni-settings/stocks"
LABELS = STOCKS / "labels"
CHASSIS = ROOT / "scripts/canister-chassis.svg"
FONTS = Path(os.environ.get("ONI_CANISTER_FONTS", ROOT / "assets/canister-fonts"))
NS = "{http://www.w3.org/2000/svg}"

# The flat label's size: the visible half of the can's round, 37.7 units, and the label's height, at ten to a unit.
WIDTH, HEIGHT = 380.0, 368.0
R, CX, TOP, SAG = 12.0, 24.0, 7.6, 1.45
# The label's height on the can, between the caps, over the flat label's.
DOWN = 35.4 / HEIGHT
# A run or a curve is cut so no piece spans more than this across, in the flat label's units.
STEP = 4.0
# A soft label's shade, for a light one whose edges the full shade would dirty.
SOFT = 0.7
# A can of bare tin's caps: the painted ones' greys laid on this one, their light kept.
TIN = 0x62


def placed(X, Y):
    theta = max(-math.pi / 2, min(math.pi / 2, (X - WIDTH / 2) / 10 / R))
    return CX + R * math.sin(theta), TOP + Y * DOWN + SAG * math.cos(theta)


def matrix(attr):
    m = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    for name, args in re.findall(r"(\w+)\s*\(([^)]*)\)", attr or ""):
        v = [float(t) for t in re.split(r"[\s,]+", args.strip()) if t]
        if name == "matrix":
            t = v
        elif name == "translate":
            t = [1, 0, 0, 1, v[0], v[1] if len(v) > 1 else 0]
        elif name == "scale":
            t = [v[0], 0, 0, v[1] if len(v) > 1 else v[0], 0, 0]
        elif name == "rotate":
            a = math.radians(v[0])
            c, s = math.cos(a), math.sin(a)
            t = [c, s, -s, c, 0, 0]
            if len(v) == 3:
                t = times(times([1, 0, 0, 1, v[1], v[2]], t), [1, 0, 0, 1, -v[1], -v[2]])
        else:
            raise SystemExit(f"a transform usvg should have resolved: {name}")
        m = times(m, t)
    return m


def times(a, b):
    return [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]


def apply(m, p):
    return (m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5])


TOKEN = re.compile(r"[MLQCZmlqcz]|-?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")


def segments(d):
    """usvg's absolute path: ('M', p), ('L', p), ('Q', c, p), ('C', c1, c2, p), ('Z',)."""
    t, i, out, cmd = TOKEN.findall(d), 0, [], None
    while i < len(t):
        if t[i].isalpha():
            cmd = t[i].upper()
            i += 1
            if cmd == "Z":
                out.append(("Z",))
                continue
        n = {"M": 1, "L": 1, "Q": 2, "C": 3}[cmd]
        pts = [(float(t[i + 2 * k]), float(t[i + 2 * k + 1])) for k in range(n)]
        i += 2 * n
        out.append((cmd, *pts))
        if cmd == "M":
            cmd = "L"
    return out


def split(points, n):
    """A Bézier of any degree cut in `n` equal pieces of its parameter, each as its own control points."""
    pieces, rest = [], points
    for k in range(n, 1, -1):
        t = 1 / k
        left, right, row = [rest[0]], [rest[-1]], rest
        while len(row) > 1:
            row = [(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) for a, b in zip(row, row[1:])]
            left.append(row[0])
            right.append(row[-1])
        pieces.append(left)
        rest = right[::-1]
    pieces.append(rest)
    return pieces


def wrapped(segs, m):
    out, at, start = [], None, None
    for s in segs:
        if s[0] == "Z":
            out.append("Z")
            at = start
            continue
        pts = [apply(m, p) for p in s[1:]]
        if s[0] == "M":
            at = start = pts[0]
            out.append("M" + xy(placed(*at)))
            continue
        ctrl = [at] + pts
        span = max(p[0] for p in ctrl) - min(p[0] for p in ctrl)
        n = max(1, math.ceil(span / STEP))
        for piece in split(ctrl, n):
            laid = [xy(placed(*p)) for p in piece[1:]]
            out.append({2: "L", 3: "Q", 4: "C"}[len(piece)] + " ".join(laid))
        at = pts[-1]
    return "".join(out)


def xy(p):
    f = lambda v: f"{v:.2f}".rstrip("0").rstrip(".")
    return f"{f(p[0])} {f(p[1])}"


PAINT = ("fill", "fill-opacity", "fill-rule", "stroke", "stroke-opacity", "stroke-linecap", "stroke-linejoin", "opacity")


def laid(node, m, out):
    """Every path under `node` wrapped, in order, with its paint; groups kept for their opacity alone."""
    for child in node:
        tag = child.tag.replace(NS, "")
        cm = times(m, matrix(child.get("transform")))
        if tag == "g":
            inner = []
            laid(child, cm, inner)
            op = child.get("opacity")
            out.append(f'<g opacity="{op}">' + "".join(inner) + "</g>" if op else "".join(inner))
        elif tag == "path":
            attrs = [f'{k}="{child.get(k)}"' for k in PAINT if child.get(k) is not None]
            for k in ("fill", "stroke"):
                if (child.get(k) or "").startswith("url("):
                    raise SystemExit("a flat label paints flat colours: no gradient or pattern")
            if child.get("stroke") not in (None, "none"):
                # A stroke's width scales as the label does; across the round it keeps its width.
                w = float(child.get("stroke-width", "1")) * math.sqrt(abs(cm[0] * cm[3] - cm[1] * cm[2])) / 10
                attrs.append(f'stroke-width="{w:.3f}"')
                if child.get("stroke-miterlimit"):
                    attrs.append(f'stroke-miterlimit="{child.get("stroke-miterlimit")}"')
            out.append(f'<path d="{wrapped(segments(child.get("d")), cm)}" ' + " ".join(attrs) + "/>")
        elif tag in ("defs",) and len(child) == 0:
            continue
        else:
            raise SystemExit(f"a flat label holds shapes and text alone, not <{tag}>")


def can(key):
    source = LABELS / f"{key}.svg"
    with tempfile.TemporaryDirectory() as tmp:
        flat = Path(tmp) / "flat.svg"
        run = ["usvg", str(source), str(flat), "--skip-system-fonts", "--use-fonts-dir", str(FONTS)]
        done = subprocess.run(run, capture_output=True, text=True)
        if done.returncode != 0:
            raise SystemExit(f"{key}: usvg refused the label: {done.stderr.strip()}")
        if "Fallback" in done.stderr or "not found" in done.stderr:
            raise SystemExit(f"{key}: a face the label names is not in {FONTS}: {done.stderr.strip()}")
        tree = ET.parse(flat).getroot()
    raw = source.read_text()
    root = ET.fromstring(raw)
    if (root.get("viewBox") or "").split() != ["0", "0", "380", "368"]:
        raise SystemExit(f"{key}: a flat label is viewBox=\"0 0 380 368\"")
    out = []
    laid(tree, [1, 0, 0, 1, 0, 0], out)
    ground = next((m.group(1) for m in re.finditer(r'fill="(#[0-9a-fA-F]{3,8})"', "".join(out))), "#e8e8e8")
    svg = CHASSIS.read_text().replace("{ground}", ground)
    note = f"<!-- Wrapped by scripts/canister-wrap.py from labels/{key}.svg, its label drawn flat: edit that file, then run the script again. -->\n"
    svg = svg.replace('<g id="oni-detailed">', note + '<g id="oni-detailed">', 1).replace("<!--label-->", "".join(out))
    caps = root.get("data-caps")
    if caps:
        for name in ("metal", "rim", "face"):
            block = re.search(rf'<linearGradient id="{name}".*?</linearGradient>', svg, re.S)
            bare = re.sub(r'stop-color="#(\w\w)\w{4}"', lambda m: 'stop-color="#%02x%02x%02x"' % capped(caps, int(m.group(1), 16)), block.group(0))
            svg = svg[: block.start()] + bare + svg[block.end() :]
    if root.get("data-shade") == "soft":
        block = re.search(r'<linearGradient id="lshade".*?</linearGradient>', svg, re.S)
        soft = re.sub(r'stop-opacity="([\d.]+)"', lambda m: f'stop-opacity="{float(m.group(1)) * SOFT:.2f}"', block.group(0))
        svg = svg[: block.start()] + soft + svg[block.end() :]
    return svg


def capped(caps, grey):
    if caps == "tin":
        v = min(238, round(TIN + grey * 0.95))
        return v, v, min(255, v + 2)
    # Paint keeps its hue in the shade and pales only under the lamp's streak.
    lit = 0.66 + min(grey, 0x50) / 0x50 * 0.34
    pale = max(0, grey - 0x50) / 0xFF * 0.8
    return tuple(round((c * lit) + (255 - c * lit) * pale) for c in bytes.fromhex(caps[1:]))


def main(argv):
    check = "--check" in argv
    keys = [a for a in argv if not a.startswith("--")] or sorted(p.stem for p in LABELS.glob("*.svg"))
    wrong = []
    for key in keys:
        svg = can(key)
        target = STOCKS / f"{key}.svg"
        if check:
            if not target.exists() or target.read_text() != svg:
                wrong.append(key)
        else:
            target.write_text(svg)
    if wrong:
        print("cans not wrapped from their labels:", " ".join(wrong))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
