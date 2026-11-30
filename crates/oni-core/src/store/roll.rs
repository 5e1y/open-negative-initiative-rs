//! The two gestures that make and unmake a roll: a measure landing on every frame Prepare the Roll
//! read, and Reset the Roll, its inverse, reaching whole rolls.

use super::{EditorStore, Settings, Written, gather};
use oni_library::history::Marker;
use crate::parameters;
use oni_i18n::trn;
use oni_library::roll_membership::ResetReach;
use oni_library::rgb_passes;
use oni_settings::frame::Geometry;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::PipelineSettings;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

/// One frame a measure wrote: its path, its settings before, its settings on the roll.
pub type WrittenFrame = (String, PipelineSettings, PipelineSettings);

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
    /// lead; one step.
    pub fn land_roll(&mut self, written: &[WrittenFrame], marker: Option<Marker>) -> usize {
        self.release();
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
        let mut before = Settings::new();
        let mut after = Settings::new();
        let handled: Vec<String> = written.iter().map(|(p, _, _)| p.clone()).collect();
        let mut beside = Written::default();
        // The frames landed, never counting the passes riding with them.
        let mut frames = 0;
        for (path, was, now) in written {
            if Some(path) == open.as_ref() {
                if self.takes_hands() {
                    beside = self.lay_open(now.clone(), &handled);
                    frames += usize::from(now.pass_of.is_none());
                }
                continue;
            }
            match sidecar::write(now, Path::new(path), WriteOptions::default()) {
                Ok(()) => {
                    before.insert(path.clone(), was.clone());
                    after.insert(path.clone(), now.clone());
                    frames += usize::from(now.pass_of.is_none());
                }
                Err(e) => self.failure = Some(oni_library::refusal::said(&e)),
            }
        }
        // A frame of passes: its two other files name their lead, in the same step so one undo takes it back.
        for (lead, _, now) in written {
            let Some(passes) = &now.rgb_passes else { continue };
            let name = oni_library::paths::name(lead);
            for pass in rgb_passes::paths_beside(passes, lead) {
                if pass == *lead {
                    continue;
                }
                let Ok(loaded) = sidecar::read(Path::new(&pass), self.mosaic(&pass)) else { continue };
                if !loaded.writable {
                    continue;
                }
                let next = joined(&loaded.settings, &name, now.geometry);
                if next == loaded.settings || sidecar::write(&next, Path::new(&pass), WriteOptions::default()).is_err() {
                    continue;
                }
                before.insert(pass.clone(), loaded.settings);
                after.insert(pass, next);
            }
        }
        let mut step = (before, after);
        gather(&mut step, beside);
        self.shown_together(&step.1);
        self.history.record_marked(&step.0, &step.1, &measure_label(frames), marker);
        frames
    }

    /// A roll prepared as digital, one step: the open frame in memory, the others through their sidecars, each on its
    /// film's reference, the roll's `base` where it chose none, with what the automatic modes `found` on it; every roll
    /// found again on the next ask.
    pub fn make_digital(&mut self, paths: &[String], found: &HashMap<String, crate::auto::Found>, base: oni_settings::VirtualStock) -> usize {
        let frames = self.lay_on(paths, |p, s| found.get(p).map_or_else(|| digital(s, base), |f| f.laid(&digital(s, base))), measure_label);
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
