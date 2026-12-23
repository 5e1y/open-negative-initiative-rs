//! Gestures on several frames at once, each one step.

use super::*;
use oni_library::history::Medals;
use oni_settings::Medal;
use oni_settings::span::kept_by;

/// The frames a roll's new reference is laid on.
pub enum Reach {
    /// Those measured with the roll, beside the open frame.
    Measured(Id),
    /// Those of a list held as one roll, whichever reference each stands on, on the open frame's film type.
    Frames(Vec<String>),
}

impl EditorStore {
    /// Each target back to its imported state, one step for the gesture.
    pub fn reset_frames(&mut self, targets: &[String]) -> usize {
        self.reset_each(targets, parameters::reset_blank)
    }

    /// `reset_frames`, each frame's balance laid on what `read` keeps for it as it rests, as a press lays it (`rest_read`),
    /// and its White point on what `white` keeps (`rest_white`).
    pub fn reset_frames_read(
        &mut self,
        targets: &[String],
        read: impl Fn(&str, &PipelineSettings) -> Option<balance::Outcome> + Send + Sync + 'static,
        white: impl Fn(&str, &PipelineSettings) -> Option<f32> + Send + Sync + 'static,
    ) -> usize {
        let rested = move |path: &str, s: &PipelineSettings| {
            let rest = parameters::reset_blank(s);
            let found = read(path, &rest);
            let laid = balance::rest_read(rest, found.as_ref());
            let white = white(path, &laid);
            crate::auto::rest_white(laid, white)
        };
        self.lay_on(targets, rested, |n| trn("Reset {n} photo", "Reset {n} photos", n as u64))
    }

    /// Each target back to its own rest, `rested` read off its own settings, one step: a rest depends
    /// on the frame's mode, decode and measure, so no frame takes another's.
    pub(crate) fn reset_each(&mut self, targets: &[String], rested: impl Fn(&PipelineSettings) -> PipelineSettings + Send + Sync + 'static) -> usize {
        self.lay_on(targets, move |_, s| rested(s), |n| trn("Reset {n} photo", "Reset {n} photos", n as u64))
    }

    /// The bare film picked or passed on the open frame: every frame `reach` names laid on `reference`, then `then` on
    /// each, what the roll's automatic modes read on it, one step named `label`.
    pub fn lay_base(
        &mut self,
        reach: Reach,
        reference: &oni_settings::frame::RollReference,
        label: &str,
        then: impl Fn(&str, PipelineSettings) -> PipelineSettings + Send + Sync + 'static,
    ) -> usize {
        let on = self.path().map(str::to_string);
        self.lay_reference(reach, reference, move |p| if on.as_deref() == Some(p) { balance::rebased } else { balance::carried }, label, then)
    }

    /// The frames `reach` names carried onto `reference`, their whites, film or decode chosen otherwise, one step
    /// named `label`.
    pub fn lay_carried(
        &mut self,
        reach: Reach,
        reference: &oni_settings::frame::RollReference,
        label: &str,
        then: impl Fn(&str, PipelineSettings) -> PipelineSettings + Send + Sync + 'static,
    ) -> usize {
        self.lay_reference(reach, reference, |_| balance::carried, label, then)
    }

    /// Every frame `reach` names laid on `reference` as `lay` says of each, then `then`, one step named `label`; the open
    /// frame takes it whole, the others keep what they read of themselves.
    fn lay_reference(
        &mut self,
        reach: Reach,
        reference: &oni_settings::frame::RollReference,
        lay: impl Fn(&str) -> fn(&oni_settings::frame::RollReference, &PipelineSettings) -> PipelineSettings + Send + Sync + 'static,
        label: &str,
        then: impl Fn(&str, PipelineSettings) -> PipelineSettings + Send + Sync + 'static,
    ) -> usize {
        self.settle_under_way();
        if self.deferring() {
            return 0;
        }
        let (members, from): (Vec<String>, _) = match reach {
            Reach::Measured(id) => (self.measured_with(id).into_iter().collect(), Some(id)),
            Reach::Frames(frames) => (frames, None),
        };
        let (reference, label, mode) = (reference.clone(), label.to_string(), self.settings().mode);
        let open = self.path().map(str::to_string);
        let based = move |p: &str, s: &PipelineSettings| {
            let on = if open.as_deref() == Some(p) { reference.clone() } else { kept_by(&reference, s.roll_reference.as_ref()) };
            let on_roll = s.roll_reference.as_ref().is_some_and(|r| from.map_or(s.mode == mode && s.sheet.is_none(), |id| r.id == id));
            on_roll.then(|| then(p, lay(p)(&on, s)))
        };
        let step = self.lay_open(&members, &based);
        let deferred = self.deferred(step, &members, Finish::named(move |_| label.clone(), members.clone()), based);
        if from.is_some() {
            return self.launched(deferred);
        }
        // Frames of other rolls join this one: each roll's frames are found again.
        let laid = self.launched(deferred.candidates());
        self.measured.clear();
        laid
    }

    /// The conversion mode on every target; the frames open, every one targeted, take it as their own edit.
    pub fn apply_mode(&mut self, mode: ConversionMode, targets: &[String]) -> usize {
        let open: BTreeSet<&String> = self.frames.iter().map(|f| &f.path).collect();
        if !open.is_empty() && open == targets.iter().collect() {
            return usize::from(!self.apply(Command::Mode(mode)).changed.is_empty());
        }
        self.lay_on(targets, move |_, s| s.carried(mode), |n| {
            trn("Mode on {n} photo", "Mode on {n} photos", n as u64)
        })
    }

    /// The preset's rows on every target, one step; a preset naming the balance key measures each.
    pub fn apply_preset(&mut self, preset: &Preset, targets: &[String], measure: Option<&dyn Measure>) -> usize {
        let (name, laid) = (preset.name.clone(), preset.clone());
        let count = self.lay_on(targets, move |_, s| laid.apply(s), move |n| {
            trn("Apply \u{201c}{name}\u{201d}", "Apply \u{201c}{name}\u{201d} to {n} photos", n as u64).replace("{name}", &name)
        });
        if parameters::auto_balances(&preset.parameters)
            && let Some(measure) = measure
        {
            self.auto_balance(targets, Strategy::Each, balance::Auto::Neutral, measure);
        }
        count
    }

    /// The balance key on every target, read from each frame's own sidecar, never the screen; one
    /// step, so one undo takes the press back. `auto` is the segment pressed, Neutral for a preset naming the key.
    pub fn auto_balance(&mut self, targets: &[String], strategy: Strategy, auto: balance::Auto, measure: &dyn Measure) -> Option<String> {
        let lay = |o: &balance::Outcome, s: &PipelineSettings| balance::pressed(o, s, auto);
        self.release();
        let frames: Vec<(String, PipelineSettings)> = targets
            .iter()
            .map(|path| {
                let settings = match self.live(path) {
                    Some(live) => live.clone(),
                    None => sidecar::read(Path::new(path), self.mosaic(path)).map(|l| l.settings).unwrap_or_default(),
                };
                (path.clone(), settings)
            })
            .collect();
        let (landed, failure) = balance::run(&frames, strategy, measure);
        let outcomes: HashMap<String, balance::Outcome> = landed.into_iter().collect();
        let mut step = self.lay_open(targets, |p, s| outcomes.get(p).map(|o| lay(o, s)));
        let others: Vec<String> = outcomes.keys().cloned().collect();
        gather(&mut step, self.modify(&others, |p, s| outcomes.get(p).map(|o| lay(o, s))));
        let n = step.0.keys().filter(|p| outcomes.contains_key(*p)).count();
        let label = trn("Balance {n} photo", "Balance {n} photos", n as u64);
        self.history.record(&step.0, &step.1, &label, None);
        let message = failure.map(|f| f.to_string());
        if message.is_some() {
            self.failure = message.clone();
        }
        message
    }

    /// The balance key on every target from `found`'s readings, laid as `auto_balance` lays them, no sidecar read, the
    /// others rewritten off the host's thread; what it left unbalanced is said to its landing alone, kept for no other.
    pub fn lay_balance(
        &mut self,
        targets: &[String],
        strategy: Strategy,
        auto: balance::Auto,
        found: &HashMap<String, balance::Outcome>,
    ) -> Result<Option<String>, Writing> {
        self.landing()?;
        let read = |path: &str, _: &PipelineSettings| found.get(path).cloned();
        let frames: Vec<(String, PipelineSettings)> = targets.iter().map(|p| (p.clone(), PipelineSettings::default())).collect();
        let (landed, failure) = balance::run(&frames, strategy, &read);
        let outcomes: HashMap<String, balance::Outcome> = landed.into_iter().collect();
        let step = self.lay_open(targets, |p, s| outcomes.get(p).map(|o| balance::pressed(o, s, auto)));
        let others: Vec<String> = outcomes.keys().cloned().collect();
        let label = |n: usize| trn("Balance {n} photo", "Balance {n} photos", n as u64);
        let finish = Finish::named(label, outcomes.keys().cloned().collect());
        let deferred = self.deferred(step, &others, finish, move |p, s| outcomes.get(p).map(|o| balance::pressed(o, s, auto)));
        self.launched(deferred);
        Ok(failure.map(|f| f.to_string()))
    }

    /// Shim: the first open frame's roll, its preparation and settings, on the frames among `paths` standing on no roll,
    /// one step: a frame its settings say is on a roll, this one or another, is that roll's and is left as it is.
    pub fn join_roll(&mut self, paths: &[String]) -> usize {
        self.release();
        if self.deferring() {
            return 0;
        }
        let Some(reference) = self.settings().roll_reference.clone() else { return 0 };
        let donor = self.settings().clone();
        let label = |n: usize| trn("Join the roll", "Join the roll with {n} photos", n as u64);
        let finish = Finish::named(label, Vec::new()).when_changed().joining(RollKey::Measured(reference.id));
        let join = move |path: &str, loaded: &PipelineSettings| joining(&donor, path, loaded);
        let step = self.lay_open(paths, &join);
        let deferred = self.deferred(step, paths, finish, join);
        self.launched(deferred)
    }

    /// Each target turned and mirrored as `turned` lays it, its crop turning with it, one step.
    pub fn lay_orientation(&mut self, targets: &[String], turned: impl Fn(&str, &PipelineSettings) -> PipelineSettings + Send + Sync + 'static) -> usize {
        self.lay_on(targets, turned, |n| trn("Orientation on {n} photo", "Orientation on {n} photos", n as u64))
    }

    /// `applyFilm`: `set_film`, its step counting the photos; `None` ungroups.
    pub fn apply_film(&mut self, paths: &[String], film: Option<oni_settings::Film>, label: &str) -> usize {
        let label = label.to_string();
        self.film_on(paths, film, move |n| trn("{label} · {n} photo", "{label} · {n} photos", n as u64).replace("{label}", &label))
    }

    fn film_on(&mut self, paths: &[String], film: Option<oni_settings::Film>, label: impl Fn(usize) -> String + Send + 'static) -> usize {
        self.roll_on(paths, None, move |s| s.film = film.clone(), label)
    }

    /// The medal on each target's sidecar, its settings untouched, one step; the photos it labelled, a refusal for
    /// the host to say.
    pub fn lay_medal(&mut self, targets: &[String], medal: Medal) -> Vec<String> {
        self.release();
        if self.deferring() {
            return Vec::new();
        }
        let labels = targets.iter().map(|p| (p.clone(), medal)).collect();
        let label = |n: usize| trn("Medal on {n} photo", "Medal on {n} photos", n as u64);
        let deferred = self.deferred(Written::default(), &[], Finish::named(label, Vec::new()).medalled(medal), |_, _| None);
        self.launched_reaching(deferred.labelling(labels)).1
    }

    /// A medal step's labels laid back: each photo's own medal on undo, the one they took on redo.
    pub(super) fn medals_back(&self, medals: &Medals, undoing: bool) -> Vec<(String, Medal)> {
        let back = |path: &String, worn: &Medal| (path.clone(), if undoing { *worn } else { medals.after });
        medals.before.iter().map(|(path, worn)| back(path, worn)).collect()
    }

    /// A roll's marker and what it writes on its frames, one step: the marker first, so a
    /// marker the disk refuses leaves every frame as it was.
    pub fn lay_roll(
        &mut self,
        paths: &[String],
        marker: Option<Marker>,
        edit: impl Fn(&mut PipelineSettings) + Send + Sync + 'static,
        label: &str,
    ) -> usize {
        let label = label.to_string();
        self.roll_on(paths, marker, edit, move |_| label.clone())
    }

    fn roll_on(
        &mut self,
        paths: &[String],
        marker: Option<Marker>,
        edit: impl Fn(&mut PipelineSettings) + Send + Sync + 'static,
        label: impl Fn(usize) -> String + Send + 'static,
    ) -> usize {
        self.release();
        if self.deferring() {
            return 0;
        }
        if let Some(m) = marker.as_ref().filter(|m| m.before != m.after) {
            if let Err(e) = oni_library::folders::set_roll(m.after.as_ref(), &m.folder) {
                self.failure = Some(oni_i18n::tr!("The roll could not be written in its folder: {error}", error = refusal::cause(&e)));
                return 0;
            }
            self.marked = Some((m.folder.clone(), m.after.clone()));
        }
        let edited = move |_: &str, s: &PipelineSettings| {
            let mut next = s.clone();
            edit(&mut next);
            Some(next)
        };
        // The open frames join the step, as `applyFilm`'s.
        let step = self.lay_open(paths, &edited);
        let finish = Finish::named(label, paths.to_vec()).marked(marker);
        let deferred = self.deferred(step, paths, finish, edited);
        let deferred = deferred.preserving();
        self.launched(deferred)
    }
}

/// The photo at `path`, read as `loaded`, joining the roll `donor` stands on: the roll's preparation and settings, its own
/// look kept; none where `donor` stands on no roll or the photo already stands on one.
pub fn joining(donor: &PipelineSettings, path: &str, loaded: &PipelineSettings) -> Option<PipelineSettings> {
    let reference = donor.roll_reference.clone()?;
    if RollKey::of(path, loaded).is_some() {
        return None;
    }
    let all: BTreeSet<roll_settings::Field> = roll_settings::Field::ALL.into_iter().collect();
    let mut joined = roll_settings::copied(&all, donor, loaded);
    joined.roll_reference = Some(reference.clone());
    // The windows were placed on the decode the roll read; a joining RAW keeps no primaries.
    joined.primaries_converted = donor.primaries_converted && !loaded.decoded_from_mosaic;
    // What the donor read of itself is no other photo's.
    Some(balance::carried(&kept_by(&reference, None), &joined))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::frame::RollReference;

    fn on_roll(id: Id) -> PipelineSettings {
        let reference = RollReference { id, stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], ..Default::default() };
        PipelineSettings { roll_reference: Some(reference), ..PipelineSettings::rest(ConversionMode::Negative, false) }
    }

    /// Include Them gives the roll to a frame on no roll and never to one another roll's Prepare wrote.
    #[test]
    fn a_roll_joined_reaches_the_frames_on_no_roll_alone() {
        let dir = std::env::temp_dir().join(format!("oni-core-join-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (ours, theirs) = (Id::new(), Id::new());
        let laid = |name: &str, settings: Option<PipelineSettings>| {
            let path = dir.join(name);
            std::fs::write(&path, b"").unwrap();
            if let Some(s) = settings {
                sidecar::write(&s, &path, WriteOptions::default()).unwrap();
            }
            path.to_string_lossy().into_owned()
        };
        let frames = [laid("a.tif", Some(on_roll(ours))), laid("b.tif", None), laid("c.tif", Some(on_roll(theirs)))];
        let mut store = EditorStore::new(Archive::new(frames.to_vec(), |_: &Path| false));
        store.open(&frames[0]).unwrap();
        let reference = |p: &str| sidecar::read(Path::new(p), false).ok().and_then(|l| l.settings.roll_reference).map(|r| r.id);
        assert_eq!(store.join_roll(&frames[1..]), 1, "one frame joins");
        assert_eq!(reference(&frames[2]), Some(theirs), "another roll's frame keeps its roll");
        // Twin: the frame on no roll takes this one.
        assert_eq!(reference(&frames[1]), Some(ours));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
