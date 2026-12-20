//! Virtual films: a data-sheet profile baked once into the virtual negative's kernel and table, a colour negative read
//! as its sheet's Status M densities, the neutral film's code, and the reference each stands on, derived as Prepare
//! measures a roll's.

pub mod bake;
pub mod cie;
pub mod neutral;
pub mod profile;
pub mod status;

use bake::M3;
use oni_render::{VirtualNegative, cpu};
use oni_settings::axis::{density_axis, graduation};
use crate::baked::Baked;
use oni_settings::stocks::VirtualEntry;
use oni_settings::virtual_film::{Balance, StockReference};
use oni_settings::{ConversionMode, DyeSet, PipelineSettings, VirtualStock};
use profile::{Profile, Silver, Spectra};

/// The scene light spektrafilm sets on a film's speed, log exposure 0: an 18.4 % grey.
pub const GREY: f32 = 0.184;

/// The ceiling a virtual negative is read on, a mosaic negative's: its scan holds no veil of its own.
pub const CEILING: f32 = density_axis::MOSAIC_REST;

/// A stock's baked kernel at rest exposure, its table, and its own reference as derived from them; `revision`, its
/// file's content, which a table uploaded from it is kept under.
pub struct Stock {
    pub kernel: VirtualNegative,
    pub table: Vec<[f32; 4]>,
    pub reference: StockReference,
    pub revision: u64,
}

/// Each channel its own layer.
pub const OWN_LAYERS: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn f32s(m: &M3) -> [[f32; 3]; 3] {
    m.map(|r| r.map(|v| v as f32))
}

/// The spectra a colour negative's exposure reads, Otsu 2018's wide spectra of real objects (owner's call): a photo's
/// vivid colours stay as vivid as the objects that make them.
const NEGATIVE_SPECTRA: &[u8] = include_bytes!("../resources/film/irradiance_xy_otsu2018.npy");
/// The spectra a slide's and a black and white film's exposure read, spektrafilm's, shipped unchanged.
const SHEET_SPECTRA: &[u8] = include_bytes!("../resources/film/irradiance_xy_tc.npy");

/// The light a data sheet's stock is balanced for, as a spectrum: its scene's white and its layers' reference.
pub fn reference_light(stock: VirtualStock) -> &'static [f64; cie::WAVELENGTHS] {
    light_of(stock.balance()).expect("a data sheet's film names its light")
}

/// A balance's light as a spectrum; none where the scene keeps its own, which exposes no data sheet's layers.
fn light_of(balance: Balance) -> Option<&'static [f64; cie::WAVELENGTHS]> {
    match balance {
        Balance::Daylight => Some(&cie::D55),
        Balance::Tungsten => Some(&cie::INCANDESCENT),
        Balance::Scene => None,
    }
}

/// What a profile lays on the bake: each layer's sensitivity, the curves before and after the couplers on their log H
/// axis and the couplers.
struct Layers {
    sensitivity: Vec<[f64; 3]>,
    log_exposure: Vec<f64>,
    before: Vec<[f64; 3]>,
    after: Vec<[f64; 3]>,
    couplers: M3,
    /// The spectra table its exposure reads.
    spectra: &'static [u8],
    /// The pedestal its negative is written less: a colour negative read as its sheet, exactly; none on a slide or silver.
    veil: f32,
}

/// A colour film's three layers developed through `couplers`: a reversal film's dyes from its first developer's
/// negative, a negative's own sheet's Status M densities over its bare film's, each channel its own layer (owner's call).
fn colour(profile: Profile, couplers: M3, reversal: bool, curves: Option<&[[f64; 3]]>) -> Result<Layers, String> {
    let sensitivity = bake::sensitivity(&profile);
    if reversal {
        let (before, after) = bake::curves_falling(&profile.log_exposure, &profile.density_curves, &couplers);
        return Ok(Layers { sensitivity, log_exposure: profile.log_exposure, before, after, couplers, spectra: SHEET_SPECTRA, veil: 0.0 });
    }
    let curves = curves.unwrap_or(&profile.sheet_density_curves);
    if curves.len() != profile.log_exposure.len() || !curves.iter().flatten().all(|v| v.is_finite()) {
        return Err("its fitted curves are not one finite density a layer on each of its profile's log exposures".into());
    }
    let (log_exposure, curves) = bake::reaching(&profile.log_exposure, curves, &couplers);
    let (before, inhibited) = bake::curves_through(&log_exposure, &curves, &couplers);
    let base = status::read(&profile.base_density);
    let after = inhibited.iter().map(|d| std::array::from_fn(|c| d[c] + base[c])).collect();
    let veil = density_axis::pedestal(CEILING);
    Ok(Layers { sensitivity, log_exposure, before, after, couplers, spectra: NEGATIVE_SPECTRA, veil })
}

/// A black and white negative: its one layer on the three channels, no coupler; its file's curve where it gives one.
fn silver(profile: Silver, curves: Option<&[[f64; 3]]>) -> Result<Layers, String> {
    let curve: Vec<[f64; 3]> = match curves {
        Some(c) if c.len() != profile.log_exposure.len() => return Err("its curves are not one density on each of its profile's log exposures".into()),
        Some(c) => c.iter().map(|d| [d[0]; 3]).collect(),
        None => profile.density_curve.iter().map(|d| [*d; 3]).collect(),
    };
    Ok(Layers {
        sensitivity: profile.log_sensitivity.iter().map(|v| [10f64.powf(*v); 3]).collect(),
        log_exposure: profile.log_exposure,
        before: curve.clone(),
        after: curve,
        couplers: [[0.0; 3]; 3],
        spectra: SHEET_SPECTRA,
        veil: 0.0,
    })
}

/// A film's layers as its profile holds them, a colour one's developed through `couplers`, or why the profile does not read.
fn layers(profile: &str, is_silver: bool, reversal: bool, couplers: M3, curves: Option<&[[f64; 3]]>) -> Result<Layers, String> {
    if is_silver {
        return silver(Silver::read(profile.as_bytes())?, curves);
    }
    colour(Profile::read(profile.as_bytes())?, couplers, reversal, curves)
}

/// The coupler matrix a film develops through: its file's own, else the common one.
pub fn couplers(entry: &VirtualEntry) -> M3 {
    entry.couplers.unwrap_or(bake::COUPLERS)
}

/// `entry` baked through `couplers` in place of its own, its reference derived again.
pub fn bake_through(entry: &VirtualEntry, couplers: M3) -> Result<Stock, String> {
    let layers = layers(&entry.profile, entry.silver, entry.reversal, couplers, entry.curves.as_deref())?;
    Ok(stock_of(layers, entry))
}

/// The stock `layers` bake at `entry`'s balance, its reference derived on its scan.
fn stock_of(layers: Layers, entry: &VirtualEntry) -> Stock {
    let (kernel, table) = baked(&layers, entry.balance);
    let mut stock = Stock { kernel, table, reference: StockReference { stops: [0.0; 3], black: [0.0; 3], white: [0.0; 3] }, revision: entry.revision };
    stock.reference = if entry.reversal { derived_positive(&stock) } else { derived(&stock) };
    stock
}

/// The kernel and table of a film's `layers` lit at `balance`, through the spectra its kind reads.
fn baked(layers: &Layers, balance: Balance) -> (VirtualNegative, Vec<[f32; 4]>) {
    let spectra = Spectra::read(layers.spectra).expect("the shipped spectra read");
    let white = light_of(balance).expect("a data sheet's film names its light, checked as its file is taken");
    let light = bake::light_table(&spectra, &layers.sensitivity);
    let light = bake::balanced(light, spectra.nodes, &bake::to_film(white), f64::from(GREY));
    let n = spectra.nodes;
    let le = &layers.log_exposure;
    let m = le.len();
    let kernel = VirtualNegative {
        to_film: f32s(&bake::to_film(white)),
        exposure: 1.0,
        couplers: f32s(&layers.couplers),
        log_low: le[0] as f32,
        log_span: (le[m - 1] - le[0]) as f32,
        tc_nodes: n,
        curve_nodes: m,
        veil: layers.veil,
    };
    let (w, h) = kernel.table_size();
    let mut table = vec![[0.0f32; 4]; w * h];
    for i in 0..n {
        for j in 0..n {
            let v = light[i * n + j];
            table[j * w + i] = [v[0] as f32, v[1] as f32, v[2] as f32, 0.0];
        }
    }
    for (row, curve) in [&layers.before, &layers.after].iter().enumerate() {
        for (i, d) in curve.iter().enumerate() {
            table[(n + row) * w + i] = [d[0] as f32, d[1] as f32, d[2] as f32, 0.0];
        }
    }
    (kernel, table)
}

fn bake(entry: &VirtualEntry) -> Stock {
    let layers = layers(&entry.profile, entry.silver, entry.reversal, couplers(entry), entry.curves.as_deref()).expect("a stock's profile reads once its file is taken");
    stock_of(layers, entry)
}

/// The stock baked at its first use, never before: a digital photo on another stock costs nothing. An edited file
/// bakes anew; a key no file defines bakes the default stock.
pub fn stock(stock: VirtualStock) -> &'static Stock {
    static STOCKS: Baked<(VirtualStock, u64), Stock> = Baked::new();
    let entry = stock.entry();
    STOCKS.get((entry.stock, entry.revision), || bake(&entry))
}

/// The reference a film's `profile` derives at `balance`, what its file leaving it out takes; or why the profile does
/// not read or bakes no finite reference.
pub fn derive(profile: &str, balance: Balance, is_silver: bool, reversal: bool, couplers: M3, curves: Option<&[[f64; 3]]>) -> Result<StockReference, String> {
    if light_of(balance).is_none() {
        return Err("a data sheet's film is balanced for daylight or tungsten".into());
    }
    let layers = layers(profile, is_silver, reversal, couplers, curves)?;
    if bake::folds(&layers.log_exposure, &layers.before, &layers.couplers) {
        return Err("its couplers inhibit a layer faster than its exposure rises, folding its curve back".into());
    }
    let (kernel, table) = baked(&layers, balance);
    let stock = Stock { kernel, table, reference: StockReference { stops: [0.0; 3], black: [0.0; 3], white: [0.0; 3] }, revision: 0 };
    let r = if reversal { derived_positive(&stock) } else { derived(&stock) };
    if !r.stops.iter().chain(&r.black).chain(&r.white).all(|v| v.is_finite()) {
        return Err("its profile bakes a reference that is not finite".into());
    }
    Ok(r)
}

impl Stock {
    /// The kernel at `stops` of film exposure.
    pub fn kernel_at(&self, stops: f32) -> VirtualNegative {
        VirtualNegative { exposure: stops.exp2(), ..self.kernel.clone() }
    }

    /// A lit scene pixel shot on the film `stops` over its rest, developed: each channel's light through its own
    /// layer, `10^-density`, as the pipeline reads it.
    pub fn shot(&self, lit: [f32; 4], stops: f32) -> [f32; 4] {
        cpu::virtual_negative(lit, &self.kernel_at(stops), &self.table)
    }
}

/// A lit scene pixel shot on `stock` `stops` over its rest, developed and read as the pipeline reads it: a data sheet's
/// stock, or the neutral film's code.
pub fn shot(stock: VirtualStock, lit: [f32; 4], stops: f32) -> [f32; 4] {
    match neutral::kernel(stock) {
        Some(k) => cpu::neutral_negative(lit, &neutral::exposed(k, stops)),
        None => self::stock(stock).shot(lit, stops),
    }
}

/// The reference a neutral film's `profile` derives, as its file leaving it out takes; or why the profile does not read.
pub fn derive_neutral(profile: &str) -> Result<StockReference, String> {
    let k = neutral::read(profile)?;
    Ok(derived_on(|scene| cpu::neutral_negative([scene, scene, scene, 1.0], &k)))
}

/// The reference a colour negative's sheet gives a roll laid on it, read off the sheet's own Status M curves over its
/// D-min, a neutral exposed at the same log H on each layer: no virtual film, fitted curve or coupler between.
pub fn derive_sheet(profile: &str) -> Result<StockReference, String> {
    let p = Profile::read(profile.as_bytes())?;
    let (base, veil) = (status::read(&p.base_density), density_axis::pedestal(CEILING));
    let le = &p.log_exposure;
    let above = |c: usize, log_h: f64| {
        let k = le.partition_point(|x| *x <= log_h).clamp(1, le.len() - 1);
        let t = ((log_h - le[k - 1]) / (le[k] - le[k - 1])).clamp(0.0, 1.0);
        p.sheet_density_curves[k - 1][c] + t * (p.sheet_density_curves[k][c] - p.sheet_density_curves[k - 1][c])
    };
    let r = derived_on(|scene| {
        // The bare film is its D-min itself: the sheet's curves are densities above it.
        let log_h = (scene > 0.0).then(|| (f64::from(scene) / f64::from(GREY)).log10());
        let scan = |c: usize| (10f64.powf(-(base[c] + log_h.map_or(0.0, |h| above(c, h)))) as f32 - veil).max(0.0);
        [scan(0), scan(1), scan(2), 1.0]
    });
    match r.stops.iter().chain(&r.black).chain(&r.white).all(|v| v.is_finite()) {
        true => Ok(r),
        false => Err("its sheet gives a reference that is not finite".into()),
    }
}

/// A scan's density on the negative's axis at `stops` of gain, as stage 4 reads it.
pub fn density(scan: f32, stops: f32) -> f32 {
    -((scan + density_axis::pedestal(CEILING)) * stops.exp2()).max(density_axis::log_guard(CEILING)).log10()
}

/// The negative at rest read on `reference`, as a digital photo on that stock opens; a black and white film's read as a
/// monochrome roll's is.
pub fn on_reference(stock: VirtualStock, reference: &StockReference) -> PipelineSettings {
    read_on(stock.is_silver(), stock.dye_set(), reference)
}

fn read_on(is_silver: bool, dyes: DyeSet, reference: &StockReference) -> PipelineSettings {
    let mode = if is_silver { ConversionMode::Monochrome } else { ConversionMode::Negative };
    let mut s = PipelineSettings::rest(mode, true);
    s.density_ceiling = CEILING;
    s.gains.stops = reference.stops;
    s.levels = reference.levels();
    s.dye_set = dyes;
    s
}

/// A reversal film's reference, its slide read as a positive: each channel's black on its densest, no light, and its
/// white where a neutral at the sensor's saturation clears it, at rest gains, on the positive's axis.
pub(crate) fn derived_positive(stock: &Stock) -> StockReference {
    let (dense, clear) = (stock.shot([0.0, 0.0, 0.0, 1.0], 0.0), stock.shot([saturation(), saturation(), saturation(), 1.0], 0.0));
    let turned = |light: f32| {
        let pedestal = density_axis::pedestal(CEILING);
        oni_settings::axis::pipeline::DMAX + (light + pedestal).max(density_axis::log_guard(CEILING)).log10()
    };
    let fraction = |light: f32| graduation::fraction(turned(light), ConversionMode::Positive);
    StockReference { stops: [0.0; 3], black: std::array::from_fn(|c| fraction(dense[c])), white: std::array::from_fn(|c| fraction(clear[c])) }
}

/// The light a digital photo's decode lays its sensor's saturation on: a 5000 K neutral at the white level, `2^stops` of
/// the camera RAW default, the BaselineExposure every file naming none takes.
pub fn saturation() -> f32 {
    (oni_settings::white::DEFAULT_BASELINE_EV as f32).exp2()
}

/// The stops `s`'s film takes over its decode: its own exposure, and a file the RAW engine does not read, whose white
/// lies at 1, raised to the saturation every film's white is laid on, as a RAW's.
pub fn exposure(s: &PipelineSettings, film: oni_settings::VirtualFilm) -> f32 {
    film.exposure + if s.decoded_from_mosaic { 0.0 } else { saturation().log2() }
}

/// The stock's own reference on its scan: gains that make its bare film grey, each channel's black on the bare film, no
/// light, and its white on the sensor's saturation, nothing solved on greys (owner's call).
pub fn derived(stock: &Stock) -> StockReference {
    derived_on(|scene| stock.shot([scene, scene, scene, 1.0], 0.0))
}

/// The reference of the film whose `scan` reads a grey scene of each light.
fn derived_on(scan: impl Fn(f32) -> [f32; 4]) -> StockReference {
    let (bare, white) = (scan(0.0), scan(saturation()));
    let stops = [bare[1] / bare[0], 1.0, bare[1] / bare[2]].map(f32::log2);
    let fraction = |d: f32| graduation::fraction(d, ConversionMode::Negative);
    let black = std::array::from_fn(|c| fraction(density(bare[c], stops[c])));
    let white = std::array::from_fn(|c| fraction(density(white[c], stops[c])));
    StockReference { stops, black, white }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|c| (a[c] - b[c]).abs() < 1e-5)
    }

    /// The densities a reference's black and white are apart, each channel, on the negative's axis.
    fn rise(r: &StockReference) -> [f32; 3] {
        std::array::from_fn(|c| graduation::value(r.white[c], ConversionMode::Negative) - graduation::value(r.black[c], ConversionMode::Negative))
    }

    #[test]
    fn a_roll_on_its_sheet_stands_on_the_sheets_printed_curves_not_on_the_virtual_film() {
        let log_h = (f64::from(saturation()) / f64::from(GREY)).log10();
        let (mut sheet_off, mut virtual_off) = (0.0f32, 0.0f32);
        for kind in VirtualStock::all().into_iter().filter(|k| k.entry().rolls_on_sheet) {
            let entry = kind.entry();
            let held = entry.roll_reference.expect("a film rolling on its sheet holds its roll reference");
            assert!(close(derive_sheet(&entry.profile).unwrap().white, held.white), "{kind:?}: its file holds what its sheet derives");
            // The sheet's own rise at the saturation, read off the printed curves.
            let p = Profile::read(entry.profile.as_bytes()).unwrap();
            let k = p.log_exposure.partition_point(|x| *x <= log_h);
            let t = (log_h - p.log_exposure[k - 1]) / (p.log_exposure[k] - p.log_exposure[k - 1]);
            let printed: [f32; 3] = std::array::from_fn(|c| (p.sheet_density_curves[k - 1][c] + t * (p.sheet_density_curves[k][c] - p.sheet_density_curves[k - 1][c])) as f32);
            let off = |r: &StockReference| rise(r).iter().zip(printed).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(off(&held) < 0.005, "{kind:?}: {:?} against {printed:?}", rise(&held));
            (sheet_off, virtual_off) = (sheet_off.max(off(&held)), virtual_off.max(off(&entry.reference)));
        }
        // Twin: the virtual film's reference lies further from the printed curves than the roll's does.
        assert!(virtual_off > 0.05 && sheet_off < 0.005, "{virtual_off} against {sheet_off}");
    }

    #[test]
    fn each_stocks_reference_is_its_profiles_derivation_and_prints_the_sensors_saturation_as_white() {
        let derived = |kind: VirtualStock| match kind.entry().neutral {
            true => derive_neutral(&kind.entry().profile).unwrap(),
            false => stock(kind).reference,
        };
        for kind in VirtualStock::all() {
            println!("{kind:?}: {:?}", derived(kind));
        }
        assert!(VirtualStock::NEUTRAL.entry().neutral, "the neutral film is among them");
        for kind in VirtualStock::all() {
            let (derived, held) = (derived(kind), kind.reference());
            assert!(close(derived.stops, held.stops) && close(derived.black, held.black) && close(derived.white, held.white), "{derived:?} {held:?}");
            let shot = |scene: f32| cpu::stage47(shot(kind, [scene, scene, scene, 1.0], 0.0), &crate::conversion::stage47(&on_reference(kind, &held)));
            let white = shot(saturation());
            assert!((0..3).all(|c| (white[c] - 1.0).abs() < 2e-3), "{kind:?}: {white:?}");
            // Twin: a scene a stop over the sensor's saturation, past what a decode holds, prints past that white.
            assert!(shot(2.0 * saturation())[1] > 1.0 + 1e-3, "{kind:?}: {:?}", shot(2.0 * saturation()));
        }
    }
}
