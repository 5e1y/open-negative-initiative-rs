//! The two gestures that make and unmake a roll: a measure landing on every frame Prepare the Roll
//! read, and Reset the Roll, its inverse, reaching whole rolls.

use super::{EditorStore, Written, gather};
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

/// What a measure's landing writes on a file: a frame's measured settings, or a pass under its lead's name and framing.
enum Landed {
    Frame(PipelineSettings),
    Pass(String, Geometry),
}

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
    /// `landRoll`: the open frame in memory, the others written as measured, a triplet's passes joined to their lead;
    /// one step, its sidecars rewritten off the host's thread where it runs them so.
    pub fn land_roll(&mut self, written: &[WrittenFrame], marker: Option<Marker>) -> usize {
        self.release();
        if self.deferring.is_some() {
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
        let handled: Vec<String> = written.iter().map(|(p, _, _)| p.clone()).collect();
        let mut beside = Written::default();
        if let Some((_, _, now)) = written.iter().find(|(p, _, _)| Some(p) == open.as_ref())
            && self.takes_hands()
        {
            beside = self.lay_open(now.clone(), &handled);
        }
        // Each frame takes its measured settings; its passes, the files beside it, name their lead on its framing.
        let mut landed: HashMap<String, Landed> = HashMap::new();
        for (lead, _, now) in written {
            let Some(passes) = &now.rgb_passes else { continue };
            let name = oni_library::paths::name(lead);
            for pass in rgb_passes::paths_beside(passes, lead).into_iter().filter(|p| p != lead) {
                landed.insert(pass, Landed::Pass(name.clone(), now.geometry));
            }
        }
        landed.extend(written.iter().filter(|(p, _, _)| Some(p) != open.as_ref()).map(|(p, _, now)| (p.clone(), Landed::Frame(now.clone()))));
        let others: Vec<String> = landed.keys().cloned().collect();
        // The frames landed, never counting the passes riding with them.
        let frames: Vec<String> = written.iter().filter(|(_, _, now)| now.pass_of.is_none()).map(|(p, _, _)| p.clone()).collect();
        let label: super::writes::Label = Box::new(measure_label);
        let deferred = self.deferred(beside, &others, Some(label), frames, move |path, s| match landed.get(path)? {
            Landed::Frame(now) => Some(now.clone()),
            Landed::Pass(lead, framing) => Some(joined(s, lead, *framing)),
        });
        self.deferring_marked(marker);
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
        gather(&mut step, self.modify(&others, |path, loaded| Some(defaulted(loaded, framings.get(path).copied()))));
        for id in &reach.references {
            self.measured.remove(&oni_library::roll_membership::RollKey::Measured(*id));
        }
        self.history.record(&step.0, &step.1, &reset_label(reach.frames.len()), None);
        reach.frames.len()
    }
}
