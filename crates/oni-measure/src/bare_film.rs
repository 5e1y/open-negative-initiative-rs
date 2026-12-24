//! A film's bare base found on its scans with no hand: read in its rebates and the gaps between its frames, sure where the
//! roll's photos agree on one tone or a photo holds it along its straight edges, and else a guess for the hand to confirm.

use crate::pipette;

mod grid;
mod sides;
mod tones;

#[cfg(test)]
mod tests;

use grid::{Tone, distance, light, median_tone};
use tones::Look;

/// What tells the bare film from the lamp beside it: a colour negative's orange mask, which silver has not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Film {
    Colour,
    Silver,
}

/// A photo's linear light as its film's reading decodes it, rows top first.
pub struct Scan<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a [[f32; 4]],
    /// How far its capture was exposed over its roll's, in stops.
    pub stops: f32,
}

/// Where the bare film shows: on which of the scans, at which fractions of it from its top left, and whether it is sure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub scan: usize,
    pub at: [f64; 2],
    /// Each channel's density under the decode's white there, at its roll's exposure.
    pub tone: [f32; 3],
    pub sure: bool,
}

/// The density two readings of one film may lie apart, its grain and its lamp's fall-off between photos.
const AGREED: f32 = 0.03;
/// The density past which the two readings of one photo name two films.
const OPPOSED: f32 = 0.06;

/// The bare film of `scans`, one roll's photos or a photo alone: what most of them share, else what each holds by itself,
/// else the lightest film seen, unsure; none where nothing reads as film.
pub fn find(scans: &[Scan], film: Film) -> Option<Spot> {
    let looks: Vec<Look> = scans.iter().map(|s| Look::of(s, film)).collect();
    let found = tones::shared(&looks).or_else(|| alone(scans, &looks, film))?;
    let (scan, look) = (&scans[found.scan], &looks[found.scan]);
    let at = readable(scan, look, &looks, &found);
    // A tone no disc reads back would lay another black than the one found.
    let sure = found.sure && disc(scan, at).is_some_and(|(tone, _)| distance(tone, found.tone) <= AGREED);
    Some(Spot { scan: found.scan, at, tone: look.evened(found.tone), sure })
}

/// Each photo's stops past the exposure most of `tones` share, its own bare film as each photo surely reads it: a longer
/// exposure lifts every channel alike, so a tone that parts from the others in colour is another film's and stays at zero.
pub fn stops(tones: &[Option<[f32; 3]>]) -> Vec<f32> {
    let Some(middle) = median_tone(tones.iter().flatten().copied()) else { return vec![0.0; tones.len()] };
    let past = |tone: [f32; 3]| {
        let by = [0, 1, 2].map(|c| tone[c] - middle[c]);
        let light = by.iter().sum::<f32>() / 3.0;
        by.iter().all(|d| (d - light).abs() <= AGREED).then_some(light / std::f32::consts::LOG10_2)
    };
    tones.iter().map(|t| t.and_then(past).unwrap_or(0.0)).collect()
}

/// Whether photos whose bare film reads `tones` were lit alike, as far as one black tells.
pub fn alike(tones: &[Option<[f32; 3]>]) -> bool {
    median_tone(tones.iter().flatten().copied()).is_none_or(|middle| tones.iter().flatten().all(|t| distance(*t, middle) <= AGREED))
}

/// Where `scan` holds bare film of `tone`, a density at its roll's exposure, as a pick's disc reads it: the place nearest its
/// border, where a rebate lies and a shadow as light seldom does; none where the photo shows none.
pub fn held(scan: &Scan, film: Film, tone: [f32; 3]) -> Option<[f64; 2]> {
    let look = Look::of(scan, film);
    let own = look.exposed(tone);
    let mut tiles = look.nearest(own);
    let inside = |p: &[f64; 2]| p[0].min(1.0 - p[0]).min(p[1]).min(1.0 - p[1]);
    tiles.sort_by(|a, b| inside(a).total_cmp(&inside(b)));
    tiles.into_iter().find(|p| disc(scan, *p).is_some_and(|(t, _)| distance(t, own) <= AGREED))
}

/// A tone read as the bare film on one of the scans, in densities of its own light.
#[derive(Clone, Copy, Debug)]
struct Found {
    scan: usize,
    tone: Tone,
    at: [f64; 2],
    sure: bool,
}

/// Each photo read by itself: sure where all those that are agree, a quarter of a roll and two photos at least.
fn alone(scans: &[Scan], looks: &[Look], film: Film) -> Option<Found> {
    let read: Vec<(Found, Tone)> = scans
        .iter()
        .zip(looks)
        .enumerate()
        .filter_map(|(i, (scan, look))| {
            let found = one(scan, look, film)?;
            Some((Found { scan: i, ..found }, look.evened(found.tone)))
        })
        .collect();
    let sure: Vec<&(Found, Tone)> = read.iter().filter(|(f, _)| f.sure).collect();
    let unsure = |f: &Found| Found { sure: false, ..*f };
    let Some(middle) = median_tone(sure.iter().map(|(_, t)| *t)) else {
        return read.iter().max_by(|a, b| light(a.1).total_cmp(&light(b.1))).map(|(f, _)| unsure(f));
    };
    let nearest = sure.iter().min_by(|a, b| distance(a.1, middle).total_cmp(&distance(b.1, middle)))?;
    let agreed = sure.iter().all(|(_, t)| distance(*t, middle) <= AGREED);
    let enough = scans.len() == 1 || sure.len() >= scans.len().div_ceil(4).max(2);
    Some(if agreed && enough { nearest.0 } else { unsure(&nearest.0) })
}

/// A photo read by its tones, then by its straight edges, which alone tell a silver film from its lamp.
fn one(scan: &Scan, look: &Look, film: Film) -> Option<Found> {
    let by_tones = look.alone().map(|f| Found { sure: f.sure && film == Film::Colour, ..f });
    // A lamp told by its tones is no film, however straight its edge.
    let by_sides = sides::read(scan, film).map(|f| Found { sure: f.sure && !(film == Film::Colour && look.lit(f.tone)), ..f });
    match (by_tones, by_sides) {
        (Some(a), Some(b)) if a.sure && b.sure && distance(a.tone, b.tone) > OPPOSED => Some(Found { sure: false, ..a }),
        // Two readings that miss a proof each make one by naming the same tone; else straight sides guess better than a tone.
        (Some(a), Some(b)) if !a.sure => {
            let agreed = film == Film::Colour && distance(a.tone, b.tone) <= AGREED && look.stands(a.tone);
            Some(Found { sure: b.sure || agreed, ..b })
        }
        (a, b) => a.or(b),
    }
}

/// The point where a pick's own disc reads what was `found` best on `scan`, seen by `look`, among those that hold it on the
/// most of its roll's photos `looks`: a rebate lies at one place from photo to photo, a shadow of the picture does not.
fn readable(scan: &Scan, look: &Look, looks: &[Look], found: &Found) -> [f64; 2] {
    let tone = look.evened(found.tone);
    let shared = |p: &[f64; 2]| looks.iter().filter(|l| l.holds(tone, *p)).count();
    let tiles: Vec<(usize, [f64; 2])> = look.nearest(found.tone).into_iter().chain([found.at]).map(|p| (shared(&p), p)).collect();
    let most = tiles.iter().map(|t| t.0).max().unwrap_or(0);
    let missed = |p: &[f64; 2]| disc(scan, *p).map_or(f32::INFINITY, |(t, spread)| distance(t, found.tone) + spread);
    let best = tiles.iter().filter(|t| t.0 == most).take(24).map(|t| (missed(&t.1), t.1)).min_by(|a, b| a.0.total_cmp(&b.0));
    best.map_or(found.at, |b| b.1)
}

/// The tone a base pick's disc holds at `at`, and how far its pixels lie from it on average.
fn disc(scan: &Scan, at: [f64; 2]) -> Option<(Tone, f32)> {
    let (cx, cy) = (at[0] * scan.width as f64 - 0.5, at[1] * scan.height as f64 - 0.5);
    let held: Vec<Tone> = pipette::disc_offsets(crate::roll::BASE_RADIUS)
        .into_iter()
        .map(|(dx, dy)| (cx.round() as i64 + dx, cy.round() as i64 + dy))
        .filter(|(x, y)| (0..scan.width as i64).contains(x) && (0..scan.height as i64).contains(y))
        .map(|(x, y)| grid::density(scan.pixels[y as usize * scan.width + x as usize]))
        .collect();
    let n = held.len() as f32;
    let mean = [0, 1, 2].map(|c| held.iter().map(|t| t[c]).sum::<f32>() / n);
    let spread = [0, 1, 2].map(|c| held.iter().map(|t| (t[c] - mean[c]).abs()).sum::<f32>() / n);
    (!held.is_empty()).then(|| (mean, spread.into_iter().fold(0.0, f32::max)))
}
