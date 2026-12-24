//! The bare film by its tone: the lightest flat one a roll's photos share, laid round their pictures and reached by their
//! shadows, once the lamp is set aside.

use super::grid::{Grid, Tone, density, distance, largest, light, median_tone, minus, reduced, smallest};
use super::{Film, Found, Scan};

/// The side a scan is reduced to, and a tile's on it: wide enough to average the grain, narrow enough for a 2 mm rebate.
const SIDE: usize = 700;
const TILE: usize = 6;
/// A tile's spread when it holds grain alone, and a line's, whose tiles lie under the lamp's fall-off.
const FLAT: f32 = 0.022;
const FLAT_LINE: f32 = 0.035;
/// How far apart one tone reads along a film.
const SAME: f32 = 0.02;
/// The least density a base holds over its lamp: a film's own shadows leave no such hole under it.
const GAP: f32 = 0.10;
/// The least a colour mask takes from the blue more than from the red.
const ORANGE: f32 = 0.15;
/// The light at which the sensor's ceiling is near: no density reads there.
const CLIPPED: f32 = -0.0132;
/// Flare round a perforation, or a lens brighter at its middle; a tone lighter than that is another film.
const FLARE: f32 = 0.045;
/// The least light a film lets through, and how dense its holder lies over it.
const OPAQUE: f32 = -2.5;
const HOLDER: f32 = 1.6;

/// A line of tiles of one tone, a quarter of a side long, as a rebate or the gap between two frames lays it.
#[derive(Clone, Copy)]
struct Line {
    tone: Tone,
    tile: (usize, usize),
}

/// The lines of one tone.
struct Group {
    tone: Tone,
    lines: Vec<Line>,
}

/// Whether a tone is the lamp: a hole under it as deep as a base says so where an orange mask lies past it, and leaves it
/// open where none does, on silver or on a colour film made without a mask.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lamp {
    Yes,
    No,
    Open,
}

/// A photo's tiles, its flat ones and its lines' tones, the lightest first.
pub struct Look {
    film: Film,
    tiles: Grid<Tone>,
    spreads: Grid<f32>,
    flat: Vec<Tone>,
    groups: Vec<Group>,
    /// A tile's side in shares of the scan, across and down.
    share: [f64; 2],
    /// What its capture's exposure adds to every density, over its roll's.
    exposure: f32,
    base: Base,
}

/// The lightest line of a photo that is not its lamp.
#[derive(Default)]
struct Base {
    /// The place of its group among the photo's, none without one.
    group: Option<usize>,
    /// Whether the hole under it leaves the lamp open.
    open: bool,
    /// The lightest flat film the photo holds, on a line or not.
    lightest: Option<Tone>,
    /// The lamp's tone, and the lightness from which a tile is lamp.
    lamp: Option<(Tone, f32)>,
}

impl Look {
    pub fn of(scan: &Scan, film: Film) -> Look {
        let (small, k) = reduced(scan, SIDE);
        let (w, h) = (small.width / TILE, small.height / TILE);
        let small = small.map(density);
        let read = Grid::of(w, h, |x, y| {
            let (mut sum, mut squares) = ([0.0f32; 3], [0.0f32; 3]);
            for j in 0..TILE {
                for t in &small.values[(y * TILE + j) * small.width + x * TILE..][..TILE] {
                    for c in 0..3 {
                        sum[c] += t[c];
                        squares[c] += t[c] * t[c];
                    }
                }
            }
            let n = (TILE * TILE) as f32;
            let mean = sum.map(|v| v / n);
            (mean, largest([0, 1, 2].map(|c| (squares[c] / n - mean[c] * mean[c]).max(0.0).sqrt())))
        });
        let (tiles, spreads) = (read.map(|r| r.0), read.map(|r| r.1));
        let flat = read.values.iter().filter(|r| r.1 < FLAT).map(|r| r.0).collect();
        let groups = grouped(lines(&tiles, &spreads));
        let share = [(TILE * k) as f64 / scan.width as f64, (TILE * k) as f64 / scan.height as f64];
        let exposure = scan.stops * std::f32::consts::LOG10_2;
        let mut look = Look { film, tiles, spreads, flat, groups, share, exposure, base: Base::default() };
        look.base = look.base();
        look
    }

    /// `tone` as the photo would hold it at its roll's exposure.
    pub fn evened(&self, tone: Tone) -> Tone {
        tone.map(|v| v - self.exposure)
    }

    /// A roll's `tone` as the photo holds it at its own exposure.
    pub fn exposed(&self, tone: Tone) -> Tone {
        tone.map(|v| v + self.exposure)
    }

    fn middle(&self, (x, y): (usize, usize)) -> [f64; 2] {
        [(x as f64 + 0.5) * self.share[0], (y as f64 + 0.5) * self.share[1]]
    }

    /// The middles of the flat tiles of `tone`, the nearest first.
    pub fn nearest(&self, tone: Tone) -> Vec<[f64; 2]> {
        let tiles = self.tiles.values.iter().zip(&self.spreads.values).enumerate();
        let mut near: Vec<(f32, usize)> = tiles.filter(|(_, (_, s))| **s < FLAT_LINE).map(|(i, (t, _))| (distance(*t, tone), i)).filter(|(d, _)| *d < 2.0 * SAME).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.iter().map(|(_, i)| self.middle((i % self.tiles.width, i / self.tiles.width))).collect()
    }

    /// Whether the tile at `at` is flat and holds `tone`, one of its roll's exposure.
    pub fn holds(&self, tone: Tone, at: [f64; 2]) -> bool {
        let tile = |c: usize, n: usize| ((at[c] / self.share[c]) as usize).min(n.saturating_sub(1));
        let (x, y) = (tile(0, self.tiles.width), tile(1, self.tiles.height));
        !self.tiles.values.is_empty() && self.spreads.at(x, y) < FLAT_LINE && distance(self.evened(self.tiles.at(x, y)), tone) < 2.5 * SAME
    }

    /// Where `tone` lies: on the nearest line of `lines`, else on the nearest tile.
    fn place(&self, lines: &[Line], tone: Tone) -> [f64; 2] {
        let line = lines.iter().min_by(|a, b| distance(a.tone, tone).total_cmp(&distance(b.tone, tone)));
        let tile = || {
            let nearest = self.tiles.values.iter().enumerate().min_by(|a, b| distance(*a.1, tone).total_cmp(&distance(*b.1, tone)));
            nearest.map_or((0, 0), |(i, _)| (i % self.tiles.width, i / self.tiles.width))
        };
        self.middle(line.map_or_else(tile, |l| l.tile))
    }

    /// How many flat tiles lie just under `tone`, where a film's own shadows reach its base.
    fn under(&self, tone: Tone) -> usize {
        self.flat
            .iter()
            .filter(|f| {
                let d = minus(tone, **f);
                smallest(d) > -0.01 && (1.5 * SAME..GAP).contains(&light(d))
            })
            .count()
    }

    fn lamp(&self, tone: Tone) -> Lamp {
        if smallest(tone) > CLIPPED {
            return Lamp::Yes;
        }
        let mut below: Vec<Tone> = self.flat.iter().map(|f| minus(tone, *f)).filter(|d| light(*d) > GAP * 0.6).collect();
        if below.len() < 12 {
            return Lamp::No;
        }
        below.sort_by(|a, b| light(*a).total_cmp(&light(*b)));
        // The first film met under it.
        let first = below.len().div_euclid(50).max(12);
        let Some(step) = median_tone(below.into_iter().take(first)) else { return Lamp::No };
        let hole = self.under(tone) < 12;
        match self.film {
            Film::Colour if step[2] - step[0] > ORANGE && hole => Lamp::Yes,
            _ if light(step) > GAP && hole => Lamp::Open,
            _ => Lamp::No,
        }
    }

    /// The lightest flat film, its three channels on the same tiles; what `over` says lies over the film is left out.
    fn lightest(&self, lamp: Option<f32>, over: impl Fn(Tone) -> bool) -> Option<Tone> {
        let film = |t: &Tone| smallest(*t) < CLIPPED && light(*t) > -3.0 && lamp.is_none_or(|l| light(*t) < l) && !over(*t);
        let mut held: Vec<Tone> = self.flat.iter().copied().filter(film).collect();
        if held.len() < 60 {
            return None;
        }
        held.sort_by(|a, b| light(*b).total_cmp(&light(*a)));
        let first = (held.len() / 100).max(12);
        median_tone(held.into_iter().take(first))
    }

    /// How many of the lightest groups are the lamp by one just under them, of the same hue: its light falling off.
    fn falling(&self) -> usize {
        let Some(first) = self.groups.first().filter(|_| self.film == Film::Colour) else { return 0 };
        let near = |g: &&Group| {
            let d = minus(first.tone, g.tone);
            light(d) < 2.0 * SAME && largest(d) - smallest(d) < SAME
        };
        self.groups.iter().take_while(near).collect::<Vec<_>>().iter().rposition(|g| self.lamp(g.tone) == Lamp::Yes).unwrap_or(0)
    }

    fn base(&self) -> Base {
        let mut lamp = None;
        let falling = self.falling();
        for (i, g) in self.groups.iter().enumerate() {
            let said = if i < falling { Lamp::Yes } else { self.lamp(g.tone) };
            if said == Lamp::Yes {
                lamp = Some((g.tone, light(g.tone) - GAP * 0.5));
                continue;
            }
            if light(g.tone) < OPAQUE {
                break;
            }
            // Lamp seen through perforations or past the film lies over a colour base, bluer than it.
            let over = |t: Tone| self.film == Film::Colour && past_mask(minus(t, g.tone));
            return Base { group: Some(i), open: said == Lamp::Open, lightest: self.lightest(lamp.map(|l| l.1), over), lamp };
        }
        Base { lightest: self.lightest(lamp.map(|l| l.1), |_| false), lamp, ..Base::default() }
    }

    /// How far the lightest film the photo holds lies over `tone`, on the channel it does most.
    fn over(&self, tone: Tone) -> f32 {
        self.base.lightest.map_or(0.0, |l| largest(minus(l, tone)))
    }

    /// How many of the scan's sides a whole line of `tone` runs along, a gap between two frames counting for two.
    pub fn framed(&self, tone: Tone) -> usize {
        let opaque = (light(tone) - HOLDER).max(-2.3);
        let film = self.tiles.map(|t| light(t) > opaque && self.base.lamp.is_none_or(|l| light(t) < l.1));
        let bare = Grid::of(film.width, film.height, |x, y| film.at(x, y) && distance(self.tiles.at(x, y), tone) < 2.5 * SAME);
        let dense = Grid::of(film.width, film.height, |x, y| film.at(x, y) && light(self.tiles.at(x, y)) < light(tone) - 0.06);
        // A row at a time, then a column.
        [0, 2].into_iter().map(|side| run_along(&bare.turned(side), &film.turned(side), &dense.turned(side))).sum()
    }

    /// Whether the scan sees past the picture: its holder or its lamp on its border, or perforations.
    fn past(&self, tone: Tone) -> bool {
        let (w, h) = (self.tiles.width, self.tiles.height);
        let opaque = (light(tone) - HOLDER).max(-2.3);
        let outside = |t: Tone| light(t) < opaque || self.base.lamp.is_some_and(|l| light(t) > l.1);
        let border: Vec<Tone> = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)])).map(|(x, y)| self.tiles.at(x, y)).collect();
        let share = |held: usize, of: usize| held as f32 / of as f32;
        share(border.iter().filter(|t| outside(**t)).count(), border.len()) > 0.06
            || share(self.tiles.values.iter().filter(|t| past_mask(minus(**t, tone))).count(), w * h) > 0.004
    }

    /// Whether `tone` is as light as the lamp the photo shows.
    pub fn lit(&self, tone: Tone) -> bool {
        self.base.lamp.is_some_and(|(_, from)| light(tone) > from)
    }

    /// Whether `tone` frames the picture on a scan that sees past it, clear of the lamp and of the sensor's ceiling.
    pub fn stands(&self, tone: Tone) -> bool {
        let near_lamp = self.base.lamp.is_some_and(|(lamp, _)| light(minus(lamp, tone)) < GAP);
        let near_ceiling = largest(tone) > CLIPPED - 0.055;
        !self.base.open && !near_lamp && !near_ceiling && self.framed(tone) >= 2 && self.past(tone)
    }

    /// The bare film the photo holds by itself: sure where a line of it frames the picture, the picture's shadows or the
    /// lamp's step prove it, and nothing on the film is lighter.
    pub fn alone(&self) -> Option<Found> {
        let guess = || self.base.lightest.map(|tone| Found { scan: 0, tone, at: self.place(&[], tone), sure: false });
        let Some(group) = self.base.group.map(|i| &self.groups[i]) else { return guess() };
        let tone = group.tone;
        let framed = self.framed(tone) >= 2;
        let lighter = self.over(tone) > FLARE;
        if lighter && !framed {
            return guess();
        }
        let step = self.base.lamp.map(|(lamp, _)| minus(lamp, tone));
        let proven = self.under(tone) >= 12 || step.is_some_and(|d| self.film == Film::Colour && d[2] - d[0] > ORANGE);
        let sure = framed && !lighter && proven && self.stands(tone);
        Some(Found { scan: 0, tone, at: self.place(&group.lines, tone), sure })
    }
}

/// Whether what lies `over` a colour base is no film but the lamp: lighter, and bluer by the mask.
fn past_mask(over: Tone) -> bool {
    over[2] - over[0] > ORANGE && light(over) > GAP
}

/// The first and the last lines holding a picture, and how many of the sides past them a line of bare film fills.
fn run_along(bare: &Grid<bool>, film: &Grid<bool>, dense: &Grid<bool>) -> usize {
    let (across, n) = (bare.width, bare.height);
    let count = |g: &Grid<bool>, y: usize| g.values[y * across..][..across].iter().filter(|v| **v).count() as f32;
    let full: Vec<bool> = (0..n).map(|y| count(bare, y) >= 0.75 * count(film, y).max(0.5 * across as f32)).collect();
    let picture = |y: &usize| count(dense, *y) > 0.3 * across as f32;
    let (Some(first), Some(last)) = ((0..n).find(picture), (0..n).rev().find(picture)) else { return 0 };
    let edge = (n / 5).max(2);
    let any = |of: &[bool]| usize::from(of.iter().any(|v| *v));
    let between = if last > first { any(&full[first + 1..last]) } else { 0 };
    any(&full[..edge.min(first + 1)]) + any(&full[n.saturating_sub(edge).max(last)..]) + 2 * between
}

/// The lines of one flat tone, along the rows then the columns.
fn lines(tiles: &Grid<Tone>, spreads: &Grid<f32>) -> Vec<Line> {
    let mut out = Vec::new();
    for side in [0, 2] {
        let (tiles, spreads) = (tiles.turned(side), spreads.turned(side));
        let n = (tiles.width / 4).max(8);
        for start in (0..(tiles.width + 1).saturating_sub(n)).step_by(n / 2) {
            for y in 0..tiles.height {
                let from = y * tiles.width + start;
                let run = &tiles.values[from..][..n];
                let Some(tone) = median_tone(run.iter().copied()) else { continue };
                let held = run.iter().zip(&spreads.values[from..]).filter(|(t, s)| **s < FLAT_LINE && distance(**t, tone) < SAME * 1.25);
                if held.count() * 4 > n * 3 {
                    let along = start + n / 2;
                    out.push(Line { tone, tile: if side == 0 { (along, y) } else { (y, along) } });
                }
            }
        }
    }
    out
}

/// `lines` gathered by tone, the lightest first: each group holds those just under its lightest.
fn grouped(mut lines: Vec<Line>) -> Vec<Group> {
    lines.sort_by(|a, b| light(b.tone).total_cmp(&light(a.tone)));
    let mut out = Vec::new();
    while let Some(first) = lines.first() {
        let floor = light(first.tone) - 2.0 * SAME;
        let rest = lines.split_off(lines.partition_point(|l| light(l.tone) > floor));
        let Some(tone) = median_tone(lines.iter().map(|l| l.tone)) else { break };
        out.push(Group { tone, lines });
        lines = rest;
    }
    out
}

/// One photo's line of the tone a roll shares.
struct Holds<'a> {
    photo: usize,
    group: &'a Group,
    evened: Tone,
    lamp: Lamp,
}

/// The lightest flat tone most photos of a roll share, not their lamp and round the picture of half of those that hold it,
/// on the photo that reads it nearest; none for a photo alone, or where a photo holds a lighter film.
pub fn shared(looks: &[Look]) -> Option<Found> {
    let need = (looks.len() * 3).div_ceil(5).max(3);
    let mut held: Vec<Holds> = Vec::new();
    for (photo, look) in looks.iter().enumerate() {
        let film = look.groups.iter().take(4).filter(|g| light(g.tone) > OPAQUE);
        held.extend(film.map(|group| Holds { photo, group, evened: look.evened(group.tone), lamp: look.lamp(group.tone) }));
    }
    held.sort_by(|a, b| light(b.evened).total_cmp(&light(a.evened)));
    let mut tones: Vec<(Tone, Vec<&Holds>, bool)> = Vec::new();
    for h in &held {
        if tones.iter().any(|(t, ..)| distance(*t, h.evened) < 2.5 * SAME) {
            continue;
        }
        let own = |photo| held.iter().filter(move |o| o.photo == photo).min_by(|a, b| distance(a.evened, h.evened).total_cmp(&distance(b.evened, h.evened)));
        let by: Vec<&Holds> = (0..looks.len()).filter_map(own).filter(|o| distance(o.evened, h.evened) < 1.5 * SAME).collect();
        let most = |lamp| by.iter().filter(|o| o.lamp == lamp).count() * 2 > by.len();
        if by.len() < need || most(Lamp::Yes) {
            continue;
        }
        let tone = median_tone(by.iter().map(|o| o.evened))?;
        let open = most(Lamp::Open);
        tones.push((tone, by, open));
    }
    // A hole under it and another tone the roll shares below: the lamp.
    if tones.len() > 1 && tones[0].2 {
        tones.remove(0);
    }
    let (tone, by, _) = tones.into_iter().next().filter(|t| !t.2)?;
    let framed: Vec<&Holds> = by.iter().copied().filter(|o| looks[o.photo].framed(o.group.tone) >= 2 && looks[o.photo].past(o.group.tone)).collect();
    let lighter = |l: &&Look| l.base.lightest.is_some_and(|t| (FLARE..GAP * 2.0).contains(&(light(l.evened(t)) - light(tone))));
    if framed.len() * 2 < by.len() || looks.iter().filter(lighter).count() * 5 >= looks.len() {
        return None;
    }
    let nearest = framed.into_iter().min_by(|a, b| distance(a.evened, tone).total_cmp(&distance(b.evened, tone)))?;
    let look = &looks[nearest.photo];
    let own = look.exposed(tone);
    Some(Found { scan: nearest.photo, tone: own, at: look.place(&nearest.group.lines, own), sure: true })
}
