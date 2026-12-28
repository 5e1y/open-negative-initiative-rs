//! Every setting the graph consumes, the rest a photograph is imported in, and the three families
//! a paste, a roll gesture and the frame itself each own.

use crate::axis::density_axis;
use crate::blocks::{
    Bloom, ChromaDenoise, FilmEdge, Gains, Grain, Halation, PaperCorrection, Sharpen, Texture, Vignette, chroma_decompression,
    filter_balance,
};
use crate::curves::{CurveSet, SaturationCurve};
use crate::dyes::DyeSet;
use crate::film::Film;
use crate::frame::{ContactSheetGrid, Correction, FlatField, Geometry, RgbPasses, RollReference};
use crate::geometry::placing::Placing;
use crate::lens::{LensCorrection, Radial};
use crate::levels::{Levels, LevelsSet};
use crate::modes::{ConversionMode, SourceEncoding};
use crate::paper::PaperStock;
use crate::rescue::Rescue;
use crate::spectrogram::Spectrogram;
use crate::tone::Print;
use crate::virtual_film::{VirtualFilm, VirtualStock};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Every setting, under the serialised names the sidecars already on disk carry. Optional fields are omitted when absent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PipelineSettings {
    pub mode: ConversionMode,
    /// A positive read as its own negative, every density flipped before the negative's conversion
    /// (owner's experiment); false, and unwritten, on every other frame.
    #[serde(rename = "invertedSource", skip_serializing_if = "std::ops::Not::not", default)]
    pub inverted_source: bool,
    /// The virtual film a digital photo is shot on, its negative read as a scanned one; unwritten on a
    /// frame that was never digital, and unrendered on any other mode.
    #[serde(rename = "virtualFilm", skip_serializing_if = "Option::is_none", default)]
    pub virtual_film: Option<VirtualFilm>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub film: Option<Film>,
    #[serde(rename = "manualOrder", skip_serializing_if = "Option::is_none", default)]
    pub manual_order: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub sheet: Option<ContactSheetGrid>,
    #[serde(rename = "decodedFromMosaic")]
    pub decoded_from_mosaic: bool,
    #[serde(rename = "captureStops")]
    pub capture_stops: f32,
    #[serde(rename = "primariesConverted")]
    pub primaries_converted: bool,
    /// A RAW read in its camera's own channels, balanced at its decode's white, with no colour matrix: a film's rest, a
    /// digital photo's resting on its matrix; false is unwritten, the camera's matrix carrying them into the working primaries.
    #[serde(rename = "cameraChannels", skip_serializing_if = "std::ops::Not::not", default)]
    pub camera_channels: bool,
    #[serde(rename = "sourceEncoding", skip_serializing_if = "Option::is_none", default)]
    pub source_encoding: Option<SourceEncoding>,
    #[serde(rename = "rgbPasses", skip_serializing_if = "Option::is_none", default)]
    pub rgb_passes: Option<RgbPasses>,
    #[serde(rename = "passOf", skip_serializing_if = "Option::is_none", default)]
    pub pass_of: Option<String>,
    pub geometry: Geometry,
    pub chroma: ChromaDenoise,
    pub gains: Gains,
    #[serde(rename = "densityCeiling")]
    pub density_ceiling: f32,
    /// The stock the roll was shot on, which picking a stock writes on its roll's frames: the curve Lighting reads its
    /// negative back through.
    #[serde(rename = "dyeSet")]
    pub dye_set: DyeSet,
    #[serde(rename = "flatField")]
    pub flat_field: FlatField,
    pub corrections: Vec<Correction>,
    pub levels: LevelsSet,
    #[serde(rename = "chromaDecompression")]
    pub chroma_decompression: f32,
    #[serde(rename = "chromaDecompressionByHand")]
    pub chroma_decompression_by_hand: bool,
    #[serde(rename = "rollReference", skip_serializing_if = "Option::is_none", default)]
    pub roll_reference: Option<RollReference>,
    /// A slide's gains as its gains-only measure placed them, on no roll reference: what its Source
    /// Balance rests on and a reset lands back on (owner's call).
    #[serde(rename = "measuredGains", skip_serializing_if = "Option::is_none", default)]
    pub measured_gains: Option<[f32; 3]>,
    #[serde(rename = "balanceMethod", skip_serializing_if = "Option::is_none", default)]
    pub balance_method: Option<String>,
    /// The Auto White Balance key's whole correction read on the photo, no choice's warmth or share in it.
    #[serde(rename = "balanceFilters", skip_serializing_if = "Option::is_none", default)]
    pub balance_filters: Option<[f32; 3]>,
    /// The Auto White Balance choice that laid the photo's filters; none once a hand moved them, or never laid.
    #[serde(rename = "balanceMode", skip_serializing_if = "Option::is_none", default)]
    pub balance_mode: Option<filter_balance::Auto>,
    /// The White point Auto White Point found on the photo when its roll was prepared, which its rest lays while
    /// Settings keeps that mode on.
    #[serde(rename = "autoWhitePoint", skip_serializing_if = "Option::is_none", default)]
    pub auto_white_point: Option<f32>,
    /// The laboratory's recipe laid on a ruined negative; none on a photo its conversion holds.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub rescue: Option<Rescue>,
    pub print: Print,
    /// The paper the enlarger prints the negative on; none shows the pure inversion.
    #[serde(rename = "printPaper", skip_serializing_if = "Option::is_none", default)]
    pub print_paper: Option<PaperStock>,
    pub density: f32,
    #[serde(rename = "manualCurves")]
    pub manual_curves: CurveSet,
    pub spectrogram: Spectrogram,
    pub saturation: SaturationCurve,
    pub vignette: Vignette,
    #[serde(rename = "secretSauce")]
    pub secret_sauce: f32,
    #[serde(rename = "paperCorrection")]
    pub paper_correction: PaperCorrection,
    pub texture: Texture,
    pub sharpen: Sharpen,
    pub grain: Grain,
    pub halation: Halation,
    pub bloom: Bloom,
    /// The film and the white a digital photo is shown in; a scan keeps it unrendered.
    #[serde(rename = "filmEdge")]
    pub film_edge: FilmEdge,
    /// A digital photo's lens, corrected by hand; a film mode keeps it unrendered.
    #[serde(rename = "lensCorrection")]
    pub lens_correction: LensCorrection,
}

impl Default for PipelineSettings {
    fn default() -> Self {
        PipelineSettings {
            mode: ConversionMode::Negative,
            inverted_source: false,
            virtual_film: None,
            film: None,
            manual_order: None,
            sheet: None,
            decoded_from_mosaic: false,
            capture_stops: 0.0,
            primaries_converted: false,
            camera_channels: false,
            source_encoding: None,
            rgb_passes: None,
            pass_of: None,
            geometry: Geometry::default(),
            chroma: ChromaDenoise::default(),
            gains: Gains::default(),
            density_ceiling: density_axis::base(),
            dye_set: DyeSet::default(),
            flat_field: FlatField::default(),
            corrections: Vec::new(),
            levels: LevelsSet::default(),
            chroma_decompression: chroma_decompression::BASE,
            chroma_decompression_by_hand: false,
            roll_reference: None,
            measured_gains: None,
            balance_method: None,
            balance_filters: None,
            balance_mode: None,
            auto_white_point: None,
            rescue: None,
            print: Print::default(),
            print_paper: None,
            density: 0.0,
            manual_curves: CurveSet::default(),
            spectrogram: Spectrogram::default(),
            saturation: SaturationCurve::default(),
            vignette: Vignette::default(),
            secret_sauce: 0.0,
            paper_correction: PaperCorrection::default(),
            texture: Texture::default(),
            sharpen: Sharpen::default(),
            grain: Grain::default(),
            halation: Halation::default(),
            bloom: Bloom::default(),
            film_edge: FilmEdge::NONE,
            lens_correction: LensCorrection::default(),
        }
    }
}

impl PipelineSettings {
    /// The state a photograph is imported in, on ONI Default; a digital photo on the neutral film, with its rests.
    pub fn rest(mode: ConversionMode, mosaic: bool) -> PipelineSettings {
        let mut block = PipelineSettings { mode, decoded_from_mosaic: mosaic, print_paper: None, ..PipelineSettings::default() };
        // A slide rests on ONI Flat, its light shown as it is (owner's call).
        block.print_paper = (!mode.is_slide()).then_some(PaperStock::ONI_DEFAULT);
        block.density_ceiling = density_axis::rest(mosaic, mode);
        block.levels = LevelsSet::neutral(mode, block.density_ceiling);
        block.camera_channels = PipelineSettings::rests_in_channels(mode, mosaic);
        if mode.is_digital() {
            block = block.picking(VirtualStock::NEUTRAL);
        }
        block
    }

    /// Whether a RAW rests in its camera's own channels: a film's does, as a matrix made for a scene sank a negative's thin
    /// blue layer under its bare film; a digital photo's is a scene, read through the matrix its films were tuned on.
    pub fn rests_in_channels(mode: ConversionMode, mosaic: bool) -> bool {
        mosaic && !mode.is_digital()
    }

    /// Whether the frame is read as a positive, its light shown as it is: a scanned slide, or a digital photo shot on a
    /// reversal film, whose scan is that slide's.
    pub fn reads_positive(&self) -> bool {
        self.mode.reads_positive() || self.film().is_some_and(|f| f.stock.entry().reversal)
    }

    /// The kernel's `invertFlag`: 0 where the frame reads as a positive, its density turned over on the axis' top.
    pub fn invert_flag(&self) -> f32 {
        if self.reads_positive() { 0.0 } else { 1.0 }
    }

    /// The paper the render prints on: the one the frame names, where a file defines it (owner's call: a paper is a
    /// choice laid over the inversion, never a default).
    pub fn paper(&self) -> Option<PaperStock> {
        self.print_paper.filter(|p| p.is_known())
    }

    /// The colour compression the print takes: the stored one, or its paper's rest, none without a paper.
    pub fn colour_compression(&self) -> f32 {
        self.print.colour_compression.unwrap_or_else(|| self.paper().and_then(|p| p.rests()).map_or(0.0, |r| r.compression))
    }

    /// Colour sauce as the print takes it: the stored one, or on a scanned colour negative its paper's rest, whole with no
    /// paper; none in every other mode.
    pub fn colour_sauce(&self) -> f32 {
        let own = || if self.mode == ConversionMode::Negative { self.paper().and_then(|p| p.rests()).map_or(1.0, |r| r.sauce) } else { 0.0 };
        self.print.colour_sauce.unwrap_or_else(own)
    }

    /// Hue bands as the print takes them: the stored ones, or whole on a scanned colour negative, none in every other mode.
    pub fn hue_bands(&self) -> f32 {
        self.print.hue_bands.unwrap_or(if self.mode == ConversionMode::Negative { 1.0 } else { 0.0 })
    }

    /// Black lift and White lift as the print lays them.
    pub fn lifts(&self) -> (f32, f32) {
        (self.print.black_lift, self.print.white_lift)
    }

    /// These settings as a hand picks `paper`: printed on it at its own compression and Colour sauce, as a film picked lays
    /// its own effects, its lifts kept; the paper already in use writes nothing.
    pub fn on_paper(&self, paper: Option<PaperStock>) -> PipelineSettings {
        if paper == self.print_paper {
            return self.clone();
        }
        let mut out = PipelineSettings { print_paper: paper, ..self.clone() };
        (out.print.colour_compression, out.print.colour_sauce) = (None, None);
        out
    }

    /// Whether the frame shows its pure inversion, the window's shares as they are: one that prints on no paper.
    pub fn shows_inversion(&self) -> bool {
        self.paper().is_none()
    }

    /// These settings shot on `stock`, its exposure kept: its negative's gains, windows and dyes placed from
    /// the stock's reference, as Prepare the Roll places a roll's.
    pub fn on_stock(&self, stock: VirtualStock) -> PipelineSettings {
        let mut out = self.clone();
        let reference = stock.reference();
        out.virtual_film = Some(VirtualFilm { stock, exposure: self.virtual_film.map_or(0.0, |f| f.exposure) });
        out.gains.stops = reference.stops;
        out.levels = stock.levels();
        out.dye_set = stock.dye_set();
        // Shot on a reversal film, it is a slide, which rests on ONI Flat.
        if stock.entry().reversal {
            out.print_paper = None;
        }
        out
    }

    /// These settings as a hand picks `stock` for them: shot on it, their film effects on the rests the stock gives.
    pub fn picking(&self, stock: VirtualStock) -> PipelineSettings {
        let mut out = self.on_stock(stock);
        let effects = stock.effects();
        (out.halation, out.bloom, out.grain) = (effects.halation, effects.bloom, effects.grain);
        out
    }

    /// These settings on mode `next`: each value still on its mode's rest takes the next one's, so a
    /// mode change moves no value the hand placed and leaves none on another mode's rest.
    pub fn carried(&self, next: ConversionMode) -> PipelineSettings {
        let mut moved = self.clone();
        moved.mode = next;
        // A positive read as a negative is one as long as it stays a negative.
        moved.inverted_source &= next == ConversionMode::Negative;
        moved.density_ceiling = density_axis::carried(self.density_ceiling, self.decoded_from_mosaic, self.mode, next);
        if self.mode != next {
            let (from, to) = (PipelineSettings::rest(self.mode, self.decoded_from_mosaic), PipelineSettings::rest(next, self.decoded_from_mosaic));
            let (black, to_black) = (Levels::resting_black(self.mode, self.density_ceiling), Levels::resting_black(next, moved.density_ceiling));
            let windows = [&mut moved.levels.red, &mut moved.levels.green, &mut moved.levels.blue];
            for ((window, rest), next_rest) in windows.into_iter().zip(from.levels.windows()).zip(to.levels.windows()) {
                if *window == rest {
                    *window = next_rest;
                } else if window.black == black {
                    window.set_black(to_black);
                }
            }
            // A digital photo's film, its gains and its dyes rest on the stock's reference.
            if self.gains == from.gains {
                moved.gains = to.gains;
            }
            if self.dye_set == from.dye_set {
                moved.dye_set = to.dye_set;
            }
            if self.virtual_film == from.virtual_film {
                moved.virtual_film = to.virtual_film;
            }
            if self.grain.amount == from.grain.amount {
                moved.grain.amount = to.grain.amount;
            }
            if self.halation == from.halation {
                moved.halation = to.halation;
            }
            if self.print_paper == from.print_paper {
                moved.print_paper = to.print_paper;
            }
            if self.camera_channels == from.camera_channels {
                moved.camera_channels = to.camera_channels;
            }
        }
        moved
    }

    /// The reference a negative of the laboratory stands on; none on a slide, a digital photo, or a negative whose bare film
    /// is still to pick.
    pub fn laboratory(&self) -> Option<&RollReference> {
        let film = matches!(self.mode, ConversionMode::Negative | ConversionMode::Monochrome) && !self.inverted_source;
        self.roll_reference.as_ref().filter(|r| film && !r.awaiting_base)
    }

    /// The recipe the photo is drawn by, with the reference it stands on; none where it takes none, or at no amount.
    pub fn rescued(&self) -> Option<(Rescue, &RollReference)> {
        self.rescue.filter(|x| x.amount > 0.0).zip(self.laboratory())
    }

    /// The lens corrections' radial map on a scan of `size` pixels: a digital photo's alone, so a film
    /// mode renders none it hides; `None` at rest.
    pub fn lens(&self, size: (f64, f64)) -> Option<Radial> {
        self.lens_correction.radial(size).filter(|_| self.mode.is_digital())
    }

    /// The optical vignetting's stops at the corner, a digital photo's alone; `None` at rest.
    pub fn optical_vignetting(&self) -> Option<f32> {
        self.lens_correction.vignetting_stops().filter(|_| self.mode.is_digital())
    }

    /// The map between the scan of `size` pixels and the frame stage 0 hands on, the lens included.
    pub fn placing(&self, size: (f64, f64)) -> Placing {
        self.geometry.placing(size).through(self.lens(size))
    }

    /// The virtual film a digital photo is shot on, its stock's default where none is stored; none on a
    /// film mode, which keeps it unrendered.
    pub fn film(&self) -> Option<VirtualFilm> {
        self.mode.is_digital().then(|| self.virtual_film.unwrap_or_default())
    }

    /// A digital photo on a film it is offered no more reads on the first one its menu lists; a key no file defines keeps
    /// its key until the file is back.
    pub(crate) fn on_offered_film(self) -> PipelineSettings {
        let Some(film) = self.film() else { return self };
        let catalogue = crate::stocks::current();
        if catalogue.virtual_film(film.stock).is_none_or(|e| e.offered()) {
            return self;
        }
        let first = catalogue.films().iter().filter_map(|k| k.film).find(|v| catalogue.virtual_film(*v).is_some_and(|e| e.offered()));
        first.map_or(self.clone(), |v| self.on_stock(v))
    }

    /// A black and white picture: a monochrome roll's, or a digital photo's on a black and white film, whose
    /// negative holds silver alone and is read as a monochrome roll's is.
    pub fn is_monochrome(&self) -> bool {
        self.mode.is_monochrome() || self.film().is_some_and(|f| f.stock.is_silver())
    }

    /// The Auto White Balance choice the photo shows: the one that laid its filters while they are still exactly what it
    /// lays on the key's correction, none once anything else wrote them; Original reads no correction.
    pub fn auto_balance_mode(&self) -> Option<filter_balance::Auto> {
        let auto = self.balance_mode?;
        let full = if auto == filter_balance::Auto::Original { [0.0; 3] } else { self.balance_filters? };
        (self.print.filters() == auto.laid(full)).then_some(auto)
    }

    /// Every neighbourhood stage off, for thumbnails and per-pixel checks.
    pub fn per_pixel_only(&self) -> PipelineSettings {
        let mut out = self.clone();
        out.sharpen.amount = 0.0;
        out.chroma = ChromaDenoise::OFF;
        out.texture = Texture::default();
        out
    }
}

/// What a settings paste and Apply Settings to Roll carry: the Color and Details tabs, whole.
pub mod look_settings {
    use super::*;
    use crate::fields::{Family, FieldSet};

    pub fn copied(donor: &PipelineSettings, target: &PipelineSettings) -> PipelineSettings {
        let mut out = target.clone();
        for field in FieldSet::of_family(Family::Look).iter() {
            field.carry(donor, &mut out);
        }
        out
    }
}

/// What a roll shares: the Roll Settings pane's fields, one value on every frame of the roll.
pub mod roll_settings;
