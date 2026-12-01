//! The two gestures that make and unmake a roll: a measure landing on every frame Prepare the Roll
//! read, and Reset the Roll, its inverse, reaching whole rolls.

use super::deferred::Finish;
use super::{EditorStore, Written};
use oni_library::history::Marker;
use crate::parameters;
use oni_i18n::trn;
use oni_library::roll_membership::ResetReach;
use oni_library::rgb_passes;
use oni_settings::frame::Geometry;
use oni_settings::PipelineSettings;
use std::collections::{BTreeSet, HashMap};

/// One frame a measure wrote: its path, its settings before, its settings on the roll.
pub type WrittenFrame = (String, PipelineSettings, PipelineSettings);

/// The roll's frames a measure did not write, and what its landing lays on each: the stock picked on a roll its frames
/// alone name.
pub type Beside = (Vec<String>, std::sync::Arc<dyn Fn(&PipelineSettings) -> PipelineSettings + Send + Sync>);

/// A pass under its lead takes the lead's framing with its name.
pub fn joined(pass: &PipelineSettings, lead: &str, framing: Geometry) -> PipelineSettings {
    PipelineSettings { pass_of: Some(lead.to_string()), geometry: framing, ..pass.clone() }
}

/// Back to unconverted on the lead's framing, `None` keeping the pass's own.
pub fn split(pass: &PipelineSettings, framing: Option<Geometry>) -> PipelineSettings {
    let mut out = parameters::unconverted(pass);
    if let Some(framing) = framing {
        out.geometry = framing;
    }
    out
}

/// Reset the Roll: back to unconverted, a pass split from its lead, every crop gone (owner's call).
fn defaulted(settings: &PipelineSettings, framing: Option<Geometry>) -> PipelineSettings {
    PipelineSettings { geometry: Geometry::default(), ..split(settings, framing) }
}

/// A frame of a roll prepared as digital: no film to measure, no roll reference, as a new preparation replaces the one
/// before, its negative placed on its film's own reference, on the paper it names or none; on the roll's `base` film
/// where it rests on a digital photo's, a film a hand chose kept.
pub fn digital(settings: &PipelineSettings, base: oni_settings::VirtualStock) -> PipelineSettings {
    let digital = PipelineSettings { roll_reference: None, ..settings.carried(oni_settings::ConversionMode::Digital) };
    let rest = PipelineSettings::rest(oni_settings::ConversionMode::Digital, settings.decoded_from_mosaic).virtual_film;
    let stock = match digital.virtual_film {
        Some(film) if Some(film) == rest => base,
        _ => digital.film().map_or_else(Default::default, |f| f.stock),
    };
    digital.on_stock(stock)
}

/// The undo label of a measure, counting frames, never the passes riding with them.
pub fn measure_label(frames: usize) -> String {
    trn("Prepare the roll", "Prepare the roll of {n} photos", frames as u64)
}

pub fn reset_label(frames: usize) -> String {
    trn("Reset the Roll · {n} photo", "Reset the Roll · {n} photos", frames as u64)
}

impl EditorStore {
    /// `landRoll`: the open frame in memory, the others written, a triplet's passes joined to their
    /// lead, the roll's frames `beside` the measure laid as it says; one step.
    pub fn land_roll(&mut self, written: &[WrittenFrame], marker: Option<Marker>, beside: Option<Beside>) -> usize {
        self.release();
        if self.deferring() {
            return 0;
        }
        self.measured.clear();
        // The folder marked its roll in the same step; a marker the disk refuses leaves the frames to land.
        let mut marker = marker.filter(|m| m.before != m.after);
        if let Some(m) = &marker {
            match oni_library::folders::set_roll(m.after.as_ref(), &m.folder) {
                Ok(()) => self.marked = Some((m.folder.clone(), m.after.clone())),
                Err(e) => {
                    self.failure = Some(oni_i18n::tr!("The roll could not be written in its folder: {error}", error = oni_library::refusal::cause(&e)));
                    marker = None;
                }
            }
        }
        let open = self.path().map(str::to_string);
        let (rest, lay_rest) = beside.unzip();
        let rest: BTreeSet<String> = rest.unwrap_or_default().into_iter().filter(|p| !written.iter().any(|(w, _, _)| w == p)).collect();
        let handled: Vec<String> = written.iter().map(|(p, _, _)| p.clone()).chain(rest.iter().cloned()).collect();
        let mut open_step = Written::default();
        let mut laid: HashMap<String, PipelineSettings> = HashMap::new();
        for (path, _, now) in written {
            if Some(path) != open.as_ref() {
                laid.insert(path.clone(), now.clone());
            } else if self.takes_hands() {
                open_step = self.lay_open(now.clone(), &handled);
            }
        }
        if let Some(lay) = lay_rest.as_ref().filter(|_| open.as_ref().is_some_and(|p| rest.contains(p)) && self.takes_hands()) {
            let next = lay(&self.settings);
            open_step = self.lay_open(next, &handled);
        }
        // A frame of passes: its two other files name their lead, in the same step so one undo takes it back.
        let mut passes: HashMap<String, (String, Geometry)> = HashMap::new();
        for (lead, _, now) in written {
            let Some(beside) = &now.rgb_passes else { continue };
            for pass in rgb_passes::paths_beside(beside, lead).into_iter().filter(|p| p != lead) {
                passes.insert(pass, (oni_library::paths::name(lead), now.geometry));
            }
        }
        // The frames landed, never counting the passes riding with them.
        let counted: Vec<String> = written.iter().filter(|(_, _, now)| now.pass_of.is_none()).map(|(p, _, _)| p.clone()).collect();
        let rest: BTreeSet<String> = rest.into_iter().filter(|p| Some(p) != open.as_ref()).collect();
        let others: Vec<String> = laid.keys().chain(passes.keys()).chain(rest.iter()).cloned().collect();
        let deferred = self.deferred(open_step, &others, Finish::named(measure_label, counted).marked(marker), move |p, loaded| {
            let lead = passes.get(p);
            match laid.get(p) {
                Some(now) => Some(lead.map_or_else(|| now.clone(), |(name, framing)| joined(now, name, *framing))),
                None => lead.map(|(name, framing)| joined(loaded, name, *framing)).or_else(|| lay_rest.as_ref().filter(|_| rest.contains(p)).map(|lay| lay(loaded))),
            }
        });
        self.launched(deferred)
    }

    /// A roll prepared as digital, one step, no photo read: the open frame in memory, the others through their sidecars,
    /// each on its film's reference, the roll's `base` where it chose none; every roll found again on the next ask.
    pub fn make_digital(&mut self, paths: &[String], base: oni_settings::VirtualStock) -> usize {
        let frames = self.lay_on(paths, move |_, s| digital(s, base), measure_label);
        self.measured.clear();
        frames
    }

    /// `resetToDefault`: every frame reached back to unconverted, a triplet split into its three
    /// shots on the crop drawn, all as one step.
    pub fn reset_to_default(&mut self, reach: &ResetReach) -> usize {
        self.release();
        if self.deferring() {
            return 0;
        }
        let open = self.path().map(str::to_string);
        let frames: Vec<String> = reach.frames.iter().cloned().collect();
        let files: BTreeSet<String> = rgb_passes::expanded(&frames).into_iter().collect();
        let mut step = Written::default();
        // The open frame's passes are read before it is blanked.
        let mut framings: HashMap<String, Geometry> = HashMap::new();
        if let Some(current) = open.as_ref().filter(|p| files.contains(*p)) {
            if let Some(passes) = &self.settings.rgb_passes {
                for pass in rgb_passes::paths_beside(passes, current) {
                    if pass != *current {
                        framings.insert(pass, self.settings.geometry);
                    }
                }
            }
            if self.takes_hands() {
                let handled: Vec<String> = files.iter().cloned().collect();
                step = self.lay_open(defaulted(&self.settings, None), &handled);
            }
        }
        let others: Vec<String> = files.iter().filter(|p| Some(*p) != open.as_ref()).cloned().collect();
        for (pass, framing) in rgb_passes::framings(&others, &|p| self.mosaic(&p.to_string_lossy())) {
            framings.entry(pass).or_insert(framing);
        }
        for id in &reach.references {
            self.measured.remove(&oni_library::roll_membership::RollKey::Measured(*id));
        }
        let label = reset_label(reach.frames.len());
        let deferred = self.deferred(step, &others, Finish::named(move |_| label.clone(), Vec::new()), move |path, loaded| {
            Some(defaulted(loaded, framings.get(path).copied()))
        });
        self.launched(deferred);
        reach.frames.len()
    }
}
