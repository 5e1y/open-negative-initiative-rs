# canister-finish.py [--strip | --check] [files or folders, the stocks by default]: light and texture laid on each canister's
# flat art by shape family, idempotent (the old finish and the art's own gloss go first); --strip gives the flat art back, --check fails on a stale file.
import math
import os
import re
import sys
import xml.etree.ElementTree as ET

SVG = 'http://www.w3.org/2000/svg'
ET.register_namespace('', SVG)
FINISH = 'oni-finish'
HAND = 'oni-detailed'

# Each family is told by a path every file of it holds.
SPOOL = 'M19 3C19 2.44772 19.4477 2 20 2H28C28.5523 2 29 2.44772 29 3V7H19V3Z'
CAPS = ('M11 8C11 7.44772 11.4477 7 12 7H36C36.5523 7 37 7.44772 37 8V10C37 10.5523 36.5523 11 36 11H12C11.4477 11 11 10.5523 11 10V8Z'
        'M11 42C11 41.4477 11.4477 41 12 41H36C36.5523 41 37 41.4477 37 42V44C37 44.5523 36.5523 45 36 45H12C11.4477 45 11 44.5523 11 44V42Z')
BOX = 'M5 11C5 9.89543 5.89543 9 7 9H41C42.1046 9 43 9.89543 43 11V40C43 41.1046 42.1046 42 41 42H7C5.89543 42 5 41.1046 5 40V11Z'
CARD = 'M10 4H33L39 10V43C39 43.5523 38.5523 44 38 44H10C9.44772 44 9 43.5523 9 43V5C9 4.44772 9.44772 4 10 4Z'
TOWER = 'M17 10C17 6.68629 19.6863 4 23 4H33C36.3137 4 39 6.68629 39 10V36H17V10Z'
DECK = 'M6 37.5C6 36.6716 6.67157 36 7.5 36H40.5C41.3284 36 42 36.6716 42 37.5V43C42 43.5523 41.5523 44 41 44H7C6.44772 44 6 43.5523 6 43V37.5Z'


def num(x):
    return f'{x:g}'.replace('0.', '.', 1) if abs(x) < 1 else f'{x:g}'


def grad(name, x1, y1, x2, y2, stops):
    """A user-space linear gradient of black (alpha < 0) and white (alpha > 0) stops: (offset, alpha)."""
    # A clear stop takes its stronger neighbour's colour, so no grey creeps between white and nothing.
    near = lambda i: max(stops[max(i - 1, 0):i + 2], key=lambda st: abs(st[1]))[1]
    white = [(a or near(i)) > 0 for i, (_, a) in enumerate(stops)]
    s = ''.join(f'<stop offset="{num(o)}"{" stop-color=\"#fff\"" if w else ""} stop-opacity="{num(abs(a))}"/>' for (o, a), w in zip(stops, white))
    return f'<linearGradient id="{FINISH}-{name}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" gradientUnits="userSpaceOnUse">{s}</linearGradient>'


def grain(name, freq, octaves, amount, seed, box):
    """Noise about mid grey split into black and white specks, `amount` times its spread, kept inside its element's shape."""
    k, (x, y, w, h) = amount, box
    return (f'<filter id="{FINISH}-{name}" x="{x}" y="{y}" width="{w}" height="{h}" filterUnits="userSpaceOnUse" '
            f'color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency="{freq}" numOctaves="{octaves}" '
            f'seed="{seed}" result="n"/><feColorMatrix in="n" values="0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 {num(k)} 0 0 0 {num(-k / 2)}" result="w"/>'
            f'<feColorMatrix in="n" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 {num(-k)} 0 0 0 {num(k / 2)}" result="b"/><feMerge><feMergeNode in="b"/>'
            f'<feMergeNode in="w"/></feMerge><feComposite in2="SourceAlpha" operator="in"/></filter>')


def shape(d):
    return f'path d="{d}"' if d[0] == 'M' else f'rect {d}'


def fill(d, name):
    return f'<{shape(d)} fill="url(#{FINISH}-{name})"/>'


def texture(d, name):
    # Filled black: the root's fill="none" would leave the filter no shape to keep its noise in.
    return f'<{shape(d)} fill="#000" filter="url(#{FINISH}-{name})"/>'


LIGHT = -30  # One key for every family: 30 degrees left of the view, a little above.


def at(t):
    """Where a cylinder's surface at `t` degrees off the view falls across its width, 0 to 1."""
    return round((1 + math.sin(math.radians(t))) / 2, 3)


def shade(ambient):
    """A cylinder's Lambert shade under the key as black stops, sampled evenly in angle."""
    lit = lambda t: ambient + (1 - ambient) * max(0.0, math.cos(math.radians(t - LIGHT)))
    return [(at(t), -round(1 - lit(t), 2)) for t in range(-90, 91, 15)]


def specular(lobes, steps):
    """The key's highlight as white stops: lobes of (strength, Phong exponent; 0 for the room's even glow) about the mirror angle,
    at `steps` degrees off it."""
    peak = LIGHT / 2
    spec = lambda d: sum(g * max(0.0, math.cos(math.radians(d))) ** n for g, n in lobes)
    return [(at(peak + d), round(spec(d), 2)) for d in steps if -90 <= peak + d <= 90]


def can():
    """A 35 mm cartridge: satin printed label on a lit cylinder between glossy painted tin caps and a plastic spool knob."""
    body = 'x="12" y="11" width="24" height="30"'
    caps = 'x="11" y="7" width="26" height="38"'
    wide = (-75, -50, -32, -18, -8, 0, 8, 18, 32, 50, 75)
    defs = [
        grad('shade', 12, 0, 36, 0, shade(.68)),
        # Satin label: a broad soft highlight; the crisp one belongs to the tin.
        grad('gloss', 12, 0, 36, 0, specular([(.22, 12), (.1, 3)], wide)),
        # A window's reflection on the shadow side, and a faint rim that parts the edge from a dark ground.
        grad('kick', 12, 0, 36, 0, [(.86, 0), (.92, .08), (.95, 0), (.97, 0), (1, .07)]),
        grad('ao', 0, 11, 0, 41, [(0, -.3), (.028, 0), (.972, 0), (1, -.25)]),
        grad('metalshade', 11, 0, 37, 0, shade(.6)),
        grad('metal', 11, 0, 37, 0, specular([(.55, 900), (.2, 10), (.12, 0)], (-60, -35, -20, -10, -5, -3, -1.5, 0, 1.5, 3, 5, 10, 20, 35, 60))
             + [(.86, 0), (.9, .08), (.94, 0)]),
        grad('rim', 0, 7, 0, 45, [(0, .55), (.015, 0), (.08, 0), (.105, -.3), (.895, -.3), (.92, 0), (.98, 0), (1, .25)]),
        grad('knobshade', 19, 0, 29, 0, shade(.55)),
        grad('knob', 19, 0, 29, 0, specular([(.3, 40), (.1, 4), (.08, 0)], (-60, -30, -15, -6, 0, 6, 15, 30, 60))),
        grad('knobfoot', 0, 2, 0, 7, [(0, .3), (.12, 0), (.7, 0), (1, -.45)]),
        # Print unevenness more than grain: a glossy label shows no fibre.
        grain('paper', '.7', 2, .05, 3, (12, 11, 24, 30)),
        f'<clipPath id="{FINISH}-caps"><path d="{CAPS}"/></clipPath>',
    ]
    layers = [
        fill(body, 'shade'), fill(body, 'gloss'), fill(body, 'kick'), fill(body, 'ao'), texture(body, 'paper'),
        f'<g clip-path="url(#{FINISH}-caps)">{fill(caps, "metalshade")}{fill(caps, "metal")}{fill(caps, "rim")}</g>',
        fill(SPOOL, 'knobshade'), fill(SPOOL, 'knob'), fill(SPOOL, 'knobfoot'),
    ]
    return layers, defs


def box():
    """A paper box: a card lid lit from the upper left over the base's front edge, its print on card stock."""
    lid = 'x="6" y="10" width="36" height="25" rx="1"'
    base = 'M6 35H42V40C42 40.5523 41.5523 41 41 41H7C6.44772 41 6 40.5523 6 40V35Z'
    defs = [
        grad('light', 6, 10, 42, 35, [(0, .16), (.35, .03), (.6, 0), (1, -.2)]),
        grad('sheen', 6, 10, 30, 35, [(.25, 0), (.4, .1), (.48, .14), (.56, .1), (.7, 0)]),
        grad('lidedge', 0, 10, 0, 35, [(0, .3), (.03, 0), (.95, 0), (1, -.2)]),
        grad('base', 0, 35, 0, 41, [(0, -.25), (.25, -.05), (.7, -.08), (1, -.2)]),
        grad('baseside', 6, 0, 42, 0, [(0, -.25), (.12, 0), (.3, .06), (.88, 0), (1, -.3)]),
        grain('card', '1.2', 2, .08, 11, (6, 10, 36, 31)),
    ]
    layers = [fill(lid, 'light'), fill(lid, 'sheen'), fill(lid, 'lidedge'), fill(base, 'base'), fill(base, 'baseside'),
              texture('x="6" y="10" width="36" height="31" rx="1"', 'card')]
    return layers, defs


def card():
    """A memory card: moulded plastic lit from the upper left, its label printed on a semi-gloss film."""
    label = 'x="12" y="9" width="24" height="30" rx="1.5"'
    defs = [
        grad('light', 9, 4, 39, 44, [(0, .16), (.4, 0), (1, -.3)]),
        grad('sheen', 12, 9, 36, 39, [(.18, 0), (.3, .16), (.36, .24), (.42, .12), (.55, 0)]),
        grain('plastic', '2', 2, .12, 13, (9, 4, 30, 40)),
    ]
    return [fill(CARD, 'light'), fill(label, 'sheen'), texture(CARD, 'plastic')], defs


def tower():
    """A film scanner: a moulded housing lit from the upper left, its panel matt, its carrier deck brushed metal."""
    panel = 'M21 9C21 7.89543 21.8954 7 23 7H33C34.1046 7 35 7.89543 35 9V34H21V9Z'
    defs = [
        grad('light', 12, 4, 39, 36, [(0, .2), (.3, .04), (.7, 0), (1, -.25)]),
        grad('side', 17, 0, 39, 0, [(0, -.25), (.15, .05), (.3, .08), (.8, 0), (1, -.3)]),
        grad('panel', 21, 7, 35, 34, [(0, .1), (.5, 0), (1, -.1)]),
        grad('deck', 6, 0, 42, 0, [(0, -.2), (.15, .2), (.3, .06), (.6, .12), (.85, .03), (1, -.2)]),
        grad('deckedge', 0, 36, 0, 44, [(0, .3), (.08, 0), (.8, 0), (1, -.3)]),
        grain('plastic', '2', 2, .12, 17, (6, 4, 36, 40)),
    ]
    layers = [fill(TOWER, 'light'), fill(TOWER, 'side'), fill(panel, 'panel'), fill(DECK, 'deck'), fill(DECK, 'deckedge'),
              texture(TOWER, 'plastic')]
    return layers, defs


FAMILIES = {SPOOL: can, BOX: box, CARD: card, TOWER: tower}


def tag(el):
    return el.tag.split('}')[-1]


def gloss_ids(root):
    """The flat art's own light, which the finish replaces: gradients of black and white alone, inner-shadow filters."""
    found = set()
    for g in root.iter():
        if tag(g) in ('linearGradient', 'radialGradient') and not g.get('id', '').startswith(FINISH):
            colours = {s.get('stop-color', 'black').lower() for s in g if tag(s) == 'stop'}
            if colours <= {'black', 'white', '#000', '#fff', '#000000', '#ffffff'}:
                found.add(g.get('id'))
        if tag(g) == 'filter' and any(tag(f) == 'feComposite' and f.get('k2') == '-1' for f in g):
            found.add(g.get('id'))
    return found


def strip(root):
    """The flat art: the finish laid and the art's own light taken off, with what no element names any more."""
    parents = {c: p for p in root.iter() for c in p}
    for el in [e for e in root.iter() if e.get('id', '').startswith(FINISH)]:
        parents[el].remove(el)
    gloss = {f'url(#{i})' for i in gloss_ids(root)}
    for el in list(root.iter()):
        if el.get('fill') in gloss:
            parents[el].remove(el)
        elif el.get('filter') in gloss:
            del el.attrib['filter']
    # A group left empty goes, one left bare gives its children to its parent.
    while empty := [e for e in root.iter() if tag(e) == 'g' and (len(e) == 0 or not e.attrib)]:
        for el in empty:
            at = list(parents[el]).index(el)
            for i, child in enumerate(list(el)):
                parents[el].insert(at + i, child)
                parents[child] = parents[el]
            parents[el].remove(el)
    named = ' '.join(v for e in root.iter() for k, v in e.attrib.items() if k != 'id')
    for defs in [e for e in root if tag(e) == 'defs']:
        for d in list(defs):
            if f'#{d.get("id")})' not in named:
                defs.remove(d)


def finish(root):
    paths = {e.get('d') for e in root.iter() if e.get('d')}
    make = next((f for sig, f in FAMILIES.items() if sig in paths), None)
    if make is None:
        return False
    layers, defs = make()
    wrap = lambda s: ET.fromstring(f'<g xmlns="{SVG}">{s}</g>')
    group = wrap(''.join(layers))
    group.set('id', FINISH)
    group.tail = '\n'
    shelf = ET.Element(f'{{{SVG}}}defs', id=f'{FINISH}-defs')
    shelf.extend(list(wrap(''.join(defs))))
    shelf.tail = '\n'
    at = next(i for i, e in enumerate(list(root) + [None]) if e is None or tag(e) == 'defs')
    root.insert(at, group)
    root.append(shelf)
    return True


def rewrite(path, mode):
    text = open(path, encoding='utf-8').read()
    root = ET.fromstring(text)
    # A can drawn whole after photographs of the real one carries its own light: left as it is (#6252).
    if any(e.get('id') == HAND for e in root.iter()):
        return text, text, True
    strip(root)
    known = mode == 'strip' or finish(root)
    body = ET.tostring(root, encoding='unicode').replace(' />', '/>')
    # The root's own tag is kept as written: its width and height are what the loader documents.
    out = re.match(r'\s*<svg[^>]*>', text).group(0).lstrip() + body[body.index('>') + 1:]
    out = out if out.endswith('\n') else out + '\n'
    return text, out, known


def main(args):
    mode = 'strip' if '--strip' in args else 'check' if '--check' in args else 'apply'
    places = [a for a in args if not a.startswith('--')] or [os.path.join(os.path.dirname(__file__), '..', 'crates', 'oni-settings', 'stocks')]
    files = sorted(os.path.join(p, f) for p in places if os.path.isdir(p) for f in os.listdir(p) if f.endswith('.svg'))
    files += [p for p in places if p.endswith('.svg')]
    stale = []
    for path in files:
        before, after, known = rewrite(path, mode)
        if not known:
            print(f'{os.path.basename(path)}: no shape family known, left flat', file=sys.stderr)
        if before != after:
            stale.append(path)
            if mode != 'check':
                open(path, 'w', encoding='utf-8').write(after)
    print(f'{len(files)} files, {len(stale)} {"to rewrite" if mode == "check" else "rewritten"}')
    return 1 if mode == 'check' and stale else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
