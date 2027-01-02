#!/usr/bin/env python3
"""ONI's own papers (owner's call): a tone curve on the window's share, neutral, no crosstalk, its light the sRGB code's,
so a paper shows the pure inversion through its curve and nothing else. ONI Flat, the curve none, is no paper at all.

ONI Default is the owner's drawing, a cubic Bezier from (0, 0) to (1, 1), its second handle moved so a scene grey's
share lands where Exposure at +1.5 stops lays it on the pure inversion. ONI Shadows deepens its shadows under that grey,
ONI Highlights brightens its lights over it, the grey and the other side kept.

Run: scripts/oni-papers.py, which writes crates/oni-settings/stocks/oni-{default,shadows,highlights}.json."""
import json, math, os

NODES = 256
AXIS = (0.0, 1.5)
# The light under the window's black the paper prints, so its density stays finite: 4 of density.
FLOOR_LIGHT = 1e-4
# Where the pure inversion shows a scene grey, and where Exposure at +1.5 stops lays it there: each stop multiplies a
# share's odds by 1.8594, as the film's own stop lays them on a grey (measured on the app's render).
GREY_SHARE = 1.055 * 0.184 ** (1 / 2.4) - 0.055
STOP_ODDS = 1.8594
LIFTED = STOP_ODDS ** 1.5 * GREY_SHARE / (1 + (STOP_ODDS ** 1.5 - 1) * GREY_SHARE)
# The owner's handles, the second moved to lay the grey on LIFTED; how far Shadows and Highlights bend.
HANDLES = ((0.12, 0.06), (0.41, 0.945))
BEND = 0.9

ROOT = os.path.join(os.path.dirname(__file__), '..', 'crates', 'oni-settings', 'stocks')


def bezier(u):
    """The owner's curve at share u inside the window, its x(t) found by halving."""
    (x1, y1), (x2, y2) = HANDLES
    at = lambda t, a, b: 3 * (1 - t) ** 2 * t * a + 3 * (1 - t) * t * t * b + t ** 3
    lo, hi = 0.0, 1.0
    for _ in range(60):
        t = 0.5 * (lo + hi)
        lo, hi = (t, hi) if at(t, x1, x2) < u else (lo, t)
    return at(0.5 * (lo + hi), y1, y2)


def default(u):
    if u <= 1.0:
        return bezier(u)
    slope = (1.0 - bezier(1.0 - 1e-4)) / 1e-4
    return 1.0 + slope * (u - 1.0)


def shadows(u):
    """Under the grey, its share v of the way from black bent down by BEND v (1 - v)^2: slope 1 - BEND at black, the
    grey's own at the grey."""
    c = default(u)
    if c >= LIFTED:
        return c
    v = c / LIFTED
    return LIFTED * (v - BEND * v * (1 - v) ** 2)


def highlights(u):
    """Over the grey, its share v of the way to white bent up by BEND v^2 (1 - v), the grey's slope kept; past the white
    on along its own."""
    c = default(u)
    if c <= LIFTED:
        return c
    if c >= 1.0:
        return 1.0 + (1.0 - BEND) * (c - 1.0)
    v = (c - LIFTED) / (1 - LIFTED)
    return LIFTED + (1 - LIFTED) * (v + BEND * v * v * (1 - v))


def decoded(code):
    return code / 12.92 if code <= 0.04045 else ((code + 0.055) / 1.055) ** 2.4


def look(curve, name):
    """Each node's dye amount: the density whose light, laid from the window's black on pure black, is the code's."""
    curves = []
    for i in range(NODES):
        u = AXIS[0] + (AXIS[1] - AXIS[0]) * i / (NODES - 1)
        light = FLOOR_LIGHT + (1 - FLOOR_LIGHT) * max(decoded(curve(u)), 0.0)
        a = round(-math.log10(light), 7)
        curves.append([a, a, a])
    identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
    # The log exposure a share spans at the grey, sRGB's slope there.
    latitude = round(2.4 / (math.log(10) * GREY_SHARE), 6)
    # Every paper but ONI Default lays Colour sauce and Hue bands.
    sauce = {} if name == 'ONI Default' else {'sauce': 1.0}
    return {
        'axis': list(AXIS), 'curves': curves, 'crosstalk': identity, 'floor': [0.0, 0.0, 0.0], 'primaries': identity,
        'latitude': latitude, 'rests': {'compression': 0.0, **sauce, 'black': [0.0, 0.0, 0.0], 'white': [1.0, 1.0, 1.0]},
        'provenance': {'baked': 'scripts/oni-papers.py', 'curve': name, 'handles': [list(h) for h in HANDLES], 'bend': BEND,
                       'grey': [round(GREY_SHARE, 6), round(LIFTED, 6)]},
    }


for key, name, curve in [('oni-default', 'ONI Default', default), ('oni-shadows', 'ONI Shadows', shadows), ('oni-highlights', 'ONI Highlights', highlights)]:
    paper = {'oni': 'paper', 'format': 1, 'key': key, 'name': name, 'brand': 'ONI', 'look': look(curve, name)}
    with open(os.path.join(ROOT, key + '.json'), 'w') as f:
        f.write(json.dumps(paper, indent=1, ensure_ascii=False) + '\n')
    probe = [0.05, 0.1, 0.18, 0.32, GREY_SHARE, 0.6, 0.7, 0.8, 0.9]
    print(f'{name:15}', ' '.join(f'{curve(u):.3f}' for u in probe))
print('share          ', ' '.join(f'{u:.3f}' for u in [0.05, 0.1, 0.18, 0.32, GREY_SHARE, 0.6, 0.7, 0.8, 0.9]))
