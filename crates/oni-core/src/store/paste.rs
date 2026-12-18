//! Copy and paste of settings, whole or by family.

use super::*;
use crate::preset_parameters;

/// What Paste to Roll laid at once.
pub enum RollPaste {
    /// No open frame takes a hand: read-only, its original out of sight, or frames being written.
    Refused,
    /// Laid whole at once: the first open frame on no roll, or nothing copied.
    Laid,
    /// The roll's other frames, to rewrite off the host's thread.
    Off(Deferred),
}

impl RollPaste {
    pub fn off(self) -> Option<Deferred> {
        match self {
            RollPaste::Off(deferred) => Some(deferred),
            _ => None,
        }
    }
}

/// The board's key for the rows a copy carries when it carries fewer than the look's all.
const CARRIES: &str = "carries";

/// What a paste lays: the look of the settings copied, the rows the copy left out excepted.
pub(super) struct Copied {
    pub donor: PipelineSettings,
    left_out: BTreeSet<String>,
}

impl Copied {
    /// The look laid whole, then each row left out given back to the photo it lands on.
    pub(super) fn laid(&self, target: &PipelineSettings) -> PipelineSettings {
        parameters::apply(&self.left_out, target, &look_settings::copied(&self.donor, target))
    }
}

/// The codec's text, naming the rows it carries when they are fewer than the look's.
fn board_text(settings: &PipelineSettings, carries: &BTreeSet<String>) -> Result<String, String> {
    let text = document::encode_settings(settings).map_err(|e| e.to_string())?;
    if *carries == preset_parameters::pasted_rows() {
        return Ok(text);
    }
    let mut document: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    document[CARRIES] = carries.iter().cloned().collect::<Vec<String>>().into();
    Ok(document.to_string())
}

impl EditorStore {
    /// Copy Settings on `from`, else the panel's frame, read off its sidecar when not open, carrying
    /// the look's `carries` alone.
    pub fn copy_settings(&mut self, from: Option<&str>, carries: &BTreeSet<String>) {
        let live = match from {
            Some(path) => self.live(path),
            None => self.reference().map(|f| &f.live),
        };
        let read = match (live, from) {
            (Some(live), _) => Ok(live.clone()),
            (None, None) => Ok(self.blank.clone()),
            (None, Some(path)) => {
                let original = Path::new(path);
                sidecar::original_present(original).and_then(|()| sidecar::read(original, self.mosaic(path))).map(|l| l.settings).map_err(|e| refusal::said(&e))
            }
        };
        match read.and_then(|settings| board_text(&settings, carries)) {
            Ok(text) => self.board.settings = Some(text),
            Err(e) => self.failure = Some(e),
        }
    }

    pub(super) fn paste_source(&self) -> Option<Copied> {
        let text = self.board.settings.as_ref()?;
        let donor = oni_settings::migrate::document(text.as_bytes()).ok()?.document.settings;
        let named = serde_json::from_str::<serde_json::Value>(text).ok();
        let carries = named.as_ref().and_then(|v| v.get(CARRIES)).and_then(serde_json::Value::as_array);
        let left_out = match carries {
            Some(rows) => {
                let kept: BTreeSet<String> = rows.iter().filter_map(serde_json::Value::as_str).map(str::to_string).collect();
                preset_parameters::pasted_rows().difference(&kept).cloned().collect()
            }
            None => BTreeSet::new(),
        };
        Some(Copied { donor, left_out })
    }

    pub(super) fn reference_of(&self, path: &str) -> Option<Id> {
        match self.live(path) {
            Some(live) => live.roll_reference.as_ref().map(|r| r.id),
            None => self.archive.reference(path),
        }
    }

    /// Whether pasting onto `targets` lays one roll's look on another, which the hand confirms first.
    pub fn paste_check(&self, targets: &[String]) -> PasteCheck {
        let Some(copied) = self.paste_source() else { return PasteCheck::Nothing };
        if targets.is_empty() {
            return PasteCheck::Nothing;
        }
        let roll = copied.donor.roll_reference.as_ref().map(|r| r.id);
        if targets.iter().any(|t| self.reference_of(t) != roll) { PasteCheck::AnotherRoll } else { PasteCheck::Ready }
    }

    /// Lays the copied Color and Details tabs, or the rows the copy carries of them, on every target, one step.
    pub fn paste_settings(&mut self, targets: &[String]) -> usize {
        let Some(copied) = self.paste_source() else { return 0 };
        // An open frame counts among the targets whether or not the paste moved it.
        let open = self.frames.iter().filter(|f| f.takes() && targets.contains(&f.path));
        let open_unmoved = open.filter(|f| copied.laid(&f.live) == f.live).count();
        let laid = self.lay_on(targets, move |_, s| copied.laid(s), |n| {
            trn("Paste settings", "Paste settings to {n} photos", n as u64)
        });
        laid + open_unmoved
    }

    /// `donor`'s Color and Details tabs laid on every target, the board untouched, one step; the targets it changed.
    pub fn paste_look(&mut self, targets: &[String], donor: PipelineSettings) -> usize {
        self.lay_on(targets, move |_, s| look_settings::copied(&donor, s), |n| {
            trn("Paste settings", "Paste settings to {n} photos", n as u64)
        })
    }

    /// Every open frame in memory, then every other frame of each one's roll as part of that one step; open frames on
    /// no roll take the paste alone.
    pub fn paste_to_roll(&mut self) {
        if let Some(deferred) = self.paste_to_roll_begun().off() {
            let done = self.run_here(deferred);
            self.land_rewrite(done);
        }
    }

    /// `paste_to_roll` begun: the open frames laid in memory, the other frames of their rolls to rewrite by
    /// `Deferred::run`, off the host's thread, and to land as the one step; open frames on no roll take it at once, alone.
    pub fn paste_to_roll_begun(&mut self) -> RollPaste {
        self.release();
        if !self.takes_hands() || self.deferring() {
            return RollPaste::Refused;
        }
        let Some(copied) = self.paste_source() else { return RollPaste::Laid };
        let (keys, open) = (self.roll_keys(), self.paths());
        if keys.is_empty() {
            self.paste_settings(&open);
            return RollPaste::Laid;
        }
        let open = self.lay_open(&open, |_, s| Some(copied.laid(s)));
        // Every photo of the open ones' folders, read on the rewrite's thread for its roll: none scanned here.
        let others = self.beside_open();
        // A look pasted on the roll is a gesture of its own: it never joins the edit on top, nor an edit after it.
        let roll = move |p: &str, loaded: &PipelineSettings| RollKey::of(p, loaded).is_some_and(|k| keys.contains(&k)).then(|| copied.laid(loaded));
        RollPaste::Off(self.deferred(open, &others, Finish::named(|_| String::new(), Vec::new()), roll).candidates())
    }

    /// Shim: the first open frame's framing on the board.
    pub fn copy_framing(&mut self) {
        self.board.framing = Some(self.settings().geometry);
    }

    /// The copied framing on every target, one step, fitted inside each image whose full size `size` gives, those the
    /// host knows.
    pub fn paste_framing(&mut self, targets: &[String], size: impl Fn(&str) -> Option<(f64, f64)> + Send + Sync + 'static) -> usize {
        let Some(framing) = self.board.framing else { return 0 };
        self.lay_on(
            targets,
            move |path, s| {
                let mut geometry = framing;
                if let Some(size) = size(path) {
                    geometry.fit_crop_inside_image(size);
                }
                PipelineSettings { geometry, ..s.clone() }
            },
            |n| trn("Paste crop", "Paste crop to {n} photos", n as u64),
        )
    }

    /// One step for a gesture on several frames: those open in memory, the others on disk; the targets it changed.
    pub(super) fn lay_on(
        &mut self,
        targets: &[String],
        transform: impl Fn(&str, &PipelineSettings) -> PipelineSettings + Send + Sync + 'static,
        label: impl Fn(usize) -> String + Send + 'static,
    ) -> usize {
        self.lay_finished(targets, transform, Finish::named(label, targets.to_vec()))
    }

    /// `lay_on`, its step recorded as `finish` asks.
    pub(super) fn lay_finished(
        &mut self,
        targets: &[String],
        transform: impl Fn(&str, &PipelineSettings) -> PipelineSettings + Send + Sync + 'static,
        finish: Finish,
    ) -> usize {
        self.settle_under_way();
        if self.deferring() {
            return 0;
        }
        let step = self.lay_open(targets, |p, s| Some(transform(p, s)));
        let deferred = self.deferred(step, targets, finish, move |p, s| Some(transform(p, s)));
        self.launched(deferred)
    }
}
