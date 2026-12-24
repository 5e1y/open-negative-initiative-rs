#!/usr/bin/env python3
"""Each virtual negative develops its own sheet's tone over a photo's whole range, black, grey and white in one place for all.

A film's sheet tells how fast its density leaves a grey's; its family's mean tells the same of a film of no character.
Their ratio `k` at each light, softened as a print on RA-4 paper softens it (`POWER`), scales the logit of the screen's
code of that light about a grey's: over 1 the shadows deepen and the lights rise, under 1 they come nearer the grey, and
neither end moves, whatever the camera's range. Every colour negative, cine included, is read against the photographic
films' mean; a black and white film against its own family's, at the development its maker calls normal
(`film-tones.json`, `silver`), a slide keeping its curves.

A colour film's grey takes the tint its sheet's three curves give it read by a scanner (`scanned`), less the mean of what the
makers' films take, so a film of no character stays neutral. It is laid after the couplers' fit, which would undo it.

The layers' departures from one another are `tone`'s, the curve as fitted, so the bake runs again on itself. A contrast of
its own would move a colour film's colours: its six couplers are fitted again so a chart of 123 colours keeps the ones it
had on the curves and couplers before (`former`, on `film-tones.json`'s `former_mean` and `couplers`). The densities at no light and at the
sensor's white are laid back on each film's `reference`, so a photo stored on it keeps its window. A sheet starting less than 2.7 log under a grey
is held at its first density down to there, or the shadows below it would clip.

Run: scripts/film-tones.py [power, for a trial], numpy and scipy installed, then rebuild. `--out FOLDER` writes the files there.
"""
import json
import os
import subprocess
import sys
import tempfile
from multiprocessing import Pool
from pathlib import Path

# One thread a film: each of the pool's fits on its own core.
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
import numpy as np
from scipy.optimize import least_squares

ROOT = Path(__file__).resolve().parent.parent
STOCKS = ROOT / "crates/oni-settings/stocks"
TABLE = json.loads((ROOT / "scripts/film-tones.json").read_text())
COLOUR, CINE, SILVER = "colour-negative", "cine-negative", "black-and-white"
# The light a scene grey lays and the sensor's saturation, as `film::GREY` and `film::saturation` hold them.
GREY, SATURATION = 0.184, 2.0 ** 0.48
WHITE = float(np.log10(SATURATION / GREY))
POWER = 0.8
# Vision3 sheets place their grey a quarter of a log under the exposure the maker meters; Verita's stands on it.
CINE_SHIFT, METERED = 0.25, {"kodak-verita200d"}
# A sheet's printed line wavers by a pixel: its slope is read through this much log exposure.
SMOOTHING = 0.06
# How much a balanced ramp's grey weighs beside a colour of the chart in the couplers' fit.
BALANCED = 3.0
# The code's logit is held past these shares, or the last stop before each end would run away.
SHOULDER = 0.05
# Past the white, where a saturated colour alone exposes a layer, the slope comes back to the screen's in this much log.
RECOVERY = 0.1
LOWEST = -2.7
# A grey's tint is laid whole on a grey and eases off with this spread of log exposure: a sheet's ends are its least sure part.
TINTED = 0.8
GRID = np.arange(-4.0, 3.2, 0.01)
OFF = ~np.eye(3, dtype=bool)
REC2020_TO_XYZ = np.array([[0.636958048, 0.144616904, 0.168880975], [0.262700212, 0.677998072, 0.0593017165], [0.0, 0.028072693, 1.06098506]])
XYZ_TO_LMS = np.array([[0.8189330101, 0.3618667424, -0.1288597137], [0.0329845436, 0.9293118715, 0.0361456387], [0.0482003018, 0.2643662691, 0.633851707]])
LMS_TO_OKLAB = np.array([[0.2104542553, 0.793617785, -0.0040720468], [1.9779984951, -2.428592205, 0.4505937099], [0.0259040371, 0.7827717662, -0.808675766]])


def code(light):
    light = np.asarray(light, dtype=float)
    return np.where(light <= 0.0031308, 12.92 * light, 1.055 * np.abs(light) ** (1 / 2.4) - 0.055)


def decoded(share):
    share = np.clip(share, 0, 1)
    return np.where(share <= 0.04045, share / 12.92, ((share + 0.055) / 1.055) ** 2.4)


def eased(t):
    return t * t * (3 - 2 * t)


def identity(le):
    """The screen's code of the light over the saturation at log exposure `le` about a grey."""
    return code(10.0 ** (np.asarray(le) - WHITE))


def logit(share):
    return np.log(share / (1 - share))


def at_white(le, curves):
    return np.array([np.interp(WHITE, le, curves[:, c]) for c in range(curves.shape[1])])


def blocks(stock):
    """Each virtual film of a stock file, its pushes included: (the key its file names, its block)."""
    own = [(stock["key"], stock.get("film"))] + [(d["key"], d.get("film")) for d in stock.get("developments", [])]
    return [(k, b) for k, b in own if b and not b.get("neutral")]


def smoothed(le, density):
    """A sheet's printed line on `GRID`, its pixels' waver averaged."""
    reach = np.arange(-40, 41)
    weight = np.exp(-0.5 * (reach * 0.01 / SMOOTHING) ** 2)
    return np.convolve(np.pad(np.interp(GRID, le, density), 40, mode="edge"), weight / weight.sum(), "valid")


def metered(key, kind, le):
    """A sheet's log exposure about the grey its maker meters."""
    return le - CINE_SHIFT if kind == CINE and key not in METERED else le


def from_grey(key, kind, block):
    """A film's density over its grey's on `GRID`, as its sheet, or its maker's normal development, draws it."""
    data = block["profile"]["data"]
    le = np.array(data["log_exposure"])
    if kind == SILVER:
        normal = TABLE["silver"][key]
        density = np.array(data["density_curve"], dtype=float)
        if "density" in normal:
            le, density = np.array(normal["log_exposure"]), np.array(normal["density"])
    else:
        sheet = np.array(data["sheet_density_curves"], dtype=float)
        density = (sheet - sheet.min(0)).mean(1)
    line = smoothed(metered(key, kind, le), density)
    line -= np.interp(0.0, GRID, line)
    if kind == SILVER:
        two = 2 * np.log10(2)
        line *= TABLE["silver"][key]["gamma"] * 2 * two / (np.interp(two, GRID, line) - np.interp(-two, GRID, line))
    return line


def toned(line, mean, power):
    """The window's share a grey develops along `GRID`, its two ends and a grey's place held."""
    slope = lambda v: np.interp(0.15, GRID, v) - np.interp(-0.15, GRID, v)
    near = np.clip(np.abs(GRID) / 0.15, 0, 1) ** 2
    ratio = np.divide(line, mean, out=np.ones_like(line), where=np.abs(mean) > 1e-3)
    k = np.maximum(slope(line) / slope(mean) * (1 - near) + ratio * near, 0.05) ** power
    screen, grey = identity(GRID), identity(0.0)
    reach = logit(np.clip(screen, SHOULDER, 1 - SHOULDER)) - logit(grey)
    share = 1 / (1 + np.exp(-(logit(np.clip(screen, 1e-9, 1 - 1e-9)) + (k - 1) * reach)))
    over = screen >= 1 - 1e-6
    first = np.argmax(over)
    rise = np.exp(-(k[first] - 1) * (logit(1 - SHOULDER) - logit(grey)))
    slope = np.gradient(screen, GRID) * (1 + (rise - 1) * np.exp(-(GRID - WHITE) / RECOVERY))
    past = np.cumsum(np.where(over, slope, 0)) * (GRID[1] - GRID[0])
    return np.where(over, screen[first] + past - past[first], share)


def scanned(key, kind, block, share):
    """What a scanner's reading leaves of a grey's tint: each layer's `share` less the three's mean, on `GRID`. Each channel's
    bare film is set on black and its grey on grey, so a layer reads the grey its own density over its grey's stands for."""
    data = block["profile"]["data"]
    le = metered(key, kind, np.array(data["log_exposure"]))
    sheet = np.array(data["sheet_density_curves"], dtype=float)
    layers = np.stack([smoothed(le, line) for line in (sheet - sheet.min(0)).T], 1)
    of_grey = layers / np.array([np.interp(0.0, GRID, line) for line in layers.T])
    mean = np.maximum.accumulate(of_grey.mean(1)) + 1e-6 * np.arange(len(GRID))
    read = np.stack([np.interp(np.interp(line, mean, GRID), GRID, share) for line in of_grey.T], 1)
    return read - read.mean(1, keepdims=True)


def lengthened(block):
    """The profile held at its first densities down to `LOWEST`, on its own step."""
    data = block["profile"]["data"]
    le = data["log_exposure"]
    step = (le[-1] - le[0]) / (len(le) - 1)
    more = int(np.ceil(max(0.0, le[0] - LOWEST) / step - 1e-6))
    if more <= 0:
        return
    data["log_exposure"] = [round(le[0] - step * i, 6) for i in range(more, 0, -1)] + le
    for held in [k for k in ("density_curve", "density_curves", "sheet_density_curves") if data.get(k)]:
        data[held] = [data[held][0]] * more + data[held]
    for held in [k for k in ("tone", "curves") if k in block]:
        block[held] = [block[held][0]] * more + block[held]


def departures(le, tone):
    """What each layer's share of its window departs from the three's mean."""
    low = tone.min(0)
    share = (tone - low) / (at_white(le, tone) - low)
    return share - share.mean(1, keepdims=True)


def tinted(le, curves, tint):
    """`curves` with a grey's `tint` laid over them, a share of each layer's window, none falling."""
    low = curves.min(0)
    laid = curves + np.stack([np.interp(le, GRID, line) for line in tint.T], 1) * (at_white(le, curves) - low)
    return np.maximum.accumulate(np.maximum(laid, low), 0) + 1e-7 * np.arange(len(le))[:, None]


def layered(le, tone, share, floor, white):
    """The layers' densities: the grey's new share, each layer's departure following its slope, its two ends held."""
    grey = np.interp(le, GRID, share)
    steeper = np.clip(np.gradient(grey, le) / np.gradient(identity(le), le), 0.5, 1.5)
    up = grey[:, None] + departures(le, tone) * steeper[:, None]
    up -= up.min(0)
    up = np.maximum.accumulate(up / at_white(le, up), 0) + 1e-7 * np.arange(len(le))[:, None]
    return floor + up * (white - floor)


def former(le, tone, mean):
    """The curves the couplers of the table were laid on: `tone`'s departure from its family's mean over the screen's code."""
    out = np.empty_like(tone)
    top = np.interp(WHITE, mean["log_exposure"], mean["density"])
    average = np.interp(le, mean["log_exposure"], np.array(mean["density"]) / top)
    for c in range(3):
        low, white = tone[:, c].min(), np.interp(WHITE, le, tone[:, c])
        out[:, c] = np.maximum.accumulate(low + (identity(le) + (tone[:, c] - low) / (white - low) - average) * (white - low))
    return out


def developed(exposure, le, curves, couplers):
    """Each layer's window share a chart's pixels develop, and the least step its inhibited exposure rises by."""
    density = curves - curves.min(0)
    shifted = le[:, None] - density @ couplers
    log = np.log10(np.maximum(exposure, 0) + 1e-10)
    first = np.stack([np.interp(log[:, c], le, density[:, c]) for c in range(3)], 1)
    inhibited = log - first @ couplers
    out = np.stack([np.interp(inhibited[:, c], shifted[:, c], density[:, c]) for c in range(3)], 1)
    return out / at_white(le, density), np.diff(shifted, axis=0).min()


def oklab(share):
    return np.cbrt(decoded(share) @ (XYZ_TO_LMS @ REC2020_TO_XYZ).T) @ LMS_TO_OKLAB.T


def seen(share):
    """The colours of a chart ending on a ramp of greys, its middle one first: as they stand, then the ramp's once its
    middle one is balanced, as a daylight scene on a tungsten film is by a hand."""
    greys = share[-len(TABLE["greys"]):]
    balanced = oklab(greys + greys[0, 1] - greys[0])[:, 1:] * BALANCED
    return np.concatenate([oklab(share)[:, 1:], balanced]) * 100


def fitted(job):
    """The couplers under which `curves` give a chart the colours `was` gave it, no layer near folding."""
    key, exposure, le, was, curves, held = job
    start = np.array(TABLE["couplers"][key], dtype=float)
    want = seen(developed(exposure, le, was, start)[0])
    floor = max(0.006, 0.25 * (le[1] - le[0]))

    def off(terms):
        couplers = start.copy()
        couplers[OFF] = terms
        share, step = developed(exposure, le, curves, couplers)
        return (seen(share) - want).ravel(), step, terms - start[OFF]

    def cost(terms):
        colours, step, moved = off(terms)
        return np.concatenate([colours, [max(0.0, floor - step) * 3e4], moved * 0.15])

    terms = least_squares(cost, start[OFF], bounds=(-1.5, 1.5), diff_step=1e-3, max_nfev=40).x
    # The file's own couplers stay while they fit as well: 200T's floor is flat, a hair on its curves moves its reds far along it.
    own = np.array(held, dtype=float)[OFF]
    if (cost(own) ** 2).sum() < 1.01 * (cost(terms) ** 2).sum():
        terms = own
    couplers = start.copy()
    couplers[OFF] = np.round(terms, 4)
    colours, step, _ = off(couplers[OFF])
    return key, couplers.tolist(), float(np.hypot(*colours.reshape(-1, 2).T)[: len(TABLE["chart"])].mean()), float(step)


def exposures():
    """What the chart exposes each film's layers to, from the engine, by film key."""
    with tempfile.TemporaryDirectory() as folder:
        chart = np.array(TABLE["chart"] + TABLE["greys"], dtype="<f4")
        source = Path(folder) / "chart"
        source.write_bytes(f"{len(chart)} 1\n".encode() + chart.tobytes())
        subprocess.run(["cargo", "run", "-q", "-p", "oni-pipeline", "--example", "film_exposures", "--", str(source), folder], cwd=ROOT, check=True)
        read = lambda p: np.frombuffer(p.read_bytes().split(b"\n", 1)[1], "<f4").reshape(-1, 3).astype(float)
        return {p.stem: read(p) for p in Path(folder).glob("*.f32")}


def references(folder, names):
    """Each film's reference as the engine derives it from the files of `folder`, by film key."""
    run = ["cargo", "run", "-q", "-p", "oni-pipeline", "--example", "stock_references", "--"] + [str(folder / n) for n in names]
    derived = json.loads(subprocess.run(run, cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    return {key: r for of in derived.values() for key, r in of.items()}


def settled(block, derived):
    """`block`'s curves stretched so its white lands on its reference; how far it was. A film with none takes `derived`."""
    held = block.setdefault("reference", {k: [float(str(np.float32(v))) for v in derived[k]] for k in ("stops", "black", "white")})
    black, white, now = (np.array(v) for v in (held["black"], held["white"], derived["white"]))
    curves = np.array(block["curves"])
    floor = curves.min(0)
    block["curves"] = [[round(float(v), 7) for v in row] for row in floor + (curves - floor) * (white - black) / (now - black)]
    return max(np.abs(np.array(derived[k]) - held[k]).max() for k in ("stops", "black", "white"))


def write(out, files):
    for path, stock in files:
        (out / path.name).write_text(json.dumps(stock, indent=1, ensure_ascii=False) + "\n")


def main():
    args = sys.argv[1:]
    out = Path(args.pop(args.index("--out") + 1)) if "--out" in args else STOCKS
    power = float(next((a for a in args if not a.startswith("--")), POWER))
    files = []
    for path in sorted(STOCKS.glob("*.json")):
        stock = json.loads(path.read_text())
        if stock.get("oni") == "film" and stock.get("type") in (COLOUR, CINE, SILVER) and blocks(stock):
            files.append((path, stock))
    lines = {b["key"]: from_grey(k, s["type"], b) for _, s in files for k, b in blocks(s)}
    mean = lambda kind: np.mean([lines[b["key"]] for _, s in files if s["type"] == kind for _, b in blocks(s)[:1]], 0)
    photographic, silver = mean(COLOUR), mean(SILVER)
    colour = [(s, b) for _, s in files if s["type"] != SILVER for _, b in blocks(s)]
    shares = {b["key"]: toned(lines[b["key"]], photographic, power) for _, b in colour}
    tints = {b["key"]: scanned(s["key"], s["type"], b, shares[b["key"]]) for s, b in colour}
    makers = {s["brand"] for s, _ in colour if s["type"] == COLOUR}
    of = lambda maker: [tints[blocks(s)[0][1]["key"]] for _, s in files if s["type"] == COLOUR and s["brand"] == maker]
    common = np.mean([np.mean(of(maker), 0) for maker in makers], 0)
    fade = (np.exp(-0.5 * (GRID / TINTED) ** 2) * eased(np.clip((WHITE - GRID) / 0.25, 0, 1)))[:, None]
    exposed = exposures()
    jobs = []
    for _, stock in files:
        for _, b in blocks(stock):
            lengthened(b)
            le = np.array(b["profile"]["data"]["log_exposure"])
            grey = stock["type"] == SILVER
            tone, held = np.array(b["tone"], dtype=float), np.array(b.get("curves") or b["tone"], dtype=float)
            share = toned(lines[b["key"]], silver, power) if grey else shares[b["key"]]
            curves = layered(le, tone, share, held.min(0), at_white(le, held))
            if not grey:
                jobs.append((b["key"], exposed[b["key"]], le, former(le, tone, TABLE["former_mean"]), curves, b.get("couplers") or TABLE["couplers"][b["key"]]))
                curves = tinted(le, curves, (tints[b["key"]] - common) * fade)
            b["curves"] = [[round(float(v), 7) for v in row] for row in curves]
    with Pool() as pool:
        couplers = {key: (k, moved, step) for key, k, moved, step in pool.map(fitted, jobs)}
    for path, stock in files:
        for _, b in blocks(stock):
            if b["key"] in couplers:
                b["couplers"], moved, step = couplers[b["key"]]
                print(f"{b['key']:32s} colours moved {moved:.2f}, least step {step:.4f}")
    write(out, files)
    for _ in range(4):
        derived = references(out, [path.name for path, _ in files])
        apart = max(settled(b, derived[b["key"]]) for _, s in files for _, b in blocks(s))
        if apart < 3e-6:
            break
        write(out, files)
    print(f"{len(files)} files, {len(couplers)} colour films' couplers fitted, references within {apart:.1e}")


if __name__ == "__main__":
    main()
