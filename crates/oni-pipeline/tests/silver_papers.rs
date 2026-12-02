//! Ilford Multigrade FB Classic's seven grades as `scripts/silver-papers.py` bakes them: each its sheet's curve, traced
//! within its printed ISO range, rising, one on the three channels; grade 2 laid on its useful range, every grade on grade
//! 2's span and lift at its own exposure, a scene grey printed where ONI Default prints it, so the grades part in order
//! where each grade's own useful range would cancel them; a black and white photo printed on one shows no cast. Each
//! verdict has a twin.

use oni_pipeline::{conversion, paper};
use oni_render::{Paper, cpu};
use oni_settings::{ConversionMode, PaperStock, PipelineSettings};
use serde::Deserialize;

const GRADES: [&str; 7] = ["00", "0", "1", "2", "3", "4", "5"];
/// The ISO 6846 ranges the sheet prints for filters 00 to 5 (page 1), and how near the trace lies: its toe at 0.04 over
/// D-min lies where a stroke's width moves the reading by several hundredths of a log.
const ISO_RANGE: [f64; 7] = [170.0, 140.0, 110.0, 95.0, 80.0, 60.0, 50.0];
const RANGE_NEAR: f64 = 10.0;
/// The odds a stop lays on a share, and where the pure inversion and ONI Default show a scene grey.
const STOP_ODDS: f64 = 1.8594;

fn grey_share() -> f64 {
    1.055 * 0.184f64.powf(1.0 / 2.4) - 0.055
}

fn grade(g: &str) -> PaperStock {
    let key = format!("ilford-multigrade-fb-classic-{g}");
    PaperStock::all().into_iter().find(|p| p.key() == key).expect("a shipped grade")
}

#[derive(Deserialize)]
struct Profile {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    log_exposure: Vec<f64>,
    density_curves: Vec<[f64; 3]>,
    crosstalk: [[f64; 3]; 3],
}

#[derive(Deserialize)]
struct Look {
    curves: Vec<[f64; 3]>,
    crosstalk: [[f64; 3]; 3],
    primaries: [[f64; 3]; 3],
    floor: [f64; 3],
    latitude: f64,
    lift: f64,
    provenance: Baked,
}

#[derive(Deserialize)]
struct Baked {
    exposure: f64,
}

/// A grade's sheet curve: its density on log E.
struct Curve {
    log: Vec<f64>,
    density: Vec<f64>,
}

impl Curve {
    fn of(p: PaperStock) -> (Curve, Data) {
        let data = serde_json::from_str::<Profile>(&paper::source(p).expect("a data sheet's paper")).unwrap().data;
        (Curve { log: data.log_exposure.clone(), density: data.density_curves.iter().map(|d| d[1]).collect() }, data)
    }

    fn at(&self, log: f64) -> f64 {
        let k = self.log.partition_point(|&x| x <= log).clamp(1, self.log.len() - 1) - 1;
        let t = ((log - self.log[k]) / (self.log[k + 1] - self.log[k])).clamp(0.0, 1.0);
        self.density[k] + t * (self.density[k + 1] - self.density[k])
    }

    /// The log E where the density first reaches `d`.
    fn reaching(&self, d: f64) -> f64 {
        let k = self.density.partition_point(|&x| x < d).clamp(1, self.density.len() - 1) - 1;
        let span = self.density[k + 1] - self.density[k];
        let t = if span > 0.0 { ((d - self.density[k]) / span).clamp(0.0, 1.0) } else { 1.0 };
        self.log[k] + t * (self.log[k + 1] - self.log[k])
    }

    /// The ISO 6846 range x 100 on a log axis read `scale` times its own.
    fn iso_range(&self, scale: f64) -> f64 {
        let (floor, top) = (self.density[0], self.density[self.density.len() - 1]);
        100.0 * scale * (self.reaching(floor + 0.9 * (top - floor)) - self.reaching(floor + 0.04))
    }

    /// Where a print shows the window's share `u` between its own ends, its exposure at the bare film `exposure`,
    /// spanning `span` of log E, its odds raised by `gain`.
    fn shown(&self, exposure: f64, span: f64, gain: f64, u: f64) -> f64 {
        let lifted = |s: f64| gain * s / (1.0 + (gain - 1.0) * s);
        let light = |s: f64| 10f64.powf(-self.at(exposure - span * lifted(s)));
        (light(u) - light(0.0)) / (light(1.0) - light(0.0))
    }
}

fn halved(mut low: f64, mut high: f64, f: impl Fn(f64) -> f64, target: f64) -> f64 {
    let rising = f(high) > f(low);
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if (f(mid) < target) == rising { low = mid } else { high = mid }
    }
    0.5 * (low + high)
}

/// The screen code's slope at a scene grey of a print showing `shown`.
fn slope_at_grey(shown: impl Fn(f64) -> f64) -> f64 {
    let code = |v: f64| 1.055 * v.max(0.0031308).powf(1.0 / 2.4) - 0.055;
    let (g, h) = (grey_share(), 0.06);
    (code(shown(g + h)) - code(shown(g - h))) / (2.0 * h)
}

/// The grade as a negative at rest prints it.
fn printed(p: PaperStock) -> Paper {
    conversion::stage47(&PipelineSettings { print_paper: Some(p), ..PipelineSettings::rest(ConversionMode::Negative, true) }).paper().expect("a paper")
}

fn look(p: PaperStock) -> Look {
    serde_json::from_str(&p.entry().expect("its file").look).unwrap()
}

#[test]
fn each_grade_is_its_sheets_curve_within_its_printed_iso_range_rising_on_one_channel() {
    for (g, sheet) in GRADES.iter().zip(ISO_RANGE) {
        let (curve, data) = Curve::of(grade(g));
        let traced = curve.iso_range(1.0);
        println!("grade {g}: R{traced:.1} traced, R{sheet} printed, Dmax {:.3}", curve.density[curve.density.len() - 1]);
        assert!((traced - sheet).abs() < RANGE_NEAR, "grade {g}: R{traced}");
        // Twin: read on a log axis a quarter longer, the trace misses the sheet's range.
        assert!((curve.iso_range(1.25) - sheet).abs() > RANGE_NEAR, "grade {g}");
        let rising = |v: &[f64]| v.windows(2).all(|w| w[1] >= w[0]);
        let l = look(grade(g));
        let falling: Vec<f64> = l.curves.iter().map(|c| -c[0]).collect();
        assert!(rising(&curve.density) && rising(&falling), "grade {g}: its density rises with exposure and falls with the share");
        let one = |rows: &[[f64; 3]]| rows.iter().all(|r| r[0] == r[1] && r[1] == r[2]);
        let identity = |m: &[[f64; 3]; 3]| (0..3).all(|i| (0..3).all(|j| m[i][j] == if i == j { 1.0 } else { 0.0 }));
        assert!(one(&data.density_curves) && one(&l.curves) && l.floor[0] == l.floor[1] && l.floor[1] == l.floor[2], "grade {g}: one curve");
        assert!(identity(&data.crosstalk) && identity(&l.crosstalk) && identity(&l.primaries), "grade {g}: no dye");
        // Twins: a curve with two nodes swapped is caught falling, and a colour paper holds three curves.
        let mut swapped = curve.density.clone();
        swapped.swap(100, 160);
        assert!(!rising(&swapped));
        #[derive(Deserialize)]
        struct Curves {
            curves: Vec<[f64; 3]>,
        }
        let royal: Curves = serde_json::from_str(&PaperStock::of("kodak-royal-digital").entry().expect("its file").look).unwrap();
        assert!(!one(&royal.curves));
    }
}

#[test]
fn every_grade_takes_grade_2s_span_and_lift_at_the_exposure_that_prints_a_scene_grey_where_oni_default_does() {
    let two = look(grade("2"));
    let at_default = oni_settings::paper::luminance(printed(PaperStock::ONI_DEFAULT).shown([grey_share() as f32; 3]));
    // Where Exposure at +1.5 stops lays a scene grey on the pure inversion, the light the bake solves for.
    let raised = STOP_ODDS.powf(1.5);
    let lifted = raised * grey_share() / (1.0 + (raised - 1.0) * grey_share());
    let target = ((lifted + 0.055) / 1.055).powf(2.4) as f32;
    for g in GRADES {
        let (p, l) = (grade(g), look(grade(g)));
        let (curve, _) = Curve::of(p);
        assert!(l.latitude == two.latitude && l.lift == two.lift, "grade {g}: grade 2's span and lift");
        // The look is its sheet's curve at its own exposure under that span and lift, as the app prints it.
        let q = printed(p);
        let gain = STOP_ODDS.powf(l.lift);
        let off = (0..=40).map(|i| i as f64 / 40.0).map(|u| (f64::from(q.shown([u as f32; 3])[1]) - curve.shown(l.provenance.exposure, l.latitude, gain, u)).abs()).fold(0.0, f64::max);
        let grey = oni_settings::paper::luminance(q.shown([grey_share() as f32; 3]));
        println!("grade {g}: exposure {:.4}, its look within {off:.1e} of its sheet's curve, a scene grey at {grey:.4} ({target:.4}, ONI Default {at_default:.4})", l.provenance.exposure);
        // Within the tolerance every paper keeps of ONI Default's grey (`every_paper`).
        assert!(off < 2e-3 && (grey - target).abs() < 1e-3 && (grey - at_default).abs() < 5e-3, "grade {g}: {off} {grey}");
        // Twin: its exposure a tenth of a log further prints the grey elsewhere.
        let moved = curve.shown(l.provenance.exposure + 0.1, l.latitude, gain, grey_share());
        assert!((moved - f64::from(target)).abs() > 0.01, "grade {g}: {moved}");
    }
}

#[test]
fn grade_2_lays_the_window_on_its_useful_range_and_another_grade_does_not() {
    let ends = |g: &str| {
        let (curve, _) = Curve::of(grade(g));
        let q = printed(grade(g));
        let (floor, top) = (curve.density[0], curve.density[curve.density.len() - 1]);
        let at = |t: f32| f64::from(q.dyed(q.amounts([t; 3]))[1]);
        ((at(0.0) - 0.9 * top).abs(), (at(1.0) - floor - 0.04).abs())
    };
    let (black, white) = ends("2");
    println!("grade 2: the bare film {black:.1e} off 0.9 Dmax, the window's white {white:.1e} off D-min + 0.04");
    assert!(black < 5e-3 && white < 5e-3);
    // Twin: grade 5, moved to print the grey, lays neither end there.
    let (black, white) = ends("5");
    assert!(black > 0.05 && white > 0.01, "{black} {white}");
}

#[test]
fn the_grades_part_in_order_at_a_scene_grey_where_each_ones_useful_range_would_cancel_them() {
    let target = f64::from(oni_settings::paper::luminance(printed(PaperStock::ONI_DEFAULT).shown([grey_share() as f32; 3])));
    let (mut shipped, mut each_own) = (Vec::new(), Vec::new());
    for g in GRADES {
        let q = printed(grade(g));
        shipped.push(slope_at_grey(|u| f64::from(q.shown([u as f32; 3])[1])));
        // The rule every colour sheet takes, on this grade alone: its own useful range, its own lift.
        let (curve, _) = Curve::of(grade(g));
        let (floor, top) = (curve.density[0], curve.density[curve.density.len() - 1]);
        let (white, black) = (curve.reaching(floor + 0.04), curve.reaching(0.9 * top));
        let stops = halved(0.0, 6.0, |s| curve.shown(black, black - white, STOP_ODDS.powf(s), grey_share()), target);
        each_own.push(slope_at_grey(|u| curve.shown(black, black - white, STOP_ODDS.powf(stops), u)));
    }
    println!("slopes at grey, 00 to 5: {shipped:.3?}; on each grade's own useful range {each_own:.3?}");
    let ordered = |s: &[f64]| s[2..].windows(2).all(|w| w[0] < w[1]) && s[0] < s[2] && s[1] < s[2];
    assert!(ordered(&shipped), "{shipped:?}");
    // Twin: each grade's own useful range lays grade 1 harder than grade 2.
    assert!(!ordered(&each_own), "{each_own:?}");
}

#[test]
fn a_black_and_white_photo_on_a_grade_shows_no_cast() {
    let pixels: Vec<[f32; 4]> = (0..64)
        .map(|i| {
            let t = i as f32 / 63.0;
            [10f32.powf(-(0.3 + 1.4 * t)), 10f32.powf(-(0.5 + 0.9 * t * t)), 10f32.powf(-(0.4 + 1.8 * (1.0 - t))), 1.0]
        })
        .collect();
    let worst = |s: &PipelineSettings| {
        let k = conversion::stage47(s);
        pixels.iter().map(|p| cpu::stage47(*p, &k)).map(|v| (v[0] - v[1]).abs().max((v[2] - v[1]).abs())).fold(0.0f32, f32::max)
    };
    for g in GRADES {
        let mono = PipelineSettings { print_paper: Some(grade(g)), ..PipelineSettings::rest(ConversionMode::Monochrome, true) };
        assert!(mono.paper() == Some(grade(g)) && worst(&mono) < 1e-6, "grade {g}: {}", worst(&mono));
        // Twin: the same scan read as a colour negative on the grade shows its colours.
        let colour = PipelineSettings { mode: ConversionMode::Negative, ..mono.clone() };
        assert!(worst(&colour) > 1e-3, "grade {g}");
    }
}
