//! How far each layer of a colour negative spreads, read on one photo, with no other photo, preset nor white balance: a
//! coloured light moves a layer's densities, the film and the scanner stretch them, and only the stretch is wanted.

mod ends;
mod math;
mod physics;
mod steps;
mod texture;

use math::median;

/// Red's and blue's spread over green's, as natural logarithms.
pub type Ratios = [f64; 2];

/// The long side a picture is read at: what the readings' distances, in pixels, are written for.
pub const SIDE: usize = 800;

/// A picture's densities over its bare film, `h` rows of `w`.
#[derive(Clone)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub v: Vec<[f32; 3]>,
}

impl Picture {
    /// The densities `v` of a picture `w` wide brought to `SIDE` on its long side at most, each pixel the density of the
    /// mean light its box lets through, as a scan at that size would read it.
    pub fn held(w: usize, h: usize, v: Vec<[f32; 3]>) -> Picture {
        let (long, side) = (w.max(h), |n: usize| ((n * SIDE) as f64 / w.max(h) as f64).round().max(1.0) as usize);
        if long <= SIDE || v.len() != w * h {
            return Picture { w, h, v };
        }
        let (to_w, to_h) = (side(w), side(h));
        let (across, down) = (boxes(w, to_w), boxes(h, to_h));
        let mut out = Vec::with_capacity(to_w * to_h);
        let mut row = vec![[0.0f32; 3]; to_w];
        for rows in &down {
            row.fill([0.0; 3]);
            for (y, share) in rows {
                let line = &v[y * w..][..w];
                for (o, columns) in row.iter_mut().zip(&across) {
                    for (x, wide) in columns {
                        (0..3).for_each(|c| o[c] += share * wide * 10f32.powf(-line[*x][c]));
                    }
                }
            }
            out.extend(row.iter().map(|light| light.map(|l| -l.max(1e-9).log10())));
        }
        Picture { w: to_w, h: to_h, v: out }
    }

    /// The film's toe undone, one strength for every film: a layer the light starves lies in it and shows too little
    /// contrast, which reads as a short layer. Under `LOW` the curve goes on along its tangent.
    fn straightened(&self) -> Picture {
        const TOE: f64 = 0.1;
        const LOW: f64 = 0.03;
        let under = 1.0 / -(-LOW / TOE).exp_m1();
        let one = |d: f32| {
            let d = f64::from(d);
            let n = d.max(LOW);
            (n + TOE * (-(-n / TOE).exp_m1()).ln() + (d - LOW).min(0.0) * under) as f32
        };
        Picture { w: self.w, h: self.h, v: self.v.iter().map(|p| p.map(one)).collect() }
    }

    /// The means of its whole `k` × `k` blocks.
    fn reduced(&self, k: usize) -> Picture {
        let (w, h) = (self.w / k, self.h / k);
        let one = 1.0 / (k * k) as f32;
        let mut v = vec![[0.0f32; 3]; w * h];
        for y in 0..h * k {
            for (x, p) in self.v[y * self.w..][..w * k].iter().enumerate() {
                let o = &mut v[y / k * w + x / k];
                (0..3).for_each(|c| o[c] += p[c] * one);
            }
        }
        Picture { w, h, v }
    }
}

/// For each of `to` pixels laid over `from`, the pixels its box covers and each one's share of it.
fn boxes(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let wide = from as f64 / to as f64;
    let one = |i: usize| {
        let (a, b) = (i as f64 * wide, (i + 1) as f64 * wide);
        (a as usize..(b.ceil() as usize).min(from)).map(|x| (x, ((b.min((x + 1) as f64) - a.max(x as f64)) / wide) as f32)).filter(|(_, s)| *s > 0.0).collect()
    };
    (0..to).map(one).collect()
}

/// The ratios of three spreads; none where one is flat or lies past any film's.
fn ratios(spreads: [f64; 3]) -> Option<Ratios> {
    if spreads.iter().any(|v| !v.is_finite() || *v < 0.02) {
        return None;
    }
    let r = [(spreads[0] / spreads[1]).ln(), (spreads[2] / spreads[1]).ln()];
    r.iter().all(|v| v.abs() < 1.6).then_some(r)
}

/// What each reading looks at, in the order they are kept: the whites' camp, the contrasts' camp, then the jury's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Each channel's own lightest light.
    Lights,
    NoColouredLight,
    OnePlace,
    GreyAxis,
    Glow,
    Contours,
    DrawingGone,
    BesideGrain,
    Shades,
    Palette,
    InUnison,
    Widths,
    Thread,
    Even,
    WhiteHeld,
    AllAsOne,
    Pairs,
    Slid,
    Crossings,
    OneLight,
    /// Not of the jury: the contrast of layers evenly exposed, at five scales.
    EvenAtFiveScales,
    /// Contrasts read again on the film straightened (`Picture::straightened`); all but the thread, which falls elsewhere as
    /// its patches start elsewhere.
    StraightGlow,
    StraightContours,
    StraightDrawingGone,
    StraightInUnison,
    StraightWidths,
    StraightBesideGrain,
    StraightEven,
}

pub const READINGS: usize = Reading::StraightEven as usize + 1;
const WHITES: std::ops::Range<usize> = 0..4;
const CONTRASTS: std::ops::Range<usize> = 4..14;
const JURY: std::ops::Range<usize> = 0..20;
const STRAIGHT: std::ops::Range<usize> = Reading::StraightGlow as usize..READINGS;

/// What each reading said of one photo, none where it had nothing sure to say.
pub type Readings = [Option<Ratios>; READINGS];

/// The way the readings are brought to one answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// The readings of whites against those of contrasts: together where they agree, else the one that stretches less.
    Camps,
    /// The whites, the contrasts, and the contrast of layers evenly exposed.
    Regards,
    /// The twenty readings melted into one.
    Jury,
    /// The whites, the contrasts read on straightened film and three readings of steps, none of which leans on a simulated
    /// film, melted layer by layer.
    Straightened,
}

/// How far from equal whites a camp, then a lone reading, still speaks.
const CAMP: f64 = 0.15;
const LONE: f64 = 0.25;

/// `of` melted into one, each weighing less as it stretches the film more than the one that stretches it least.
fn melted(of: &[Ratios], width: f64) -> Option<Ratios> {
    let far = |r: &Ratios| r[0] * r[0] + r[1] * r[1];
    let least = of.iter().map(far).fold(f64::INFINITY, f64::min);
    let (mut all, mut sum) = (0.0, [0.0; 2]);
    for r in of {
        let w = (-(far(r) - least) / 2.0 / (width * width)).exp();
        all += w;
        sum = [sum[0] + w * r[0], sum[1] + w * r[1]];
    }
    (all > 0.0).then(|| sum.map(|s| s / all))
}

/// `of` melted layer by layer: a reading weighs less in a layer the more it stretches that layer past the least stretched.
fn melted_by_layer(of: &[Ratios], width: f64) -> Option<Ratios> {
    let layer = |c: usize| {
        let least = of.iter().map(|r| r[c].abs()).fold(f64::INFINITY, f64::min);
        let (all, sum) = of.iter().map(|r| ((-(r[c].abs() - least) / width).exp(), r[c])).fold((0.0, 0.0), |(all, sum), (w, v)| (all + w, sum + w * v));
        sum / all
    };
    (!of.is_empty()).then(|| [layer(0), layer(1)])
}

/// The middle of `of`, channel by channel.
fn middle(of: &[Ratios]) -> Option<Ratios> {
    if of.is_empty() { None } else { Some([0, 1].map(|c| median(&mut of.iter().map(|r| r[c]).collect::<Vec<_>>()))) }
}

impl Method {
    /// Red's and blue's spread over green's as this method hears `r`; none where nothing spoke.
    pub fn of(self, r: &Readings) -> Option<Ratios> {
        let said = |of: std::ops::Range<usize>, but: Option<Reading>| -> Vec<Ratios> { of.filter(|i| but.is_none_or(|b| b as usize != *i)).filter_map(|i| r[i]).collect() };
        let camps = |last: [Option<Ratios>; 3]| melted(&last.into_iter().flatten().collect::<Vec<_>>(), CAMP);
        match self {
            Method::Camps => camps([middle(&said(WHITES, None)), middle(&said(CONTRASTS, None)), None]),
            Method::Regards => camps([middle(&said(WHITES, None)), middle(&said(CONTRASTS, Some(Reading::Even))), r[Reading::EvenAtFiveScales as usize]]),
            Method::Jury => melted(&said(JURY, None), LONE),
            Method::Straightened => {
                let steps = [Reading::Pairs, Reading::Slid, Reading::Crossings].into_iter().filter_map(|k| r[k as usize]);
                melted_by_layer(&said(WHITES, None).into_iter().chain(said(STRAIGHT, None)).chain(steps).collect::<Vec<_>>(), CAMP)
            }
        }
    }
}

/// The steps of `p` read two ways at once: the contrasts, in the order `Reading` names them from `StraightGlow`, and `rest`.
fn by_steps<const N: usize>(p: &Picture, rest: impl Fn(&steps::Scene, &steps::Soft) -> [Option<Ratios>; N] + Sync) -> ([Option<Ratios>; 5], [Option<Ratios>; N]) {
    let Some(on) = &steps::Scene::of(p) else { return ([None; 5], [None; N]) };
    let soft = &on.blurred(1.0);
    std::thread::scope(|s| {
        let near = s.spawn(|| (steps::glow(on), steps::in_unison(on)));
        let rest = s.spawn(|| rest(on, soft));
        let (contours, gone, widths) = (steps::contours(on, soft), steps::drawing_gone(on, soft), steps::widths(on));
        let (glow, in_unison) = near.join().expect("a reading ends");
        ([glow, contours, gone, in_unison, widths], rest.join().expect("a reading ends"))
    })
}

/// Every reading of `p`, given each channel's `lights`, how far its lightest stand over the bare film.
pub fn read(p: &Picture, lights: [f64; 3]) -> Readings {
    let mut out: Readings = [None; READINGS];
    if p.w.min(p.h) < 64 {
        return out;
    }
    let mut lay = |of: &[Reading], r: &[Option<Ratios>]| of.iter().zip(r).for_each(|(k, r)| out[*k as usize] = r.filter(|r| r.iter().all(|v| v.is_finite())));
    use Reading::*;
    lay(&[Lights], &[ratios(lights)]);
    std::thread::scope(|s| {
        let ends = s.spawn(|| {
            let cells = ends::Cells::of(p);
            [ends::no_coloured_light(&cells), ends::one_place(&cells), ends::grey_axis(p), texture::beside_grain(p), texture::even(p), texture::even_at_five_scales(p)]
        });
        let physics = s.spawn(|| physics::Work::of(p).map(|w| physics::all(&w)));
        let straight = s.spawn(|| {
            let p = &p.straightened();
            (by_steps(p, |_, _| []).0, [texture::beside_grain(p), texture::even(p)])
        });
        let (contrasts, rest) = by_steps(p, |on, soft| {
            let patches = steps::Mosaic::of(on, soft);
            [steps::thread(on, &patches), steps::pairs(on, &patches), steps::slid(on), steps::crossings(on)]
        });
        lay(&[Glow, Contours, DrawingGone, InUnison, Widths], &contrasts);
        lay(&[Thread, Pairs, Slid, Crossings], &rest);
        lay(&[NoColouredLight, OnePlace, GreyAxis, BesideGrain, Even, EvenAtFiveScales], &ends.join().expect("a reading ends"));
        lay(&[Shades, Palette, WhiteHeld, AllAsOne, OneLight], &physics.join().expect("a reading ends").unwrap_or_default());
        let (contrasts, textures) = straight.join().expect("a reading ends");
        lay(&[StraightGlow, StraightContours, StraightDrawingGone, StraightInUnison, StraightWidths], &contrasts);
        lay(&[StraightBesideGrain, StraightEven], &textures);
    });
    out
}

/// Each reading settled over a roll's `photos`: one film and one scanner have one spread, so what a reading says of most of
/// them is the film's, and what it says of a few is their light's.
pub fn over_roll(photos: &[Readings]) -> Readings {
    std::array::from_fn(|i| middle(&photos.iter().filter_map(|r| r[i]).collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Ratios = [-0.2, 0.1];

    fn said(of: &[(Reading, Ratios)]) -> Readings {
        let mut r: Readings = [None; READINGS];
        of.iter().for_each(|(k, v)| r[*k as usize] = Some(*v));
        r
    }

    fn near(a: Option<Ratios>, b: Ratios) -> bool {
        a.is_some_and(|a| (0..2).all(|c| (a[c] - b[c]).abs() < 1e-9))
    }

    /// Two camps that agree are heard together; of two that part, the one that stretches the film less is.
    #[test]
    fn of_two_camps_that_part_the_calmer_is_heard() {
        let of = |white: Ratios| Method::Camps.of(&said(&[(Reading::Lights, white), (Reading::Contours, RED)])).unwrap();
        assert!(near(Some(of(RED)), RED));
        let fooled = of([-1.2, 0.1]);
        assert!((fooled[0] - RED[0]).abs() < 0.01, "{fooled:?}");
        // Twin: a plain mean would stand halfway, on neither.
        assert!((fooled[0] - (RED[0] - 1.2) / 2.0).abs() > 0.4);
    }

    #[test]
    fn a_method_hears_its_own_readings_alone() {
        let five = said(&[(Reading::EvenAtFiveScales, RED)]);
        assert!(near(Method::Regards.of(&five), RED));
        assert!(Method::Camps.of(&five).is_none() && Method::Jury.of(&five).is_none());
        let even = said(&[(Reading::Even, RED)]);
        assert!(near(Method::Camps.of(&even), RED) && near(Method::Jury.of(&even), RED) && Method::Regards.of(&even).is_none());
        let straight = said(&[(Reading::StraightEven, RED), (Reading::Even, [0.9, 0.9]), (Reading::Palette, [0.9, 0.9])]);
        assert!(near(Method::Straightened.of(&straight), RED) && !near(Method::Jury.of(&straight), RED));
        assert!([Method::Camps, Method::Regards, Method::Jury, Method::Straightened].iter().all(|m| m.of(&[None; READINGS]).is_none()));
    }

    /// Straightened hears each layer apart: a reading fooled on red alone still speaks for blue.
    #[test]
    fn a_reading_fooled_in_one_layer_speaks_for_the_other() {
        let two = said(&[(Reading::Lights, [-1.2, 0.1]), (Reading::StraightContours, [-0.2, 0.3])]);
        let heard = Method::Straightened.of(&two).unwrap();
        assert!((heard[0] + 0.2).abs() < 0.01 && heard[1] < 0.16, "{heard:?}");
        // Twin: melted whole, the calmer reading speaks alone and blue follows it.
        assert!(melted(&[[-1.2, 0.1], [-0.2, 0.3]], CAMP).unwrap()[1] > 0.29);
    }

    /// A layer starved by the light lies in its toe and moves less than it should: straightened, it moves as the others do.
    #[test]
    fn a_film_straightened_moves_in_its_toe_as_past_it() {
        let laid = |exposure: f32| 0.1 * (exposure / 0.1).exp().ln_1p();
        let film = |from: f32| Picture { w: 2, h: 1, v: vec![[laid(from); 3], [laid(from + 0.1); 3]] };
        let step = |p: &Picture| p.v[1][0] - p.v[0][0];
        let (starved, lit) = (film(-0.05), film(0.8));
        assert!((step(&starved.straightened()) - 0.1).abs() < 1e-4 && (step(&lit.straightened()) - 0.1).abs() < 1e-4);
        // Twin: as it is, the starved layer moves half as much.
        assert!(step(&starved) < 0.06 && step(&lit) > 0.099);
        // Under the bare film the curve goes on, never past what a number holds.
        let bare = Picture { w: 2, h: 1, v: vec![[-0.05; 3], [0.0; 3]] }.straightened();
        assert!(bare.v[0][0] < bare.v[1][0] && bare.v[0][0].is_finite());
    }

    /// What most of a roll's photos say of a reading stands, whatever a few under a coloured light say.
    #[test]
    fn a_roll_hears_most_of_its_photos() {
        let photo = |r: Ratios| said(&[(Reading::Lights, r)]);
        let mut roll = vec![photo(RED); 5];
        roll.extend([photo([1.1, -0.9]), said(&[(Reading::Contours, [0.3, 0.3])])]);
        assert!(near(over_roll(&roll)[Reading::Lights as usize], RED));
        // Twin: the odd photo alone says otherwise.
        assert!(!near(over_roll(&roll[5..])[Reading::Lights as usize], RED));
    }

    /// A film whose red layer spreads less than green's and blue's more, on a picture of soft shapes of every density under
    /// one light, reads as it was made; twin: the same picture on even layers does not.
    #[test]
    fn a_film_reads_as_it_was_made() {
        let (w, h) = (480, 320);
        let made = |spreads: [f32; 3]| {
            let v = (0..w * h).map(|i| {
                let (x, y) = ((i % w) as f32, (i / w) as f32);
                let tone = 0.55 + 0.25 * (x / 37.0).sin() * (y / 29.0).cos() + 0.2 * ((x + 2.0 * y) / 61.0).sin();
                spreads.map(|s| s * tone)
            });
            Picture { w, h, v: v.collect() }
        };
        let read = |spreads: [f32; 3]| {
            let r = read(&made(spreads), spreads.map(f64::from));
            [Method::Camps, Method::Regards, Method::Jury].map(|m| m.of(&r).expect("read").map(f64::exp))
        };
        for r in read([0.8, 1.0, 1.1]) {
            assert!((r[0] - 0.8).abs() < 0.03 && (r[1] - 1.1).abs() < 0.03, "{r:?}");
        }
        for r in read([1.0; 3]) {
            assert!((r[0] - 0.8).abs() > 0.15, "{r:?}");
        }
    }

    /// A picture reduced holds the density of the mean light, not the mean of the densities.
    #[test]
    fn a_picture_is_reduced_in_light() {
        let (w, h) = (2 * SIDE, 100);
        let striped = Picture::held(w, h, (0..w * h).map(|i| [if i % 2 == 0 { 0.0 } else { 2.0 }; 3]).collect());
        assert_eq!((striped.w, striped.h, striped.v.len()), (SIDE, 50, SIDE * 50));
        let want = -(0.505f32).log10();
        assert!(striped.v.iter().all(|p| (p[1] - want).abs() < 1e-4), "{:?}", striped.v[0]);
        // Twin: the mean density stands far denser.
        assert!((want - 1.0).abs() > 0.5);
        let third = Picture::held(SIDE + 400, 60, vec![[0.7; 3]; (SIDE + 400) * 60]);
        assert!(third.w == SIDE && third.v.iter().all(|p| (p[0] - 0.7).abs() < 1e-4), "a box over a part of a pixel");
    }
}
