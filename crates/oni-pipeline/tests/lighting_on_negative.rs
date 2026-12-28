//! Lighting on the negative in every pipe: at rest laid nowhere, a print of format 58 as format 64's; Exposure
//! holding Prepare's black and white, its grey where the film's own stop lays it, a gain by the black; colour kept as the
//! print brightens; Contrast about the grey; the filters tinting, the grey's weight held; every print finite and
//! monotone past the curves' ends; the GPU its reference. Each verdict has a twin.

mod common;
#[path = "paper/frames.rs"]
mod frames;

use common::{V4, graph, judge, lift_of, mapped, noise, oklab, whole};
use frames::*;
use oni_graph::Image;
use oni_pipeline::{conversion, film, stages};
use oni_render::{Negative, Stage47, cpu};
use oni_settings::tone::Print;
use oni_settings::{ConversionMode, PaperStock, PipelineSettings, VirtualStock};

fn slide() -> PipelineSettings {
    let mut s = PipelineSettings::rest(ConversionMode::Positive, true);
    s.gains.stops = [0.3, 0.0, -0.4];
    s
}

/// Every pipe Lighting reaches, each at Lighting's rest, some with the print's other tools moved, as a sidecar of format
/// 58 held them, read through this format's migration.
fn pipes() -> Vec<(&'static str, PipelineSettings)> {
    stored_pipes().into_iter().map(|(label, s)| (label, stored(&s))).collect()
}

fn stored_pipes() -> Vec<(&'static str, PipelineSettings)> {
    let frontier = PipelineSettings { print_paper: Some(PaperStock::of("fujifilm-frontier-sp-3000")), ..digital() };
    vec![
        ("Endura Premier, negative", endura(prepared_negative())),
        ("Endura Premier, digital", endura(digital())),
        ("Endura Premier, black and white", endura(mono())),
        ("slide", slide()),
        ("paper, negative", prepared_negative()),
        ("paper, digital", digital()),
        ("paper, black and white", mono()),
        ("paper, Frontier", frontier),
        ("no paper, negative", unpapered(prepared_negative())),
        ("no paper, digital", unpapered(digital())),
        ("no paper, black and white", unpapered(mono())),
    ]
}

/// A scan noise and a virtual negative's scan.
fn pixels() -> Vec<V4> {
    let stock = film::stock(VirtualStock::of("kodak-portra-800"));
    let mut pixels: Vec<V4> = noise(17, 13, 7, 0.0, 1.5).iter().map(|p| cpu::virtual_negative(*p, &stock.kernel, &stock.table)).collect();
    pixels.extend(noise(17, 13, 8, 0.0, 1.0));
    pixels
}

/// `s` as a sidecar of format 58 held it, a digital photo on its film's reference of then, read through this format's
/// migration, then on its paper named again: the migration takes a format's default paper away.
fn stored(s: &PipelineSettings) -> PipelineSettings {
    stored_as(s, 58)
}

/// `s` as a sidecar of `format` held it, read as `stored` reads it.
fn stored_as(s: &PipelineSettings, format: i64) -> PipelineSettings {
    let then = s.film().map_or_else(|| s.clone(), |f| oni_settings::migrate::datasheet::on_former(s, f.stock));
    let mut value = serde_json::to_value(oni_settings::migrate::departure::stored_at(&oni_settings::document::Document::of(then), format)).unwrap();
    value["version"] = format.into();
    let read = oni_settings::migrate::document(&serde_json::to_vec(&value).unwrap()).unwrap().document.settings;
    PipelineSettings { print_paper: s.print_paper, ..read }
}

/// Each pipe's print of `pixels` on the CPU, as its bits.
fn bits(s: &PipelineSettings) -> Vec<u32> {
    let k = conversion::stage47(s);
    pixels().iter().flat_map(|p| cpu::stage47(*p, &k)).map(f32::to_bits).collect()
}

#[test]
fn every_pipe_at_lightings_rest_lays_nothing_and_format_58_prints_as_64() {
    for (label, s) in pipes() {
        assert!(conversion::stage47(&s).negative.is_none(), "{label}: Lighting at rest lays nothing on the negative");
    }
    // At Lighting's rest, format 58 prints every scanned pipe to the bit as format 64 holding Exposure as its departure
    // does, every later format read alike. A digital photo moves onto its data sheet at format 60.
    let mut compared = 0;
    for ((label, then), (_, s)) in pipes().into_iter().zip(stored_pipes()).filter(|(_, (_, s))| s.film().is_none()) {
        assert!(bits(&then) == bits(&stored_as(&s, 64)), "{label}: format 58 prints otherwise");
        compared += 1;
    }
    assert!(compared >= 7, "{compared} pipes compared");
    // Twin: a negative stored at 58 read as 64's, its Exposure the former rest taken whole, moves.
    let (label, negative) = stored_pipes().remove(0);
    let mut value = serde_json::to_value(oni_settings::migrate::departure::stored_at(&oni_settings::document::Document::of(negative.clone()), 58)).unwrap();
    value["version"] = 64.into();
    let unmigrated = oni_settings::migrate::document(&serde_json::to_vec(&value).unwrap()).unwrap().document.settings;
    assert!(bits(&unmigrated) != bits(&stored(&negative)), "{label}: read unmigrated, it prints the same");
}

/// Scene patches in linear Rec. 2020: greys over seven stops, then colours at three levels.
fn scene() -> Vec<V4> {
    let mut out: Vec<V4> = (0..15).map(|i| [0.184 * 2f32.powf(-4.0 + 0.5 * i as f32); 3]).map(|g| [g[0], g[1], g[2], 1.0]).collect();
    let hues = [[0.6, 0.15, 0.08], [0.12, 0.45, 0.1], [0.08, 0.12, 0.55], [0.5, 0.4, 0.08], [0.45, 0.12, 0.4], [0.1, 0.4, 0.45], [0.42, 0.24, 0.16]];
    for level in [0.25f32, 0.6, 1.4, 3.0] {
        out.extend(hues.iter().map(|h| [h[0] * level, h[1] * level, h[2] * level, 1.0]));
    }
    out
}

/// A scanned negative shot on `stock`'s profile, read as Prepare the Roll reads its own reference.
fn shot_on(stock: VirtualStock) -> PipelineSettings {
    let s = film::on_reference(stock, &stock.reference());
    // Its colours read under Lighting alone, neither Colour sauce nor Hue bands on them.
    let print = oni_settings::tone::Print { colour_sauce: Some(0.0), hue_bands: Some(0.0), ..Default::default() };
    PipelineSettings { mode: ConversionMode::Negative, print, ..s }
}

/// `scene` exposed `stops` over on `stock` and scanned.
fn scanned(stock: VirtualStock, stops: f32) -> Vec<V4> {
    let baked = film::stock(stock);
    let k = baked.kernel_at(stops);
    scene().iter().map(|p| cpu::virtual_negative(*p, &k, &baked.table)).collect()
}

fn lit(s: &PipelineSettings, f: impl Fn(&mut Print)) -> PipelineSettings {
    let mut t = s.clone();
    f(&mut t.print);
    t
}

fn rgb(v: V4) -> [f32; 3] {
    [v[0], v[1], v[2]]
}

/// Oklab of a print's linear Rec. 2020 light, clipped to the screen as the render's output is.
fn lab(v: [f32; 3]) -> [f64; 3] {
    let m = [[1.660_49, -0.587_641, -0.072_850], [-0.124_550, 1.132_9, -0.008_349], [-0.018_150, -0.100_579, 1.118_73]];
    let v = v.map(|x| f64::from(x.clamp(0.0, 1.0)));
    oklab(std::array::from_fn(|r| (0..3).map(|c| m[r][c] * v[c]).sum::<f64>().max(0.0)))
}

/// The scan pixel holding densities `d` through the frame's own gains, a slide's as its own reading takes them.
fn scan_of(s: &PipelineSettings, d: [f32; 3]) -> V4 {
    let pedestal = oni_settings::axis::density_axis::pedestal(s.density_ceiling);
    let light: [f32; 3] = std::array::from_fn(|c| 10f32.powf(-d[c]) / s.gains.stops[c].exp2() - pedestal);
    [light[0], light[1], light[2], 1.0]
}

fn printed(pixels: &[V4], k: &Stage47) -> Vec<[f32; 3]> {
    pixels.iter().map(|p| rgb(cpu::stage47(*p, k))).collect()
}

/// The scan of tone `t` of the frame's window, 0 where it prints black and 1 where it prints white: a negative's bare film
/// and densest read, a slide's densest read and bare film.
fn at_share(s: &PipelineSettings, t: f32) -> V4 {
    let (black, white) = oni_pipeline::paper::printed_ends(s);
    scan_of(s, std::array::from_fn(|c| black[c] + t * (white[c] - black[c])))
}

/// `k`'s Exposure of `stops` laid unanchored, in the film's log exposure as its development takes a stop.
fn unanchored(k: Stage47, stops: f32) -> Stage47 {
    Stage47 { negative: k.negative.map(|n| Negative { odds: 0.0, shift: n.shift.map(|v| v + stops * std::f32::consts::LOG10_2), ..n }), ..k }
}

#[test]
fn exposure_holds_prepares_black_and_white_and_moves_the_grey_as_the_films_stop() {
    for (label, s) in pipes() {
        let rest = conversion::stage47(&s);
        let shown = |k: &Stage47, t: f32| luma(rgb(cpu::stage47(at_share(&s, t), k)));
        let grey_scan = scan_of(&s, oni_pipeline::paper::reference_grey(&s));
        for stops in [-2.0f32, -1.0, 1.0, 2.0] {
            let k = conversion::stage47(&lit(&s, |p| p.exposure += stops));
            let free = unanchored(k, stops);
            // Prepare's black and white print where the rest prints them.
            let (black, white) = (shown(&k, 0.0) - shown(&rest, 0.0), shown(&k, 1.0) / shown(&rest, 1.0) - 1.0);
            let free_white = shown(&free, 1.0) / shown(&rest, 1.0) - 1.0;
            // The grey, in stops off where the film's own stop lays it, and the mids' worst from a fifth to four fifths.
            let grey = (luma(rgb(cpu::stage47(grey_scan, &k))) / luma(rgb(cpu::stage47(grey_scan, &free)))).log2();
            let mids = (6..=14).map(|i| (shown(&k, i as f32 * 0.05) / shown(&free, i as f32 * 0.05)).log2().abs()).fold(0.0f32, f32::max);
            // By the black a gain: the light's ratio to the rest's alike from a hundredth to a tenth of the window, where
            // the rest prints a ten-thousandth of light or more.
            let spread = |k: &Stage47| {
                let lit = [0.01f32, 0.02, 0.03, 0.05, 0.1].into_iter().filter(|t| shown(&rest, *t) > 1e-4);
                let r: Vec<f32> = lit.map(|t| (shown(k, t) / shown(&rest, t)).max(1e-9).log2()).collect();
                r.iter().fold(f32::NEG_INFINITY, |a, v| a.max(*v)) - r.iter().fold(f32::INFINITY, |a, v| a.min(*v))
            };
            let (near, free_near) = (spread(&k), spread(&free));
            println!("{label}, Exposure {stops:+}: black {black:+.1e}, white {white:+.1e} (unanchored {free_white:+.3})");
            println!("  grey {grey:+.3} stop off the film's, mids {mids:.3}; near black {near:.2} stop (unanchored {free_near:.2})");
            assert!(black.abs() < 1e-5 && white.abs() < 1e-3, "{label}, {stops}: black {black}, white {white}");
            // The grey within 0.07 stop of the film's stop a stop away, 0.28 two away; the mids within 0.47 a stop away.
            assert!(grey.abs() < 0.07 * stops * stops && (stops.abs() > 1.0 || mids < 0.47), "{label}, {stops}: grey {grey}, mids {mids}");
            // By the black the anchored print lies between the rest and the film's own stop; a paper's toe holds its first
            // tones within a ten-thousandth of a stop of its black.
            for t in [0.01f32, 0.02, 0.03, 0.05, 0.1].into_iter().filter(|t| shown(&rest, *t) > 1e-4) {
                let (from, to) = ((shown(&k, t) / shown(&rest, t)).log2(), (shown(&free, t) / shown(&rest, t)).max(1e-9).log2());
                assert!(from * stops >= -1e-4 && from.abs() <= to.abs() + 1e-3, "{label}, {stops}, {t}: {from} stops, the film's {to}");
            }
            // Twin: the rest lies off the film's own stop by its stops, so the grey check sees a move.
            let unmoved = (luma(rgb(cpu::stage47(grey_scan, &rest))) / luma(rgb(cpu::stage47(grey_scan, &free)))).log2();
            assert!(unmoved.abs() > 0.5 * stops.abs(), "{label}, {stops}: the rest's grey {unmoved} off the film's stop");
        }
    }
}

#[test]
fn the_vignette_is_exposure_whole_at_the_corner_and_none_at_the_centre() {
    const SIZE: [f32; 2] = [600.0, 400.0];
    let pixels = pixels();
    for (label, s) in pipes() {
        for (base, stops) in [(0.0f32, -8.0f32), (0.0, -1.0), (0.5, 2.0), (-1.0, 8.0)] {
            let exposed = |by: f32| conversion::stage47(&lit(&s, |p| p.exposure += base + by));
            let mut vignetted = lit(&s, |p| p.exposure += base);
            vignetted.vignette.stops = stops;
            let k = conversion::stage47(&vignetted);
            let n = k.negative.expect("a vignette lays on the negative").on_extent([0.0; 2], SIZE);
            let seen = |at| printed(&pixels, &Stage47 { negative: Some(n.at(at)), ..k });
            let off = |a: &[[f32; 3]], b: &[[f32; 3]]| a.iter().zip(b).flat_map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs())).fold(0.0f32, f32::max);
            let (rest, whole) = (printed(&pixels, &exposed(0.0)), printed(&pixels, &exposed(stops)));
            for corner in [[0.0, 0.0], [600.0, 0.0], [0.0, 400.0], SIZE] {
                assert!(off(&seen(corner), &whole) < 2e-3, "{label}, {stops}: the corner {} off Exposure's", off(&seen(corner), &whole));
            }
            assert!(off(&seen([300.0, 200.0]), &rest) < 1e-5, "{label}, {stops}: the centre moved");
            // Twins: Exposure the other way at the corner, and the corner itself against the rest.
            assert!(off(&seen(SIZE), &printed(&pixels, &exposed(-stops))) > 0.02 && off(&seen(SIZE), &rest) > 0.02, "{label}, {stops}");
        }
    }
}

fn luma(v: [f32; 3]) -> f32 {
    0.2627 * v[0] + 0.678 * v[1] + 0.0593 * v[2]
}

/// The mean Oklab chroma of the colour patches printing lighter than `above`, and how many.
fn chroma(print: &[[f32; 3]], above: f64) -> (f64, usize) {
    let lit: Vec<f64> = print[15..].iter().map(|v| lab(*v)).filter(|l| l[0] > above).map(|l| l[1].hypot(l[2])).collect();
    (lit.iter().sum::<f64>() / lit.len().max(1) as f64, lit.len())
}

/// The most a colour's Oklab hue turns from `rest` to `print`, in degrees, over the colours both hold in some chroma.
fn hue_turn(rest: &[[f32; 3]], print: &[[f32; 3]]) -> f64 {
    rest[15..].iter().zip(&print[15..]).map(|(a, b)| (lab(*a), lab(*b))).filter(|(a, b)| a[1].hypot(a[2]) > 0.02 && b[1].hypot(b[2]) > 0.02).map(|(a, b)| {
        let turn = (b[2].atan2(b[1]) - a[2].atan2(a[1])).to_degrees().rem_euclid(360.0);
        turn.min(360.0 - turn)
    }).fold(0.0, f64::max)
}

#[test]
fn brightening_on_the_negative_keeps_each_colours_hue_and_most_of_its_chroma() {
    // On Endura's own tone, before the lift its bake lays on the middle tones.
    let endura = PaperStock::of("kodak-endura-premier");
    let on_endura = |s: PipelineSettings| lit(&PipelineSettings { print_paper: Some(endura), ..s }, |p| p.exposure -= lift_of(endura));
    let (negative, photo) = (on_endura(shot_on(VirtualStock::of("kodak-portra-400"))), on_endura(digital()));
    for (label, s, stock) in [("negative", negative, VirtualStock::of("kodak-portra-400")), ("digital", photo, VirtualStock::of("kodak-portra-800"))] {
        let scan = scanned(stock, 0.0);
        let before = chroma(&printed(&scan, &conversion::stage47(&s)), 0.0).0;
        let rest = printed(&scan, &conversion::stage47(&s));
        for stops in [1.0f32, 2.0] {
            let brighter = lit(&s, |p| p.exposure += stops);
            let on_negative = printed(&scan, &conversion::stage47(&brighter));
            let (kept, turn) = (chroma(&on_negative, 0.0).0 / before, hue_turn(&rest, &on_negative));
            println!("{label}, Exposure {stops:+}: every colour keeps {kept:.3} of its chroma at rest, its hue within {turn:.1}°");
            // Brighter, the colours keep their hue within 6° a stop more and most of their chroma, the white held drawing
            // the lightest in (as much as at rest a stop up, a hair less two up, hues within 12° and 16°).
            let floor = 1.0 - 0.15 * f64::from(stops);
            assert!(turn < 6.0 * (1.0 + f64::from(stops)) && kept > floor, "{label}, {stops}: {kept} {turn}");
            // Twin: the same print greyed by Saturation shows the fall the check refuses.
            let greyed = printed(&scan, &conversion::stage47(&PipelineSettings { density: -0.7, ..brighter.clone() }));
            assert!(chroma(&greyed, 0.0).0 / before < floor, "{label}, {stops}: {}", chroma(&greyed, 0.0).0 / before);
        }
    }
}

#[test]
fn contrast_turns_about_the_grey_and_the_filters_tint_holding_its_weight() {
    for (label, s) in pipes() {
        let grey = scan_of(&s, oni_pipeline::paper::reference_grey(&s));
        let at_rest = rgb(cpu::stage47(grey, &conversion::stage47(&s)));
        for travel in [-0.5f32, 0.5] {
            let k = conversion::stage47(&lit(&s, |p| p.contrast = travel));
            let now = rgb(cpu::stage47(grey, &k));
            // The grey's negative unmoved; its print within the hundredth the black's anchoring lays on a paper.
            let n = k.negative.unwrap();
            let read = n.read(grey);
            let again = n.redeveloped(read);
            assert!((0..3).all(|c| (again[c] - read[c]).abs() < 2e-4), "{label}, Contrast {travel}: the grey's negative {again:?} from {read:?}");
            let off = (0..3).map(|c| (now[c] - at_rest[c]).abs() / at_rest[c].max(1e-3)).fold(0.0f32, f32::max);
            assert!(off < 1e-2, "{label}, Contrast {travel}: the grey {now:?} from {at_rest:?}");
            // Twin: the same slope about a tone a log under the grey moves the grey.
            let about_base = Stage47 { negative: k.negative.map(|n| Negative { pivot: n.pivot.map(|p| p - 1.0), ..n }), ..k };
            let twin = luma(rgb(cpu::stage47(grey, &about_base))) / luma(at_rest) - 1.0;
            assert!(twin * travel > 0.02, "{label}, {travel}: {twin}");
        }
        if s.is_monochrome() {
            continue;
        }
        let k = conversion::stage47(&lit(&s, |p| p.set_filters(Print::TEMPERATURE_AXIS)));
        let warm = rgb(cpu::stage47(grey, &k));
        let held = luma(warm) / luma(at_rest) - 1.0;
        println!("{label}, warmer: the grey {warm:?} from {at_rest:?}, its luma {:+.2} %", 100.0 * held);
        // The filters hold the grey's densities' weight on the negative; the paper's toe turns that into up to 25 % of its
        // light, on the Frontier's.
        assert!(held.abs() < 0.3 && warm[0] / warm[2] > at_rest[0] / at_rest[2] * 1.1, "{label}: {held}");
        // Twin: unheld, the filters' neutral stop off, the grey's luma moves.
        let unheld = Stage47 { negative: k.negative.map(|n| Negative { shift: n.shift.map(|v| v - n.shift.iter().sum::<f32>() / 3.0 + 0.05), ..n }), ..k };
        assert!((luma(rgb(cpu::stage47(grey, &unheld))) / luma(at_rest) - 1.0).abs() > held.abs() + 0.005, "{label}");
    }
}

/// Lighting's sliders at their tracks' ends and together.
fn extremes() -> Vec<(&'static str, fn(&mut Print))> {
    vec![
        ("Exposure +4", |p| p.exposure += 4.0),
        ("Exposure -4", |p| p.exposure -= 4.0),
        ("Contrast +0.5", |p| p.contrast = 0.5),
        ("Contrast -0.5", |p| p.contrast = -0.5),
        ("Shadows +0.25, Highlights -0.25", |p| (p.shadows, p.highlights) = (0.25, -0.25)),
        ("points", |p| (p.black_point, p.white_point) = (0.2, 0.3)),
        ("warmest", |p| p.set_filters(Print::TEMPERATURE_AXIS.map(|a| a * Print::TEMPERATURE_RANGE.1))),
        ("all", |p| {
            (p.exposure, p.contrast, p.shadows, p.highlights, p.black_point) = (p.exposure + 2.0, 0.4, 0.2, -0.2, -0.1);
            p.set_filters([0.5, -0.3, 0.0]);
            p.channel_contrast = [0.3, 0.0, -0.3];
        }),
    ]
}

/// How far a print turns back along the window, a fifth of its range either side, and whether it stays finite from
/// well under the bare film to well past the densest read.
fn turned_back(s: &PipelineSettings, k: &Stage47) -> (f32, bool) {
    let (bare, densest) = oni_pipeline::paper::film_ends(s);
    let (mut last, mut turned, mut finite) = (f32::NAN, 0.0f32, true);
    for i in 0..=600 {
        let t = -0.6 + 2.2 * i as f32 / 600.0;
        let out = cpu::stage47(scan_of(s, std::array::from_fn(|c| bare[c] + t * (densest[c] - bare[c]))), k);
        finite &= out.iter().all(|v| v.is_finite());
        let y = luma(rgb(out));
        if last.is_finite() && (-0.2..=1.2).contains(&t) {
            // A negative prints lighter the denser it is, a positive darker; under a ten-thousandth of light, past the
            // bare film, the couplers may trade a hair between layers.
            let fall = if s.mode.reads_positive() { y - last } else { last - y };
            turned = turned.max((fall - 1e-4).max(0.0) / last.abs().max(1e-3));
        }
        last = y;
    }
    (turned, finite)
}

#[test]
fn every_print_stays_finite_and_monotone_past_the_curves_ends() {
    for (label, s) in pipes() {
        for (name, f) in extremes() {
            let (turned, finite) = turned_back(&s, &conversion::stage47(&lit(&s, f)));
            assert!(finite && turned < 1e-3, "{label}, {name}: the print turns back by {turned:.2e}, finite {finite}");
        }
        // Twin: a slope under none on the negative turns the print over.
        let k = conversion::stage47(&lit(&s, |p| p.contrast = 0.2));
        let over = Stage47 { negative: k.negative.map(|n| Negative { slope: [-1.0; 3], ..n }), ..k };
        let (turned, finite) = turned_back(&s, &over);
        assert!(!finite || turned > 1e-3, "{label}: {turned}");
    }
}

#[test]
fn the_gpu_lays_lighting_on_the_negative_as_its_reference_does() {
    let Some(mut g) = graph("the_gpu_lays_lighting_on_the_negative_as_its_reference_does") else { return };
    let pixels = pixels();
    let source = g.upload(17, 26, &pixels).unwrap();
    for (label, s) in pipes() {
        for (name, f) in extremes() {
            let k = conversion::stage47(&lit(&s, f));
            // Black and white reads no filter.
            let Some(n) = k.negative else { continue };
            // Read as the screen shows it: past its white, a toe read back four stops up spreads f32's last bits.
            let shown = |v: V4| [v[0].clamp(0.0, 1.0), v[1].clamp(0.0, 1.0), v[2].clamp(0.0, 1.0), v[3]];
            let out = mapped(&whole(&mut g, &stages::converted(Image::new(&source), &k)), shown);
            let reference = mapped(&pixels, |q| shown(cpu::stage47(q, &k)));
            let twin = Stage47 { negative: Some(Negative { shift: n.shift.map(|v| v + 0.02), ..n }), ..k };
            judge(&format!("{label}, {name}"), &out, &reference, &mapped(&pixels, |q| shown(cpu::stage47(q, &twin))));
        }
    }
}

#[test]
fn a_scans_stock_moves_no_pixel_under_any_lighting() {
    let scan = pixels();
    let moves: [fn(&mut Print); 4] = [|p| p.exposure = 1.3, |p| p.contrast = 0.4, |p| p.set_filters([0.3, -0.2, 0.0]), |p| (p.highlights, p.shadows) = (-0.3, 0.2)];
    for paper in [None, Some(PaperStock::of("kodak-endura-premier"))] {
        let on = |set: &'static str, f: fn(&mut Print)| {
            let s = lit(&PipelineSettings { dye_set: oni_settings::DyeSet::of(set), print_paper: paper, ..prepared_negative() }, f);
            printed(&scan, &conversion::stage47(&s))
        };
        for f in moves {
            assert_eq!(on("kodak-portra-800", f), on("kodak-gold-200", f), "{paper:?}");
            // Twin: the move itself moves the print, so the comparison sees a pixel move.
            assert_ne!(on("kodak-portra-800", f), on("kodak-portra-800", |_| {}), "{paper:?}");
        }
    }
}
