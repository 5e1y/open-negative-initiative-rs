#!/usr/bin/env python3
"""Bows a detailed canister's flat label art onto its cylinder, as its caps and its label's foot are seen.

A detailed can (`id="oni-detailed"`) is a cylinder of radius 12 about x = 24, seen a little from above: every
horizontal circle on it is an ellipse of half-height RY, so a point at u = (x - 24) / 12 lies RY * sqrt(1 - u²) lower
than at the silhouette. A label path drawn foreshortened across but not bowed down reads as a flat sticker under the
curved caps: this script finds those paths and bows them; `--check` fails while one is left.

    python3 scripts/canister-bow.py [--check] [--wrap FILE ...]

`--wrap` also foreshortens across the files named, whose art was laid flat, its x read as the length along the label.
"""

import math
import re
import sys
from pathlib import Path

STOCKS = Path(__file__).resolve().parent.parent / "crates/oni-settings/stocks"
# The label's half-height of ellipse, its foot's `A12 1.45`.
RY = 1.45
CX, R = 24.0, 12.0
# A straight run longer than this is cut before it bends, so it bows as a curve does.
STEP = 0.5

TOKEN = re.compile(r"[A-Za-z]|-?(?:\d+\.?\d*|\.\d+)(?:e-?\d+)?")
ARGS = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "T": 2, "A": 7, "Z": 0}


def segments(d):
    """The path as absolute segments: ('M', p), ('L', p), ('C', c1, c2, p), ('Q', c, p), ('Z',)."""
    tokens = TOKEN.findall(d)
    out, at, start, i, cmd = [], (0.0, 0.0), (0.0, 0.0), 0, None
    while i < len(tokens):
        if tokens[i].isalpha():
            cmd = tokens[i]
            i += 1
            if cmd in "Zz":
                out.append(("Z",))
                at = start
                continue
        n = ARGS[cmd.upper()]
        v = [float(t) for t in tokens[i : i + n]]
        i += n
        rel = cmd.islower()
        pt = lambda x, y: (at[0] + x, at[1] + y) if rel else (x, y)
        c = cmd.upper()
        if c == "M":
            at = start = pt(*v)
            out.append(("M", at))
            cmd = "l" if rel else "L"
        elif c == "L":
            at = pt(*v)
            out.append(("L", at))
        elif c == "H":
            at = (at[0] + v[0] if rel else v[0], at[1])
            out.append(("L", at))
        elif c == "V":
            at = (at[0], at[1] + v[0] if rel else v[0])
            out.append(("L", at))
        elif c == "C":
            p = pt(v[4], v[5])
            out.append(("C", pt(v[0], v[1]), pt(v[2], v[3]), p))
            at = p
        elif c == "Q":
            p = pt(v[2], v[3])
            out.append(("Q", pt(v[0], v[1]), p))
            at = p
        else:
            raise ValueError(f"unsupported command {cmd}")
    return out


def sag(x):
    u = max(-1.0, min(1.0, (x - CX) / R))
    return RY * math.sqrt(1.0 - u * u)


def verdict(segs):
    """'flat', 'bowed' or None, read on the near-horizontal runs away from the middle, where the bow slopes most."""
    flat = bowed = 0
    prev = None
    for s in segs:
        if s[0] in ("M", "Z"):
            prev = s[1] if s[0] == "M" else None
            continue
        p = s[-1]
        if s[0] == "L" and prev is not None:
            dx, dy = p[0] - prev[0], p[1] - prev[1]
            u = ((prev[0] + p[0]) / 2 - CX) / R
            want = sag(p[0]) - sag(prev[0])
            if abs(dx) > 0.15 and abs(dy) < 0.3 * abs(dx) and 0.25 < abs(u) < 0.95 and abs(want) > 0.01:
                if abs(dy) < 0.004:
                    flat += 1
                elif dy * want > 0 and abs(dy) > 0.3 * abs(want):
                    bowed += 1
        prev = p
    if flat >= 2 and flat > 2 * bowed:
        return "flat"
    if bowed >= 2 and bowed > 2 * flat:
        return "bowed"
    return None


def bent(segs, wrap):
    def move(p):
        x, y = p
        if wrap:
            x = CX + R * math.sin(max(-math.pi / 2, min(math.pi / 2, (x - CX) / R)))
        return (x, y + sag(x))

    out, prev, start = [], (0.0, 0.0), (0.0, 0.0)
    for s in segs:
        if s[0] == "M":
            out.append(("M", move(s[1])))
            prev = start = s[1]
        elif s[0] == "L":
            n = max(1, math.ceil(abs(s[1][0] - prev[0]) / STEP))
            for k in range(1, n + 1):
                t = k / n
                out.append(("L", move((prev[0] + (s[1][0] - prev[0]) * t, prev[1] + (s[1][1] - prev[1]) * t))))
            prev = s[1]
        elif s[0] == "Z":
            out.append(s)
            prev = start
        else:
            out.append((s[0], *[move(p) for p in s[1:]]))
            prev = s[-1]
    return out


def written(segs):
    f = lambda v: f"{v:.3f}".rstrip("0").rstrip(".")
    parts = []
    for s in segs:
        parts.append(s[0] + (" ".join(f"{f(p[0])} {f(p[1])}" for p in s[1:]) if len(s) > 1 else ""))
    return "".join(parts)


def label(svg):
    """The span of the label group's contents: the paths its clip holds."""
    open_at = svg.find('<g clip-path="url(#label)">')
    if open_at < 0:
        return None
    depth, i = 0, open_at
    for m in re.finditer(r"<g\b|</g>", svg[open_at:]):
        depth += 1 if m.group() == "<g" else -1
        if depth == 0:
            return open_at, open_at + m.start()
    return None


PATH = re.compile(r'<path d="([^"]*)"')


def bow(svg, wrap):
    span = label(svg)
    if not span:
        return svg, 0
    a, b = span
    body = svg[a:b]
    found = []
    for m in PATH.finditer(body):
        d = m.group(1)
        if "A" in d or "a" in d:
            continue
        segs = segments(d)
        found.append((m, segs, verdict(segs)))
    flats = sum(1 for *_, v in found if v == "flat")
    bows = sum(1 for *_, v in found if v == "bowed")
    # A path too small to tell follows the file's own generator.
    ruled = "flat" if flats > bows else "bowed"
    changed, pieces, last = 0, [], 0
    for m, segs, v in found:
        if wrap or (v or ruled) == "flat":
            pieces += [body[last : m.start(1)], written(bent(segs, wrap))]
            last = m.end(1)
            changed += 1
    pieces.append(body[last:])
    return svg[:a] + "".join(pieces) + svg[b:], changed


def flat_paths(svg):
    span = label(svg)
    if not span:
        return 0
    body = svg[span[0] : span[1]]
    return sum(1 for m in PATH.finditer(body) if "A" not in m.group(1) and verdict(segments(m.group(1))) == "flat")


def main(argv):
    check = "--check" in argv
    wrap = set(argv[argv.index("--wrap") + 1 :]) if "--wrap" in argv else set()
    left = []
    for path in sorted(STOCKS.glob("*.svg")):
        svg = path.read_text()
        if 'id="oni-detailed"' not in svg:
            continue
        if check:
            if flat_paths(svg):
                left.append(path.name)
            continue
        out, n = bow(svg, path.name in wrap)
        if n:
            path.write_text(out)
            print(f"{path.name}: {n} paths bowed")
    if check and left:
        print("flat label art on:", " ".join(left))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
