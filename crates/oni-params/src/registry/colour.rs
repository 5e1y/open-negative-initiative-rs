//! The Colour tab: a digital photo's film, the colour, its channels, Lighting, the paper's tone, its proof and the effects.

use super::*;
use crate::control::{Fill, Hue};
use oni_core::knob::{Channel, SAUCE_RANGE};
use oni_settings::blocks::{Bloom, FilmEdge, Grain, Halation, PaperCorrection, Vignette};
use oni_settings::tone::{Print, color_density};
use oni_settings::{PaperStock, VirtualFilm, VirtualStock};

const FILM: (Tab, &str) = (Tab::Colour, oni_i18n::marked("Film"));
const COLOUR: (Tab, &str) = (Tab::Colour, "Colour");
const CHANNELS: (Tab, &str) = (Tab::Colour, oni_i18n::marked("More Colour Settings"));
const LIGHTING: (Tab, &str) = (Tab::Colour, "Lighting");
const TONE: (Tab, &str) = (Tab::Colour, oni_i18n::marked("Tone"));
pub const CURVES: &str = oni_i18n::marked("Curves");
pub(crate) const MIXER: &str = oni_i18n::marked("Colour Mixer");
pub const SATURATION: &str = oni_i18n::marked("Saturation Curve");
const PROOF: (Tab, &str) = (Tab::Colour, oni_i18n::marked("ICC Profile Correction"));
const EFFECTS: (Tab, &str) = (Tab::Colour, oni_i18n::marked("Effects"));

/// The vignette's two shapes, as the choice keys them.
const OVAL: &str = "oval";
const CIRCLE: &str = "circle";

/// What a digital photo is shown in, as the choice keys it.
const EDGES: [(&str, &str, FilmEdge); 4] = [
    ("none", oni_i18n::marked("No edge"), FilmEdge::NONE),
    ("film", oni_i18n::marked("Film edge"), FilmEdge { film: true, white: false }),
    ("white", oni_i18n::marked("White edge"), FilmEdge { film: false, white: true }),
    ("film-white", oni_i18n::marked("Film and white edge"), FilmEdge { film: true, white: true }),
];

fn negative(equation: &'static str) -> Formula {
    Formula::Kernel { kernel: "negative", equation }
}

pub(super) fn all() -> Vec<Param> {
    let mut out = film();
    out.extend(colour());
    out.extend(channels());
    out.extend(lighting());
    out.extend(tone());
    out.extend(drawn_ones());
    out
}

/// The drawn editors at the tab's end: the curves over the output's count, the mixer's wheel, the saturation by tone.
fn drawn_ones() -> Vec<Param> {
    use oni_settings::curves::{CurveSet, SaturationCurve};
    use oni_settings::spectrogram::Spectrogram;
    let curves = Formula::Textures { kernel: "curves", textures: "a table per channel and one on luminance, each a natural cubic spline through its points" };
    let mixer = Formula::Kernel { kernel: "spectrogram", equation: "each band's doses of hue, saturation and luma, laid on the scene by how much of a hue it owns" };
    let saturation = Formula::Kernel { kernel: "saturation_curve", equation: "chroma times twice the curve's height at the pixel's light, 0.5 neutral" };
    let display = Some(Stage::Display);
    vec![
        drawn("curves.tone", (Tab::Colour, CURVES), Stage::Effects, curves, Drawn { drawing: Drawing::Curves, counts: display, moved: |s| crate::curves::marked(s).contains(&true) }, |s| {
            s.manual_curves = CurveSet::default()
        }),
        drawn("mixer.bands", (Tab::Colour, MIXER), Stage::Negative, mixer, Drawn { drawing: Drawing::Wheel, counts: None, moved: |s| !s.spectrogram.is_neutral() }, |s| {
            s.spectrogram = Spectrogram::default()
        })
        .shown(coloured),
        drawn("saturation.points", (Tab::Colour, SATURATION), Stage::Effects, saturation, Drawn { drawing: Drawing::Points, counts: display, moved: |s| !s.saturation.is_neutral() }, |s| {
            s.saturation = SaturationCurve::default()
        })
        .shown(coloured),
    ]
}

fn film() -> Vec<Param> {
    let effects = |id, label, kernel, equation, knob, range, readout| {
        slider(id, label, FILM, Stage::Film, Formula::Kernel { kernel, equation }, Slider::on(knob, range, readout)).rest(Rest::Film).shown(digital)
    };
    let stock = Choice {
        options: |_, _| VirtualStock::all().into_iter().map(|v| Entry { key: Some(v.key()), name: v.name(), group: "" }).collect(),
        chosen: |s| s.film().map(|f| f.stock.key()),
        choose: |s, key| match (s.film(), VirtualStock::all().into_iter().find(|v| Some(v.key()) == key)) {
            (Some(f), Some(stock)) if f.stock != stock => s.picking(stock),
            _ => s.clone(),
        },
    };
    let edges = Choice {
        options: |_, _| EDGES.iter().map(|&(key, name, _)| Entry { key: Some(key), name, group: "" }).collect(),
        chosen: |s| EDGES.iter().find(|e| e.2 == s.film_edge).map(|e| e.0),
        choose: |s, key| {
            let laid = EDGES.iter().find(|e| Some(e.0) == key).map_or(s.film_edge, |e| e.2);
            PipelineSettings { film_edge: laid, ..s.clone() }
        },
    };
    let edge = Formula::Kernel { kernel: "film_edge", equation: "distances in millimetres of a 135 frame: the camera's gate, the perforations, the holder" };
    let films = Formula::Textures { kernel: "virtual_negative", textures: "its file: sensitivities, curves, couplers, D-min and effects' rests" };
    vec![
        choice("film.stock", oni_i18n::marked("Film"), FILM, Stage::Film, films, stock).shown(digital),
        effects("film.exposure", oni_i18n::marked("Shooting exposure"), "virtual_negative", "the scene's light × 2^EV before the film's curves", Knob::FilmExposure, VirtualFilm::EXPOSURE_RANGE, Readout::Stops)
            .notched(|s| s.film().map(|_| oni_settings::effect_levels::exposure()), |_, _| None),
        effects(
            "film.grain",
            "Grain",
            "grain",
            "grain in each layer's density after its curve, 0.739 of the amount a layer; a silver film's by its density's square root",
            Knob::GrainAmount,
            Grain::AMOUNT_RANGE,
            Readout::Percent,
        )
            .notched(|s| s.film().map(|f| oni_settings::effect_levels::grain(f.stock).to_vec()), names::grain),
        effects("film.grain-size", oni_i18n::marked("Grain size"), "grain", "the grains' width on the film, in micrometres", Knob::GrainSize, Grain::SIZE_RANGE, Readout::Microns)
            .notched(|s| s.film().map(|f| oni_settings::effect_levels::grain_size(f.stock).to_vec()), names::grain_size)
            .on_scan(|stored, long| Grain::pixels(stored, long) as f32),
        effects(
            "film.halation",
            "Halation",
            "halation",
            "each layer's exposure, its lamps given back their light, spread as exp(−r / λ), dosed 0.074 (amount / 0.92)^1.5 on red, 0.12 of it on green",
            Knob::HalationAmount,
            Halation::AMOUNT_RANGE,
            Readout::Percent,
        )
            .notched(|s| s.film().map(|_| oni_settings::effect_levels::HALATION_AMOUNT.to_vec()), names::halation),
        effects("film.halation-size", oni_i18n::marked("Halation size"), "halation", "the tail's width λ on the film, in micrometres", Knob::HalationSize, Halation::SIZE_RANGE, Readout::Microns)
            .notched(|s| s.film().map(|_| oni_settings::effect_levels::HALATION_SIZE.to_vec()), names::halation_size),
        effects("film.bloom", "Bloom", "gaussian", "the film's MTF as a blur on its exposure, in micrometres", Knob::Bloom, Bloom::RANGE, Readout::FineMicrons)
            .notched(|s| s.film().map(|f| oni_settings::effect_levels::bloom(f.stock).to_vec()), names::bloom),
        choice("film.edge", oni_i18n::marked("Edges"), FILM, Stage::Edge, edge, edges).shown(digital),
    ]
}

fn colour() -> Vec<Param> {
    let filters = "each channel's odds × 2^(its filter in stops)";
    let enlarger = |s: &PipelineSettings, p: Prefs| p.enlarger && coloured(s, p);
    let plain = |s: &PipelineSettings, p: Prefs| !p.enlarger && coloured(s, p);
    let filter = |id, label, c| {
        let track = Slider { fill: bipolar(c), ..Slider::on(Knob::Filtration(c), Print::FILTER_RANGE, Readout::Stops) };
        slider(id, label, COLOUR, Stage::Negative, negative(filters), track).shown(enlarger)
    };
    let laid = negative("the filters FFCC's reading lays: Neutral whole, Soft half, Warm and Cold 0.5 EV of Temperature either way");
    let warmth = negative("red's odds against blue's, × 2^±EV/2 along the Planckian axis");
    let density = negative("each channel's odds spread from their mean by the colour density");
    let sauce = Formula::Kernel { kernel: "colour_sauce", equation: "a vivid colour's strongest share on Secret Sauce's dome, flat at 0.40 to 0.73 by hue, the three shares moved together" };
    let bands = Formula::Kernel {
        kernel: "colour_sauce",
        equation: "the middle share slid between the two others, t − sin(πt)/π of the way from its hue family's centre to its edge; five families",
    };
    vec![
        keys("colour.auto-balance", "Auto White Balance", COLOUR, Stage::Negative, laid, balances()).shown(coloured),
        slider("colour.temperature", oni_i18n::marked("Temperature"), COLOUR, Stage::Negative, warmth, Slider::on(Knob::Temperature, Print::TEMPERATURE_RANGE, Readout::SignedDecimal))
            .axis(Axis::Warmth)
            .rest(Rest::Centred)
            .shown(plain),
        slider(
            "colour.tint",
            oni_i18n::marked("Tint"),
            COLOUR,
            Stage::Negative,
            negative("magenta's odds against green's, × 2^±EV/2"),
            Slider::on(Knob::Tint, Print::TINT_RANGE, Readout::SignedDecimal),
        )
            .axis(Axis::Tint)
            .rest(Rest::Centred)
            .shown(plain)
            .told(filters_shared),
        filter("colour.cyan", oni_i18n::marked("C"), Channel::Red),
        filter("colour.magenta", oni_i18n::marked("M"), Channel::Green),
        filter("colour.yellow", oni_i18n::marked("Y"), Channel::Blue),
        slider("colour.saturation", "Saturation", COLOUR, Stage::Negative, density, Slider::on(Knob::Density, color_density::RANGE, Readout::SignedPercent)).shown(coloured),
        slider("colour.sauce", oni_i18n::marked("Colour sauce"), COLOUR, Stage::Shoulder, sauce, Slider::on(Knob::ColourSauce, Print::COLOUR_SAUCE_RANGE, Readout::Percent))
            .rest(Rest::Print)
            .shown(coloured),
        slider("colour.bands", oni_i18n::marked("Hue bands"), COLOUR, Stage::Shoulder, bands, Slider::on(Knob::HueBands, Print::HUE_BANDS_RANGE, Readout::Percent))
            .rest(Rest::Print)
            .shown(coloured),
    ]
}

/// The move C, M and Y share, which Temperature and Tint leave out: told under them, in the filters' own stops.
fn filters_shared(s: &PipelineSettings) -> Option<String> {
    let shared = s.print.filters().iter().sum::<f32>() / 3.0;
    let cyan = crate::get("colour.cyan").and_then(|p| p.slider()).filter(|_| shared.abs() >= 0.005)?;
    Some(oni_i18n::tr!("C, M and Y move the light by {stops}", stops = cyan.readout(shared, None)))
}

/// Each channel's four sliders: their keys, then their names.
const CHANNELS_OF: [(Channel, [&str; 4], [&str; 4]); 3] = [
    (Channel::Red, ["channels.red-white", "channels.red-black", "channels.red-mid", "channels.red-contrast"], [oni_i18n::marked("Red white point"), oni_i18n::marked("Red black point"), oni_i18n::marked("Red mid"), oni_i18n::marked("Red contrast")]),
    (
        Channel::Green,
        ["channels.green-white", "channels.green-black", "channels.green-mid", "channels.green-contrast"],
        [oni_i18n::marked("Green white point"), oni_i18n::marked("Green black point"), oni_i18n::marked("Green mid"), oni_i18n::marked("Green contrast")],
    ),
    (Channel::Blue, ["channels.blue-white", "channels.blue-black", "channels.blue-mid", "channels.blue-contrast"], [oni_i18n::marked("Blue white point"), oni_i18n::marked("Blue black point"), oni_i18n::marked("Blue mid"), oni_i18n::marked("Blue contrast")]),
];

fn channels() -> Vec<Param> {
    let window = negative("the channel's tone share read between its own black and white");
    let mid = negative("the channel's odds gained about its grey, its ends held");
    let contrast = negative("the channel's slope at the grey, 4^contrast on two arcs of odds");
    let mut out = Vec::new();
    for (c, [white, black, middle, steep], [white_l, black_l, middle_l, steep_l]) in CHANNELS_OF {
        let ramp = Fill::Ramp(hue(c));
        let white_track = Slider { fill: ramp, ..Slider::on(Knob::ChannelWhite(c), Print::CHANNEL_WHITE_RANGE, Readout::SignedPercent) };
        let black_track = Slider { fill: ramp, ..Slider::on(Knob::ChannelBlack(c), Print::CHANNEL_BLACK_RANGE, Readout::SignedPercent) };
        let mid_track = Slider { fill: bipolar(c), ..Slider::on(Knob::ChannelMid(c), Print::ZONE_RANGE, Readout::SignedPercent) };
        out.push(slider(white, white_l, CHANNELS, Stage::Negative, window, white_track));
        out.push(slider(black, black_l, CHANNELS, Stage::Negative, window, black_track).inverted());
        out.push(slider(middle, middle_l, CHANNELS, Stage::Negative, mid, mid_track));
        out.push(slider(steep, steep_l, CHANNELS, Stage::Negative, contrast, Slider::on(Knob::ChannelContrast(c), Print::CHANNEL_CONTRAST_RANGE, Readout::SignedPercent)));
    }
    out.into_iter().map(|p| p.shown(coloured)).collect()
}

fn lighting() -> Vec<Param> {
    let lit = |id, label, equation, knob, range, readout| slider(id, label, LIGHTING, Stage::Negative, negative(equation), Slider::on(knob, range, readout));
    // The window's ends lit and capped in their own light, white and black.
    let point = |id, label, equation, knob, hue| {
        let track = Slider { fill: Fill::Ramp(hue), knob_hue: Some(hue), ..Slider::on(knob, Print::POINT_RANGE, Readout::SignedPercent) };
        slider(id, label, LIGHTING, Stage::Negative, negative(equation), track)
    };
    let zone = |equation| Formula::Kernel { kernel: "hyper_tone", equation };
    let around = |id, label, equation, knob| slider(id, label, LIGHTING, Stage::Shoulder, zone(equation), Slider::on(knob, Print::QUARTER_RANGE, Readout::SignedPercent));
    vec![
        lit("lighting.exposure", oni_i18n::marked("Exposure"), "each tone share's odds u / (1 − u) × the film's stop on the grey, ends held", Knob::Exposure, Print::EXPOSURE_RANGE, Readout::Stops),
        lit("lighting.contrast", oni_i18n::marked("Contrast"), "slope 4^contrast at the printed grey, on two arcs of odds, ends held", Knob::Contrast, Print::CONTRAST_RANGE, Readout::SignedPercent),
        slider(
            "lighting.hyper-tone",
            oni_i18n::marked("Hyper-Tone"),
            LIGHTING,
            Stage::Shoulder,
            zone("the three shares × 2^(e/2.2), e = +3a stops where the light around is black, −2a where it is white, 0 at the photo's mean"),
            Slider::on(Knob::HyperTone, Print::HYPER_TONE_RANGE, Readout::Percent),
        ),
        around("lighting.highlights", oni_i18n::marked("Highlights"), "the three shares × one gain, t / (1 + ct) of the light around past 0.2, white itself moved", Knob::Highlights)
            .rest(Rest::Centred)
            .automation(white_point()),
        around("lighting.shadows", oni_i18n::marked("Shadows"), "the three shares × one gain of the light around under 0.42, none past it", Knob::Shadows),
        point("lighting.white", oni_i18n::marked("White point"), "the window's white, each channel's tone share read beneath it", Knob::WhitePoint, Hue::White),
        point("lighting.black", oni_i18n::marked("Black point"), "the window's black, each channel's tone share read above it", Knob::BlackPoint, Hue::Black).inverted(),
    ]
}

/// Whether the photo holds a colour compression, its paper's or one laid on it: Colour sauce took its place elsewhere.
fn compressed(s: &PipelineSettings, _: Prefs) -> bool {
    s.print.colour_compression.is_some() || s.colour_compression() > 0.0
}

fn tone() -> Vec<Param> {
    let papers = Choice {
        options: |_, _| {
            let mut all: Vec<Entry> = PaperStock::all().into_iter().map(|p| Entry { key: Some(p.key()), name: p.name(), group: p.brand() }).collect();
            all.sort_by_key(|e| e.group != oni_i18n::marked("ONI"));
            let flat = Entry { key: None, name: oni_i18n::marked("ONI Flat"), group: oni_i18n::marked("ONI") };
            std::iter::once(flat).chain(all).collect()
        },
        chosen: |s| s.print_paper.map(|p| p.key()),
        choose: |s, key| s.on_paper(PaperStock::all().into_iter().find(|p| Some(p.key()) == key)),
    };
    let sauce = Formula::Kernel { kernel: "shoulder", equation: "x + x³((1 − x)S(x) + W − 1), |g|/50 of the way; the print a quarter lower at +50" };
    let paper = Formula::Textures { kernel: "paper", textures: "three curves from the window's share to each dye, the dyes' 3 × 3 crosstalk, its black and white" };
    let ends = Formula::Kernel { kernel: "output_clip", equation: "past the clip, a crushed black lifted whole and a burnt white lowered whole, in the paper's tints" };
    let compression = Formula::Kernel { kernel: "finish", equation: "Oklab chroma past 0.10 eased toward a ceiling, lightness and hue kept" };
    let proof = Formula::Kernel { kernel: "stage47", equation: "each print channel × 2^EV, the proof's gains" };
    // The gains act only where the picture is proofed on a paper.
    let proofing = |_: &PipelineSettings, p: Prefs| p.proofing_paper;
    let vignette = negative("Exposure's own gain on the odds, its stops whole at the corners, falling to none toward the centre");
    let reach = negative("the share of the way from the corner to the centre the vignette falls over, on a square's curve");
    let shape = negative("the vignette's fall read along the frame's own ellipse, or a circle in pixels");
    let shapes = Choice {
        options: |_, _| {
            let entry = |key, name| Entry { key: Some(key), name, group: "" };
            vec![entry(OVAL, oni_i18n::marked("Oval")), entry(CIRCLE, oni_i18n::marked("Circle"))]
        },
        chosen: |s| Some(if s.vignette.circular { CIRCLE } else { OVAL }),
        choose: |s, key| PipelineSettings { vignette: Vignette { circular: key == Some(CIRCLE), ..s.vignette }, ..s.clone() },
    };
    let none_laid = |s: &PipelineSettings| s.vignette.stops == 0.0;
    let lay_one = |_: &PipelineSettings| Some(Why { said: oni_i18n::marked("Available with a vignette"), unlocks: None });
    let chrome = Formula::Kernel { kernel: "saturation_curve", equation: "the saturation curve's sauce, neutral at 0 up to the double curve" };
    vec![
        choice("tone.paper", oni_i18n::marked("Paper"), TONE, Stage::Paper, paper, papers),
        slider("lighting.shoulder", oni_i18n::marked("Secret Sauce"), TONE, Stage::Shoulder, sauce, Slider::on(Knob::Shoulder, Print::SHOULDER_RANGE, Readout::SignedWhole)),
        slider("tone.compression", oni_i18n::marked("Colour compression"), TONE, Stage::Finish, compression, Slider::on(Knob::ColourCompression, Print::COMPRESSION_RANGE, Readout::Decimal)).rest(Rest::Print).shown(compressed),
        slider("tone.black-lift", oni_i18n::marked("Black lift"), TONE, Stage::Ends, ends, Slider::on(Knob::BlackLift, Print::BLACK_LIFT_RANGE, Readout::FinePercent)),
        slider("tone.white-lift", oni_i18n::marked("White lift"), TONE, Stage::Ends, ends, Slider::on(Knob::WhiteLift, Print::WHITE_LIFT_RANGE, Readout::Percent)),
        slider("proof.red", oni_i18n::marked("Red"), PROOF, Stage::Paper, proof, gain(Channel::Red)).shown(proofing),
        slider("proof.green", "Green", PROOF, Stage::Paper, proof, gain(Channel::Green)).shown(proofing),
        slider("proof.blue", oni_i18n::marked("Blue"), PROOF, Stage::Paper, proof, gain(Channel::Blue)).shown(proofing),
        slider("effects.vignette", "Vignette", EFFECTS, Stage::Negative, vignette, Slider::on(Knob::Vignette, Vignette::RANGE, Readout::Stops)),
        slider("effects.vignette-reach", oni_i18n::marked("Vignette reach"), EFFECTS, Stage::Negative, reach, Slider::on(Knob::VignetteReach, Vignette::REACH_RANGE, Readout::Percent))
            .idle_because(none_laid, lay_one),
        choice("effects.vignette-shape", oni_i18n::marked("Vignette shape"), EFFECTS, Stage::Negative, shape, shapes).idle_because(none_laid, lay_one),
        slider("effects.chrome", "Chrome", EFFECTS, Stage::Effects, chrome, Slider { fill: Fill::Metal, ..Slider::on(Knob::Chrome, SAUCE_RANGE, Readout::Percent) }).shown(coloured),
    ]
}

/// A channel's own hue, which its points are lit in.
fn hue(c: Channel) -> Hue {
    match c {
        Channel::Red => Hue::Red,
        Channel::Green => Hue::Green,
        Channel::Blue => Hue::Blue,
    }
}

/// A proof's gain on one print channel, its track from the channel's complement to its hue.
fn gain(c: Channel) -> Slider {
    Slider { fill: bipolar(c), ..Slider::on(Knob::Paper(c), PaperCorrection::RANGE, Readout::Stops) }
}

/// The names of a film effect's levels, as its readout writes them after its number.
mod names {
    use oni_i18n::marked;
    use oni_settings::PipelineSettings;

    pub fn grain(_: &PipelineSettings, rank: usize) -> Option<&'static str> {
        [marked("No grain"), marked("Light"), marked("The film's own"), marked("Strong"), marked("Very strong")].get(rank).copied()
    }

    pub fn grain_size(_: &PipelineSettings, rank: usize) -> Option<&'static str> {
        [marked("Fine"), marked("The film's own"), marked("Coarse")].get(rank).copied()
    }

    pub fn halation(_: &PipelineSettings, rank: usize) -> Option<&'static str> {
        [marked("No halation"), marked("Low"), marked("Moderate"), marked("High")].get(rank).copied()
    }

    pub(crate) fn halation_size(_: &PipelineSettings, rank: usize) -> Option<&'static str> {
        [marked("Narrow"), marked("Average"), marked("Wide")].get(rank).copied()
    }

    /// A film whose data sheet gives its MTF names its levels by it.
    pub fn bloom(s: &PipelineSettings, rank: usize) -> Option<&'static str> {
        let sheeted = s.film().is_some_and(|f| f.stock.effects().bloom.size > 0.0);
        let names = if sheeted {
            [marked("No bloom"), marked("Data sheet"), marked("Data sheet ×1.5"), marked("Data sheet ×2")]
        } else {
            [marked("No bloom"), marked("Fine, no data sheet"), marked("Medium, no data sheet"), marked("Wide, no data sheet")]
        };
        names.get(rank).copied()
    }
}
