//! Every virtual stock at rest on its reference, printed on Endura Premier: a neutral scene lit at its white prints its white
//! as Portra 800's, its sheet's crossovers under a ceiling. Each has a twin.

mod common;

use common::{V4, graph, lift_of};
use oni_pipeline::film::{self, GREY, cie};
use oni_pipeline::{Pipeline, Request, conversion};
use oni_render::cpu;
use oni_settings::virtual_film::Balance;
use oni_settings::{ConversionMode, PaperStock, PipelineSettings, VirtualStock};

/// A neutral ramp of the scene in stops about its grey, the white a 90 % reflectance at +2.3.
const STOPS: [f32; 7] = [-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 2.3];
const GREY_AT: usize = 3;
const WHITE: usize = 6;

/// The white's luma off Portra 800's in stops, each film's grey axis tinted there as its sheet's is.
const WHITE_SPREAD: f32 = 0.12;
/// The ramp's widest chroma and a light step's (L* 80 up): each channel's window spans the bare film to a scene white and
/// each sheet's layers cross between, up to 20.1 in 160NC's mids, 5.4 in the lights; their numbers are printed, the
/// owner judging them in each film's preset (owner's call), these ceilings a guard against a broken bake.
const CHROMA: f32 = 25.0;
const LIGHT_CHROMA: f32 = 9.0;
/// A reversal film's, read from its densest to its clear film: its sheet's layers cross wider, up to 25.3 in Velvia 50's
/// mids and 11.5 at L* 80.
const SLIDE_CHROMA: f32 = 27.0;
const SLIDE_LIGHT_CHROMA: f32 = 12.0;

/// A digital photo on `stock` at rest, its halation, colour laws and neighbourhood stages off, on Endura Premier's own black
/// where its enlarger rests.
fn on(stock: VirtualStock) -> PipelineSettings {
    let mut s = PipelineSettings::rest(ConversionMode::Digital, true).on_stock(stock).per_pixel_only();
    s.halation.amount = 0.0;
    s.print_paper = Some(PaperStock::of("kodak-endura-premier"));
    (s.print.black_lift, s.print.white_lift) = s.paper().and_then(|p| p.rests()).map_or((0.0, 0.0), |r| r.lifts());
    (s.print.colour_sauce, s.print.hue_bands) = (Some(0.0), Some(0.0));
    s
}

/// The print of a scene light lit at the film's white, through the CPU references of the chain, as the eye reads it on
/// the paper's own white: each channel over that white's, the white's luma kept.
fn printed(stock: VirtualStock, s: &PipelineSettings, light: f32) -> [f32; 3] {
    let st = film::stock(stock);
    let scan = cpu::virtual_negative([light, light, light, 1.0], &st.kernel_at(0.0), &st.table);
    let k = conversion::stage47(s);
    let p = cpu::stage47(scan, &k);
    let white = k.paper().map_or([1.0; 3], |q| q.white);
    let luma = oni_render::LUMA.iter().zip(white).map(|(w, v)| w * v).sum::<f32>();
    std::array::from_fn(|c| p[c] / white[c] * luma)
}

fn luma(p: [f32; 3]) -> f32 {
    oni_render::LUMA.iter().zip(p).map(|(w, v)| w * v).sum()
}

/// A print's CIELAB lightness and chroma, read on D65 from linear Rec. 2020.
fn lab(p: [f32; 3]) -> (f32, f32) {
    let xyz = film::bake::apply(&film::bake::rec2020_to_xyz(), p.map(f64::from));
    let white = film::bake::apply(&film::bake::rec2020_to_xyz(), [1.0; 3]);
    let f = |t: f64| if t > (6.0f64 / 29.0).powi(3) { t.cbrt() } else { t / (3.0 * (6.0f64 / 29.0).powi(2)) + 4.0 / 29.0 };
    let [fx, fy, fz] = std::array::from_fn(|c| f(xyz[c] / white[c]));
    ((116.0 * fy - 16.0) as f32, (500.0 * (fx - fy)).hypot(200.0 * (fy - fz)) as f32)
}

/// The ramp's prints: each step's CIELAB lightness and chroma, the grey's green and the white's luma.
struct Ramp {
    steps: Vec<(f32, f32)>,
    grey: f32,
    white: f32,
}

fn ramp(stock: VirtualStock, s: &PipelineSettings) -> Ramp {
    let prints: Vec<[f32; 3]> = STOPS.iter().map(|h| printed(stock, s, GREY * h.exp2())).collect();
    Ramp { steps: prints.iter().map(|p| lab(*p)).collect(), grey: prints[GREY_AT][1], white: luma(prints[WHITE]) }
}

impl Ramp {
    fn chroma(&self) -> f32 {
        self.steps.iter().map(|(_, c)| *c).fold(0.0, f32::max)
    }

    fn light_chroma(&self) -> f32 {
        self.steps.iter().filter(|(l, _)| *l >= 80.0).map(|(_, c)| *c).fold(0.0, f32::max)
    }
}

/// Every stock's neutral ramp and white, a negative's against Portra 800's, a slide's against Ektachrome E100's; twins, a red
/// gain off the reference moves the colour, and a silver ramp prints hueless, Lighting's exposure moving its grey.
#[test]
fn every_stock_prints_its_white_as_its_kinds_default_and_its_crossovers_under_a_ceiling() {
    common::with_reversal_films();
    let white_of = |key: &'static str| ramp(VirtualStock::of(key), &on(VirtualStock::of(key))).white;
    let (portra, slide) = (white_of("kodak-portra-800"), white_of("kodak-ektachrome-e100"));
    println!("stock: L* and C*ab from -3 to +2.3 stops · grey · white luma (Portra 800 {portra:.4}) · twin's widest C*ab");
    for stock in common::sheets() {
        let s = on(stock);
        let mut off = s.clone();
        off.gains.stops[0] += 0.2;
        let (held, twin) = (ramp(stock, &s), ramp(stock, &off));
        let steps: Vec<String> = held.steps.iter().map(|(l, c)| format!("L{l:.0} C{c:.1}")).collect();
        println!("{:<28} {} · {:.4} · {:.4} · {:.1}", stock.name(), steps.join(" "), held.grey, held.white, twin.chroma());
        if stock.is_silver() {
            // Silver prints its ramp without a hue, its white on its own curve's contrast; twin, Lighting's exposure off.
            assert!(held.chroma() < 0.01, "{stock:?}: a neutral prints at C*ab {}", held.chroma());
            let darker = ramp(stock, &PipelineSettings { print: oni_settings::tone::Print { exposure: s.print.exposure + 0.2, ..s.print }, ..s.clone() });
            assert!((darker.grey - held.grey).abs() > 1e-2, "{stock:?}: twin, Lighting moved, its grey at {}", darker.grey);
            continue;
        }
        let (kind, name) = if stock.entry().reversal { (slide, "Ektachrome E100's") } else { (portra, "Portra 800's") };
        assert!((held.white / kind).log2().abs() < WHITE_SPREAD, "{stock:?}: its white {}, {name} {kind}", held.white);
        let (chroma, light) = if stock.entry().reversal { (SLIDE_CHROMA, SLIDE_LIGHT_CHROMA) } else { (CHROMA, LIGHT_CHROMA) };
        assert!(held.chroma() < chroma && held.light_chroma() < light, "{stock:?}: a neutral prints at C*ab {}", held.chroma());
        // The red gain moves the ramp's colour, toward the film's own cast or away from it.
        let moved = held.steps.iter().zip(&twin.steps).map(|(a, b)| (a.1 - b.1).abs()).fold(0.0f32, f32::max);
        assert!(moved > 1.0, "{stock:?}: twin, the red gain off its reference, moves the ramp's C*ab by {moved} only");
    }
}

/// A tungsten stock's scene stands at its lamp: under daylight, the scene a daylight stock sees as neutral, its print
/// turns blue. Twin: a daylight stock prints that scene far less blue.
#[test]
fn a_tungsten_stock_turns_a_daylight_scene_blue() {
    let daylight = |stock: VirtualStock| {
        let to_white = oni_settings::white::relative(oni_settings::white::uv(stock.white().unwrap()), oni_settings::white::anchor(true));
        let day = oni_settings::white::relative(oni_settings::white::uv(VirtualStock::of("kodak-portra-800").white().unwrap()), oni_settings::white::anchor(true));
        // A grey under D55, as the decode reads it, then lit at the stock's white.
        let decoded = oni_settings::white::apply(&oni_settings::white::inverse(&day.map(|r| r.map(f64::from))), [f64::from(GREY); 3]);
        let lit: [f64; 3] = std::array::from_fn(|r| (0..3).map(|c| f64::from(to_white[r][c]) * decoded[c]).sum());
        let st = film::stock(stock);
        // On the paper's own tone, before the lift its bake lays on the middle tones.
        let mut s = on(stock);
        s.print.exposure -= s.paper().map_or(0.0, lift_of);
        let k = conversion::stage47(&s);
        let p = cpu::stage47(cpu::virtual_negative([lit[0] as f32, lit[1] as f32, lit[2] as f32, 1.0], &st.kernel_at(0.0), &st.table), &k);
        let white = k.paper().map_or([1.0; 3], |q| q.white);
        let luma = oni_render::LUMA.iter().zip(white).map(|(w, v)| w * v).sum::<f32>();
        [p[0] / white[0] * luma, p[1] / white[1] * luma, p[2] / white[2] * luma]
    };
    for (tungsten, day) in [("kodak-vision3-500t", "kodak-vision3-250d"), ("fujifilm-160nl", "fujifilm-160ns")] {
        let [t, d] = [tungsten, day].map(|key| daylight(VirtualStock::of(key)));
        println!("a D55 grey on {tungsten} {t:?}, on {day} {d:?}");
        assert!(t[2] / t[0] > 1.5 * d[2] / d[0], "{tungsten} {t:?}, {day} {d:?}");
    }
}

/// Each stock's light is its profile's: the white it stands at is the chromaticity of the spectrum its bake reads.
/// Twin: the two lights are far apart.
#[test]
fn a_stocks_white_is_the_spectrum_its_bake_reads() {
    let xy = |spd: &[f64; cie::WAVELENGTHS]| {
        let sum = |cmf: &[f64; cie::WAVELENGTHS]| (0..cie::WAVELENGTHS).map(|l| spd[l] * cmf[l]).sum::<f64>();
        let (x, y, z) = (sum(&cie::X), sum(&cie::Y), sum(&cie::Z));
        (x / (x + y + z), y / (x + y + z))
    };
    for stock in common::sheets() {
        let (want, got) = (xy(film::reference_light(stock)), stock.balance().xy().expect("a data sheet's light"));
        assert!((want.0 - got.0).abs() < 2e-5 && (want.1 - got.1).abs() < 2e-5, "{stock:?}: {want:?} {got:?}");
    }
    let (d, t) = (Balance::Daylight.xy().unwrap(), Balance::Tungsten.xy().unwrap());
    assert!((d.0 - t.0).abs() > 0.1);
    assert!(Balance::Scene.xy().is_none() && VirtualStock::NEUTRAL.balance() == Balance::Scene, "a neutral film keeps the scene's own light");
}

/// Each stock bakes once, lazily, at its first use: its time and the table it holds. Twin: two stocks hold two tables.
#[test]
fn each_stock_bakes_at_its_first_use_and_holds_one_table() {
    for stock in common::sheets() {
        let start = std::time::Instant::now();
        let st = film::stock(stock);
        let first = start.elapsed();
        let again = std::time::Instant::now();
        assert!(std::ptr::eq(st, film::stock(stock)), "{stock:?} is baked once");
        let bytes = st.table.len() * std::mem::size_of::<[f32; 4]>();
        println!("{:<28} baked in {:>6.1} ms, then {:>5.1} µs; table {} KB", stock.name(), first.as_secs_f64() * 1e3, again.elapsed().as_secs_f64() * 1e6, bytes / 1024);
    }
    assert!(!std::ptr::eq(film::stock(VirtualStock::of("kodak-portra-800")), film::stock(VirtualStock::of("kodak-portra-800-push-1"))));
}

/// The GPU chain on every stock: a neutral scene ramp lit at the stock's white, rendered as the editor renders a
/// digital photo, prints within the CPU references' ceiling, a black and white film's
/// without a hue. Twin: on a colour stock, the same scene lit at the other light prints its white coloured.
#[test]
fn the_gpu_prints_every_stocks_neutral_ramp_neutral() {
    let Some(mut g) = graph("the_gpu_prints_every_stocks_neutral_ramp_neutral") else { return };
    let mut pipeline = Pipeline::new();
    for stock in common::sheets() {
        let s = on(stock);
        let scene = |white: oni_settings::white::White| -> Vec<V4> {
            let m = oni_settings::white::relative(oni_settings::white::uv(white), oni_settings::white::anchor(true));
            let back = oni_settings::white::inverse(&m.map(|r| r.map(f64::from)));
            STOPS.iter().map(|h| {
                let v = oni_settings::white::apply(&back, [f64::from(GREY * h.exp2()); 3]);
                [v[0] as f32, v[1] as f32, v[2] as f32, 1.0]
            }).collect()
        };
        let render = |g: &mut oni_graph::Graph, pipeline: &mut Pipeline, pixels: &[V4]| {
            let source = g.upload(pixels.len() as u32, 1, pixels).unwrap();
            pipeline.render(g, &source, &s, &Request::default(), &Default::default(), None).unwrap().1
        };
        // As the eye reads the print on the paper's own white.
        let white = conversion::stage47(&s).paper().map_or([1.0; 3], |q| q.white);
        let luma = oni_render::LUMA.iter().zip(white).map(|(w, v)| w * v).sum::<f32>();
        let seen = |p: &V4| lab(std::array::from_fn(|c| p[c] / white[c] * luma)).1;
        let lit = render(&mut g, &mut pipeline, &scene(stock.white().unwrap()));
        let worst = lit.iter().map(seen).fold(0.0, f32::max);
        let other = match stock.balance() {
            Balance::Daylight => VirtualStock::of("kodak-vision3-500t").white().unwrap(),
            Balance::Tungsten => VirtualStock::of("kodak-portra-800").white().unwrap(),
            Balance::Scene => unreachable!("a data sheet's film names its light"),
        };
        let twin = render(&mut g, &mut pipeline, &scene(other)).iter().map(seen).fold(0.0, f32::max);
        let twin_white = seen(&render(&mut g, &mut pipeline, &scene(other))[WHITE]);
        println!("{:<28} GPU widest C*ab {worst:.2}, lit at the other light {twin:.1}; at the white {:.2} and {twin_white:.1}", stock.name(), seen(&lit[WHITE]));
        if stock.is_silver() {
            // Silver prints any light without a hue; the colour stocks' twins show the check sees one.
            assert!(worst < 0.01 && twin < 0.01, "{stock:?}: {lit:?}");
            continue;
        }
        assert!(worst < CHROMA, "{stock:?}: {lit:?}");
        // The two points lay the ramp neutral on the film's own light; another light's colours it, its white clipped first.
        assert!(twin > worst + 5.0, "{stock:?}: twin's ramp at C*ab {twin} only, its white {twin_white}");
    }
}
