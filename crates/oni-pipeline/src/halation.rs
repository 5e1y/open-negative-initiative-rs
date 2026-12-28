//! The halation's arguments: each film layer's whole light, every light feeding it, spread over the film with a long
//! tail and added to the layers before their development, its lamps' light first given back what the sensor cut.

use crate::stages;
use oni_graph::{Image, Rect};
use oni_render::{HALATION_TAIL, Halation, Lamp};
use oni_settings::PipelineSettings;

/// The glow's deviation in this render's pixels, on a scan of extent `scan`: its width on the film whatever the
/// scale.
pub fn deviation(s: &PipelineSettings, scan: Rect) -> f64 {
    s.halation.pixels(f64::from(scan.w.max(scan.h)))
}

/// How many times its cut light a lamp gives the film: five stops past the sensor's saturation, where a bulb or a street
/// light stands over a night scene, so its halo shows while the scene around it takes no veil.
pub const LAMP_GAIN: f32 = 36.0;

/// The lamps of a scene decoded as `s` reads it, its sensor's saturation on 1 where no RAW engine decoded it.
pub fn lamp(s: &PipelineSettings) -> Lamp {
    Lamp { white: if s.decoded_from_mosaic { crate::film::saturation() } else { 1.0 }, gain: LAMP_GAIN }
}

/// The dose of a film with no anti-halation layer, its amount `BARE_AMOUNT`: the halo a lamp has on CineStill 800T.
const BARE_DOSE: f32 = 0.074;
/// The amount the files name "high".
const BARE_AMOUNT: f32 = 0.92;

/// The share of its light a film's base sends back under Halation's `amount`: its power keeps a low amount to the lamps
/// themselves while a high one spreads far.
pub fn dose(amount: f32) -> f32 {
    BARE_DOSE * (amount / BARE_AMOUNT).powf(1.5)
}

/// The dose each layer of the film of `s` takes, a silver film's one layer the same on its three channels.
pub fn kernel(s: &PipelineSettings) -> Halation {
    Halation::on(dose(s.halation.amount), s.film().is_some_and(|f| f.stock.is_silver()))
}

/// Whether `s` lays a halation: none at rest.
pub fn lays(s: &PipelineSettings) -> bool {
    s.halation.amount != 0.0
}

/// The long side of the film's plate a glow is drawn on, the preview's.
pub(crate) const PLATE_SIDE: f64 = 2000.0;

/// The pixels drawn at a time of a plate reduced off a full frame: a quarter of it.
pub(crate) const PLATE_BAND: u64 = 700_000;

/// The glow of `s`'s halation on `exposed`, the film's plate of its layers' exposures or of the scene a film of no
/// layer reads: their whole light spread as `exp(-r / λ)`, λ the glow's width there, by `HALATION_TAIL`'s Gaussians.
pub fn glow(exposed: Image, s: &PipelineSettings) -> Image {
    let scan = exposed.extent();
    spread(exposed, s, scan)
}

/// `exposed`'s whole light spread by `HALATION_TAIL`'s Gaussians, λ the glow's width on a scan of extent `scan`.
fn spread(exposed: Image, s: &PipelineSettings, scan: Rect) -> Image {
    let width = deviation(s, scan);
    let [near, mid, far] = HALATION_TAIL.map(|t| stages::blurred(exposed.clone(), width * f64::from(t[0]), false));
    near.then_reading(stages::halation_tail(), &[mid, far])
}

/// What a render reads its glow off: the film's plate, drawn once a photo and its exposure (a recipe where only its key
/// is asked), and where a render pixel's centre lies on it.
#[derive(Clone)]
pub struct Glow {
    pub plate: Image,
    pub map: [[f32; 3]; 2],
}

/// `exposed`, a film's layers' exposures or the scene a film of no layer reads on a scan of extent `scan`, with the
/// halation of `s` drawn on itself, its own plate; itself at rest, with no stage.
pub fn halated(exposed: Image, s: &PipelineSettings, scan: Rect) -> Image {
    if !lays(s) {
        return exposed;
    }
    let glow = spread(exposed.clone(), s, scan);
    exposed.then_reading(stages::halation(&kernel(s)), &[glow])
}

/// `exposed`, a film's layers' exposures or the scene a film of no layer reads, with the halation of `s`, its glow read
/// off `glow`; itself at rest, with no stage.
pub fn halated_from(exposed: Image, s: &PipelineSettings, glow: &Glow) -> Image {
    if !lays(s) {
        return exposed;
    }
    let plate = glow.plate.extent();
    exposed.then_reading(stages::halation_laid(&kernel(s), glow.map, plate), std::slice::from_ref(&glow.plate))
}
