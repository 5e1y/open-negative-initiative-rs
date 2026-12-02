#!/usr/bin/env python3
"""Bakes every paper's look into its file, the app solving nothing: a paper is three curves from the window's share to each
layer's dye amount, the dyes' 3x3 crosstalk in density, its floor and the light's primaries, then black and white held.

A data-sheet paper: its Status A curves unmixed through its crosstalk, laid under the window as the enlarger laid it, the
bare film on 0.9 Dmax of its neutral and the window's white on D-min + 0.04 (ISO 6846), each layer offset by the filtration
that prints a grey neutral along the window; its look's crosstalk is the broad-band 3x3 that best stands for the print
through its dyes' spectra under D50 read by the 1931 observer, the curves unmixed through it so a grey keeps the sheet's
densities. The Frontier SP-3000: its measured table's neutral line from its black to its
white, a crosstalk fitted on the 1,440 nodes its measurements constrain, then its greys on Crystal Archive DP II's tone
curve between those ends and its hues turned back by the constant turn its table measures.

Every such paper then lifts its middle tones as ONI Default does (owner's call): its curves read at a share whose odds a
gain raises, black and white held, the gain the one that prints a scene grey where Exposure at +1.5 stops lays it on the
pure inversion; its colour, crosstalk and ends stay its own, the gain kept as the look's `lift` in stops. A look another
script bakes names it and is left as it is: ONI's tones (scripts/oni-papers.py), ONI 1.6's (scripts/oni-16-papers.py)
and the black and white papers (scripts/silver-papers.py).

Run: scripts/paper-looks.py <emulsion-dataset>, which rewrites each paper file's `look` from its `profile` and its sheet's
dye spectra (read by scripts/datasheet-profiles.py), or the Frontier's from its table.
"""
import importlib.util
import json
import re
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
STOCKS = ROOT / "crates/oni-settings/stocks"
SCANNER = ROOT / "crates/oni-pipeline/resources/scanner"

# The look's nodes over the window's share, past either end by half the window.
NODES, LOW, HIGH = 256, -0.5, 1.5
SHARES = np.linspace(LOW, HIGH, NODES)
# The useful range on a paper's neutral and the window shares a grey is weighed at.
WHITE_OVER_DMIN, BLACK_OF_DMAX, SAMPLES = 0.04, 0.9, 33
XYZ_TO_2020 = [[1.7166512, -0.3556708, -0.2533663], [-0.6666844, 1.6164812, 0.0157685], [0.0176399, -0.0427706, 0.9421031]]
SRGB_TO_2020 = [[0.627404, 0.329283, 0.043313], [0.069097, 0.919540, 0.011362], [0.016391, 0.088013, 0.895595]]
IDENTITY = np.eye(3).tolist()
# The finish's colour compression, as the app lays it (`kernel::finish`): past THRESHOLD of Oklab chroma, each colour's
# excess eased by k over WIDTH, lightness and hue kept, k up to MOST. A paper's rest is the k at which its print keeps as
# much of RING's twelve hues' chroma, 0.3 off a mid grey, as its print through its dyes' spectra or its measured table.
THRESHOLD, WIDTH, MOST = 0.10, 0.10, 2.5
TO_LMS = np.array([[0.616688442, 0.360159070, 0.023043294], [0.265140196, 0.635856485, 0.099030234], [0.100150645, 0.204004323, 0.696324677]])
TO_LAB = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099], [0.0259040371, 0.7827717662, -0.8086757660]])
RING = np.radians(np.arange(0, 360, 30))
# Where the pure inversion shows a scene grey, and the light ONI Default prints it at: that share's odds raised by
# +1.5 stops of the film's own, 1.8594 a stop (`scripts/oni-papers.py`).
GREY_SHARE, STOP_ODDS, MIDDLE_LIFT = 1.055 * 0.184 ** (1 / 2.4) - 0.055, 1.8594, 1.5
LUMA = np.array([0.2627, 0.678, 0.0593])
RING_SHARES = np.stack([0.5 + 0.3 * np.cos(RING + d) for d in (0.0, -2 * np.pi / 3, 2 * np.pi / 3)], -1)


class Sheet:
    """A data sheet's curves as amounts over its D-min, each never falling with exposure."""

    def __init__(self, data):
        self.log = np.array(data["log_exposure"], float)
        densities = np.array(data["density_curves"], float)
        self.crosstalk = np.array(data["crosstalk"], float)
        self.floor = densities[0]
        amounts = (densities - self.floor) @ np.linalg.inv(self.crosstalk).T
        self.curves = np.maximum.accumulate(amounts, axis=0)

    def amounts(self, log):
        return np.stack([np.interp(log[..., c], self.log, self.curves[:, c]) for c in range(3)], -1)

    def density(self, log):
        return self.floor + self.amounts(log) @ self.crosstalk.T

    def useful_range(self, offsets):
        """Green's log exposure at the neutral's white end and black end, the layers at `offsets`."""
        neutral = np.maximum.accumulate(self.density(self.log[:, None] + offsets).mean(1))

        def at(target):
            hit = np.nonzero(neutral >= target)[0]
            i = max(int(hit[0]) if len(hit) else len(neutral) - 1, 1)
            low, high = neutral[i - 1], neutral[i]
            f = np.clip((target - low) / (high - low), 0, 1) if high > low else 1.0
            return self.log[0] + (self.log[1] - self.log[0]) * (i - 1 + f)

        return at(neutral[0] + WHITE_OVER_DMIN), at(BLACK_OF_DMAX * neutral[-1])

    def strays(self, offsets):
        white, black = self.useful_range(offsets)
        light = lambda s: 10.0 ** -self.density(black - s * (black - white) + offsets)
        dark, bright = light(0.0), light(1.0)
        seen = np.cbrt((light(np.linspace(0, 1, SAMPLES)[:, None]) - dark) / (bright - dark))
        return np.stack([seen[:, 0] - seen[:, 1], seen[:, 2] - seen[:, 1]], 1).ravel()

    def placed(self):
        """Red's and blue's offsets over green's that keep a grey neutral along the window, by damped Gauss-Newton."""
        at = lambda u: np.array([u[0], 0.0, u[1]])
        squared = lambda r: float(r @ r)
        u = np.zeros(2)
        for _ in range(40):
            r = self.strays(at(u))
            J = np.stack([(self.strays(at(u + np.eye(2)[j] * 1e-3)) - r) / 1e-3 for j in range(2)], 1)
            step = np.linalg.solve(J.T @ J, J.T @ r)
            step *= min(1.0, *(0.5 / np.abs(step[np.abs(step) > 0])))
            if np.all(np.abs(step) < 1e-6):
                break
            for t in 0.5 ** np.arange(30):
                if squared(self.strays(at(u - t * step))) < squared(r):
                    u = u - t * step
                    break
            else:
                break
        offsets = at(u)
        white, black = self.useful_range(offsets)
        return offsets, black, black - white


def cie(name):
    """One of the app's CIE tables on 380 to 780 nm every 5 nm, as `film::cie` holds it."""
    text = (ROOT / "crates/oni-pipeline/src/film/cie.rs").read_text()
    body = re.search(r"pub const " + name + r": \[f64; WAVELENGTHS\] = \[(.*?)\];", text, re.S).group(1)
    return np.array([float(v) for v in body.replace("\n", " ").split(",") if v.strip()])


def eye():
    """Each working channel's weight on each wavelength: the 1931 observer in Rec. 2020 under D50, the viewing light."""
    weights = (np.stack([cie("X"), cie("Y"), cie("Z")], 1) @ np.array(XYZ_TO_2020).T) * cie("D50")[:, None]
    return weights / weights.sum(0)


def ended(light, black, top):
    return np.where(light <= black, 0.0, (light - black) / (top - black))


def fitted(residual, p, rounds):
    """The parameters that minimise the residual's squares, by Levenberg-Marquardt from `p`."""
    lam = 1.0
    for _ in range(rounds):
        r = residual(p)
        J = np.stack([(residual(p + np.eye(len(p))[j] * 1e-4) - r) / 1e-4 for j in range(len(p))], 1)
        JtJ, Jtr = J.T @ J, J.T @ r
        while lam < 1e8:
            step = np.linalg.solve(JtJ + lam * np.diag(np.diag(JtJ) + 1e-9), Jtr)
            if residual(p - step) @ residual(p - step) < r @ r:
                p, lam = p - step, lam / 3
                break
            lam *= 4
        else:
            break
    return p


def broad_band(sheet, amounts, dyes):
    """The 3x3 crosstalk that, a grey's densities kept, best stands for the print through the dyes' spectra: Oklab
    distance x 100 on the window's shares, the spectral print holding the sheet's Status A amounts, each print on its ends."""
    weights, clear, grey = eye(), np.nan_to_num(dyes), amounts @ sheet.crosstalk.T
    g = np.linspace(0, 1, 9)
    s = np.stack(np.meshgrid(g, g, g, indexing="ij"), -1).reshape(-1, 3)
    at = lambda curves, s: np.stack([np.interp(s[..., c], SHARES, curves[:, c]) for c in range(3)], -1)

    def printed(light, curves):
        return ended(light(at(curves, s)), light(at(curves, np.zeros(3))), light(at(curves, np.ones(3))))

    want = oklab(printed(lambda a: 10.0 ** -sheet.floor * ((10.0 ** -(a @ clear.T)) @ weights), amounts))
    mixed = lambda mix: printed(lambda a: 10.0 ** -(sheet.floor + a @ mix.T), grey @ np.linalg.inv(mix).T)
    residual = lambda p: (oklab(mixed(p.reshape(3, 3))) - want).ravel() * 100
    mix = fitted(residual, sheet.crosstalk.ravel(), 80).reshape(3, 3)
    errors = np.linalg.norm(residual(mix.ravel()).reshape(-1, 3), axis=1)
    # A dye's unit is free, its curve taking it back: each its own channel's density of 1, so BROAD_BAND scales its side reads alone.
    return mix / np.diag(mix), {"median": round(float(np.median(errors)), 3), "p90": round(float(np.percentile(errors, 90)), 3)}


def ring_chromas(light):
    """The ring's Oklab chromas under `light`, a print's light of the window's shares laid between its ends, as the app's finish reads them."""
    black, white = light(np.zeros(3)), light(np.ones(3))
    lab = np.cbrt(((light(RING_SHARES) - black) / (white - black)) @ TO_LMS.T) @ TO_LAB.T
    return np.hypot(lab[:, 1], lab[:, 2])


def compressed(c, k):
    excess = c - THRESHOLD
    return np.where((k > 0) & (excess > 0), THRESHOLD + excess / (1.0 + k * np.maximum(excess, 0) / WIDTH), c)


def compression_rest(printed, target):
    """The compression at which the ring's `printed` chromas keep as much chroma as `target`'s, by bisection: none where
    they keep less already, MOST where even it keeps more."""
    want = target.mean()
    if compressed(printed, 0.0).mean() <= want:
        return 0.0
    if compressed(printed, MOST).mean() > want:
        return MOST
    low, high = 0.0, MOST
    for _ in range(50):
        mid = 0.5 * (low + high)
        low, high = (mid, high) if compressed(printed, mid).mean() > want else (low, mid)
    return 0.5 * (low + high)


def rests(light, k):
    """The finish a paper rests on: its compression, and the light its print lays on the window's black and white."""
    return {"compression": round(float(k), 4), "black": [round(float(v), 6) for v in light(np.zeros(3))], "white": [round(float(v), 6) for v in light(np.ones(3))]}


def look_light(curves, mix, floor, primaries):
    return lambda s: (10.0 ** -(floor + np.stack([np.interp(s[..., c], SHARES, curves[:, c]) for c in range(3)], -1) @ mix.T)) @ primaries.T


def sheet_look(data, dyes):
    sheet = Sheet(data)
    offsets, black, latitude = sheet.placed()
    log = black + offsets - latitude * SHARES[:, None]
    amounts = sheet.amounts(log)
    mix, figures = broad_band(sheet, amounts, dyes)
    grey = amounts @ sheet.crosstalk.T
    weights, clear = eye(), np.nan_to_num(dyes)
    spectral = lambda s: 10.0 ** -sheet.floor * ((10.0 ** -(np.stack([np.interp(s[..., c], SHARES, amounts[:, c]) for c in range(3)], -1) @ clear.T)) @ weights)
    # A grey keeps the sheet's densities through the crosstalk, each layer's amount never rising with the share.
    curves = np.minimum.accumulate(grey @ np.linalg.inv(mix).T, axis=0)
    light = look_light(curves, mix, sheet.floor, np.eye(3))
    k = compression_rest(ring_chromas(light), ring_chromas(spectral))
    print(f"  broad band against the dyes' spectral print: {figures}; its compression rest {k:.3f}")
    return {
        "axis": [LOW, HIGH],
        "curves": [[round(float(v), 7) for v in row] for row in curves],
        "crosstalk": [[round(float(v), 7) for v in row] for row in mix],
        "floor": sheet.floor.tolist(),
        "primaries": IDENTITY,
        "latitude": round(float(latitude), 7),
        "filtration": [round(float(v), 4) for v in (offsets.max() - offsets) * 100.0],
        "rests": rests(light, k),
    }


class Table:
    """The Frontier's measured table: display sRGB code over each channel's density above its base."""

    def __init__(self):
        meta = json.loads((SCANNER / "frontier.json").read_text())
        self.n = meta["render"]["nodes"]
        self.lo, self.hi = meta["render"]["densityRange"]
        self.reach = np.array(meta["render"]["reached"])
        raw = np.fromfile(SCANNER / "frontier.cube", dtype="<f4").reshape(self.n, self.n, self.n, 4)
        self.cube = raw[..., :3].astype(float)

    def code(self, x):
        u = np.clip((x - self.lo) / (self.hi - self.lo), 0, 1) * (self.n - 1)
        i = np.minimum(np.floor(u).astype(int), self.n - 2)
        f = u - i
        out = 0
        for db in (0, 1):
            for dg in (0, 1):
                for dr in (0, 1):
                    w = (f[..., 2] if db else 1 - f[..., 2]) * (f[..., 1] if dg else 1 - f[..., 1]) * (f[..., 0] if dr else 1 - f[..., 0])
                    out = out + w[..., None] * self.cube[i[..., 2] + db, i[..., 1] + dg, i[..., 0] + dr]
        return out

    def constrained(self, x):
        """The nodes every measurement reads: inside the reach, the channels within 0.6 of one another."""
        inside = np.all((x >= self.reach[0] - 1e-9) & (x <= self.reach[1] + 1e-9), -1)
        return inside & (x.max(-1) - x.min(-1) < 0.6)

    def neutral(self, greens):
        """Per green density, the red and blue densities where the table prints red, green and blue alike."""
        rb = np.stack([greens, greens], -1).astype(float)
        for _ in range(60):
            x = np.stack([rb[:, 0], greens, rb[:, 1]], -1)
            c = self.code(x)
            res = np.stack([c[:, 0] - c[:, 1], c[:, 2] - c[:, 1]], -1)
            J = np.zeros((len(greens), 2, 2))
            for j, k in ((0, 0), (1, 2)):
                moved = x.copy()
                moved[:, k] += 1e-3
                cm = self.code(moved)
                J[:, :, j] = (np.stack([cm[:, 0] - cm[:, 1], cm[:, 2] - cm[:, 1]], -1) - res) / 1e-3
            rb -= np.clip(np.linalg.solve(J + 1e-9 * np.eye(2), res[..., None])[..., 0], -0.2, 0.2)
        return rb


def decoded(code):
    code = np.clip(code, 0, 1)
    return np.where(code <= 0.04045, code / 12.92, ((code + 0.055) / 1.055) ** 2.4)


def oklab(lin2020):
    to_709 = np.linalg.inv(np.array(SRGB_TO_2020))
    lin = np.clip(lin2020 @ to_709.T, 0, 1)
    m1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]])
    m2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099], [0.0259040371, 0.7827717662, -0.8086757660]])
    return np.cbrt(lin @ m1.T) @ m2.T


# The paper whose grey the Frontier prints its tones on, its own colour, ends and latitude kept, and that tone's slope
# at the print's grey, 18 % of light, eased by SOFTER on two arcs of odds, its black and white held.
TONE = "fujifilm-crystal-archive-digital-dpii"
SOFTER, PRINT_GREY = 0.9, 0.184


def turned(v, grey, s):
    """`v` turned about `grey` at slope `s` there on two arcs of odds, 0 and 1 held, as Lighting's Contrast turns a share."""
    arc = lambda t, a: a * t / (1.0 + (a - 1.0) * t)
    low = grey * arc(np.clip(v / grey, 0, 1), 1.0 / s)
    high = grey + (1 - grey) * arc(np.clip((v - grey) / (1 - grey), 0, 1), s)
    return np.where((v <= 0) | (v >= 1), v, np.where(v < grey, low, high))


def toned(black, white, look):
    """TONE's grey as its print shows it, the light of equal shares between its black and its white, softened by
    SOFTER, laid between the densities `black` at the window's share 0 and `white` at its share 1."""
    curves, mix = np.array(look["curves"]), np.array(look["crosstalk"])
    light = look_light(curves, mix, np.array(look["floor"]), np.array(look["primaries"]))(np.repeat(SHARES[:, None], 3, 1))
    y = light @ np.array([0.2627, 0.678, 0.0593])
    at = lambda s: np.interp(s, SHARES, y)
    shown = turned((y - at(0.0)) / (at(1.0) - at(0.0)), PRINT_GREY, SOFTER)
    low, high = 10.0 ** -black, 10.0 ** -white
    return np.minimum.accumulate(-np.log10(np.maximum(low + shown * (high - low), 1e-6)))


# The turn of the Frontier's hues about the grey its table measures, every lightness alike (about a third of its hue's
# error against the pure inversion): taken back by a 3 x 3 on its light, rows summing to 1 so a grey stays, in its primaries.
HUE_TURN = -7.0


def turned_hues(light):
    """The 3 x 3 on a print's linear Rec. 2020 `light`, rows summing to 1, that best turns its Oklab hues by HUE_TURN."""
    lab = oklab(light)
    c, h = np.hypot(lab[:, 1], lab[:, 2]), np.arctan2(lab[:, 2], lab[:, 1]) + np.radians(HUE_TURN)
    want = np.stack([lab[:, 0], c * np.cos(h), c * np.sin(h)], -1)
    matrix = lambda p: np.eye(3) + np.array([[p[0], p[1], -p[0] - p[1]], [p[2], p[3], -p[2] - p[3]], [p[4], p[5], -p[4] - p[5]]])
    p = fitted(lambda p: (oklab(light @ matrix(p).T) - want).ravel() * 100, np.zeros(6), 40)
    return matrix(p)


def frontier_look(tone):
    table = Table()
    # Its neutral line between 0.15 D, under which it prints black, and its reach; held outside.
    greens = np.linspace(0.15, table.reach[1][1], 163)
    rb = table.neutral(greens)
    off = rb - greens[:, None]
    grey_code = table.code(np.stack([rb[:, 0], greens, rb[:, 1]], -1)).mean(1)
    white = float(greens[np.argmax(grey_code)])
    to_2020 = np.array(SRGB_TO_2020)
    primaries = to_2020

    def densities(s):
        g = np.clip(s, 0, 1) * white
        return np.stack([g[..., 0] + np.interp(g[..., 0], greens, off[:, 0]), g[..., 1], g[..., 2] + np.interp(g[..., 2], greens, off[:, 1])], -1)

    def shares(x):
        out = []
        for c, o in ((0, off[:, 0]), (1, np.zeros(len(greens))), (2, off[:, 1])):
            xs = greens + o
            order = np.argsort(xs)
            out.append(np.interp(x[..., c], xs[order], greens[order]) / white)
        return np.stack(out, -1)

    grey = -np.log10(np.maximum(decoded(table.code(densities(np.repeat(SHARES[:, None], 3, 1)))).mean(1), 1e-6))
    # A grey never prints darker on a thinner window's share: the table's noise near its black is held.
    grey = np.minimum.accumulate(grey)
    # Its greys on TONE's curve between its own black and white, fitted first on its table's so its colour stays its own.
    tone = toned(grey[np.searchsorted(SHARES, 0.0)], grey[np.searchsorted(SHARES, 1.0)], tone)

    def printed(mix, s):
        curves = np.linalg.solve(mix, np.stack([grey] * 3)).T
        amounts = lambda s: np.stack([np.interp(s[..., c], SHARES, curves[:, c]) for c in range(3)], -1)
        light = lambda a: (10.0 ** -(a @ mix.T)) @ primaries.T
        black, top = light(amounts(np.zeros(3))), light(amounts(np.ones(3)))
        return ended(light(amounts(s)), black, top), curves

    def measured(x):
        light = lambda x: decoded(table.code(x)) @ to_2020.T
        ends = densities(np.array([[0.0] * 3, [1.0] * 3]))
        return ended(light(x), light(ends[0]), light(ends[1]))

    axis = np.linspace(table.lo, table.hi, table.n)
    nodes = np.stack(np.meshgrid(axis, axis, axis, indexing="ij"), -1).reshape(-1, 3)[:, ::-1]
    nodes = nodes[table.constrained(nodes)]
    s_nodes, want = shares(nodes), oklab(measured(nodes))
    residual = lambda p: (oklab(printed(p.reshape(3, 3), s_nodes)[0]) - want).ravel() * 100
    p = fitted(residual, np.eye(3).ravel(), 80)
    mix = p.reshape(3, 3) / p.reshape(3, 3)[1, 1]
    grey = tone
    primaries = turned_hues(look_light(printed(mix, s_nodes)[1], mix, np.zeros(3), to_2020)(s_nodes)) @ to_2020
    table_light = lambda s: decoded(table.code(densities(s).reshape(-1, 3))).reshape(np.shape(s)) @ to_2020.T
    light = look_light(printed(mix, s_nodes)[1], mix, np.zeros(3), primaries)
    k = compression_rest(ring_chromas(light), ring_chromas(table_light))
    print(f"Frontier: its compression rest {k:.3f}")
    got, curves = printed(mix, s_nodes)
    errors = np.linalg.norm(oklab(got) - want, axis=1) * 100
    figures = {"nodes": int(len(nodes)), "median": round(float(np.median(errors)), 3), "p90": round(float(np.percentile(errors, 90)), 3), "max": round(float(errors.max()), 3)}
    print(f"Frontier: white at {white:.3f} D green, against its table on the measured nodes {figures}")
    look = {
        "axis": [LOW, HIGH],
        "curves": [[round(float(v), 7) for v in row] for row in curves],
        "crosstalk": mix.tolist(),
        "floor": [0.0, 0.0, 0.0],
        "primaries": [[round(float(v), 7) for v in row] for row in primaries],
        "latitude": round(white, 7),
        "rests": rests(light, k),
    }
    look["provenance"] = {
        "table": "crates/oni-pipeline/resources/scanner/frontier.cube",
        "baked": "scripts/paper-looks.py",
        "measured": ["the SP-3000's printed colours over the synthetic negatives' densities, frontier.cube"],
        "inferred": ["the crosstalk, fitted on the nodes every measurement reads; Oklab distance x 100 to the table there"],
        "figures": figures,
        "neutral": {
            "white": round(white, 7),
            "green": [round(float(v), 7) for v in greens],
            "red": [round(float(v), 7) for v in rb[:, 0]],
            "blue": [round(float(v), 7) for v in rb[:, 1]],
        },
    }
    return look


def odds_lifted(s, gain):
    """Each share's odds raised by `gain`, 0 and 1 held, carried on past either end along the slope it reaches there."""
    inside = gain * s / (1.0 + (gain - 1.0) * np.clip(s, 0.0, 1.0))
    return np.where(s < 0, gain * s, np.where(s > 1, 1.0 + (s - 1.0) / gain, inside))


def middle_lifted(look):
    """`look` with its curves read at shares lifted by the gain that prints a scene grey where ONI Default prints it."""
    curves = np.array(look["curves"])
    light = lambda c, s: look_light(c, np.array(look["crosstalk"]), np.array(look["floor"]), np.array(look["primaries"]))(np.full(3, s))
    resampled = lambda gain: np.stack([np.interp(odds_lifted(SHARES, gain), SHARES, curves[:, c]) for c in range(3)], -1)
    grey = lambda c: float(ended(light(c, GREY_SHARE), light(c, 0.0), light(c, 1.0)) @ LUMA)
    gain = STOP_ODDS ** MIDDLE_LIFT
    target = float(decoded(np.array(gain * GREY_SHARE / (1.0 + (gain - 1.0) * GREY_SHARE))))
    low, high = 0.0, 6.0
    for _ in range(60):
        stops = 0.5 * (low + high)
        low, high = (stops, high) if grey(resampled(STOP_ODDS ** stops)) < target else (low, stops)
    stops = 0.5 * (low + high)
    print(f"  middle tones lifted by {stops:.3f} stops, a scene grey printed at {grey(resampled(STOP_ODDS ** stops)):.4f} ({target:.4f})")
    return {**look, "curves": [[round(float(v), 7) for v in row] for row in resampled(STOP_ODDS ** stops)], "lift": round(stops, 4)}


def write(path, paper):
    text = json.dumps(paper, indent=1, ensure_ascii=False) + "\n"
    path.write_text(text)


def datasheets(dataset):
    """scripts/datasheet-profiles.py, reading the emulsion dataset at `dataset`."""
    spec = importlib.util.spec_from_file_location("datasheet_profiles", ROOT / "scripts/datasheet-profiles.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.STOCK = {s["id"]: s for s in json.loads((Path(dataset) / "export/filmstocks.json").read_text())["stocks"]}
    return module


def baked_here(paper):
    """Whether this script bakes `paper`'s look: a colour data sheet's, a new one's still lookless, or the Frontier's; a
    look another script baked (ONI's tones, ONI 1.6's papers, the black and white papers) names it and is left as it is."""
    baked = paper.get("look", {}).get("provenance", {}).get("baked", "scripts/paper-looks.py")
    return paper.get("oni") == "paper" and baked == "scripts/paper-looks.py"


def main():
    sheets = datasheets(sys.argv[1])
    sheet_of = lambda paper: sheet_look(paper["profile"]["data"], sheets.paper_dyes(sheets.STOCK[paper["profile"]["provenance"]["dataset_id"]])[0])
    print(f"{TONE}, the Frontier's tone, unlifted:")
    tone = sheet_of(json.loads((STOCKS / f"{TONE}.json").read_text()))
    for path in sorted(p for p in STOCKS.glob("*.json") if not p.name.startswith(".")):
        paper = json.loads(path.read_text())
        if not baked_here(paper):
            continue
        if "profile" in paper:
            print(f"{paper['name']}:")
            paper["look"] = middle_lifted(sheet_of(paper))
            print(f"{paper['name']}: latitude {paper['look']['latitude']:.3f}, filtration {paper['look']['filtration']} CC")
        else:
            paper.pop("frontier", None)
            paper["look"] = middle_lifted(frontier_look(tone))
        write(path, paper)


if __name__ == "__main__":
    main()
