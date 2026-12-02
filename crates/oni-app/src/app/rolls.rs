//! The roll gestures the core already carries, reached from the window: Reset the Roll…, Ungroup,
//! the Prepared Roll block's two keys, and Auto White Balance over several frames with its Each or
//! Average choice and its progress on the key.


use super::{Ctl, Pending, with_shell};
use crate::{App, Choice, PanelState};
use crate::app::gestures::Aloft;
use oni_core::balance::{Auto, Outcome, Strategy};
use oni_library::roll_membership::{self, ResetReach};
use oni_measure::choice;
use oni_i18n::{tr, trn};
use oni_settings::PipelineSettings;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

mod balance_words;
pub(in crate::app) mod balance_opened;
pub(in crate::app) mod film_base;
mod lighting_key;

/// Frames balanced at once: each holds a preview decode, about 100 MB, until its copy is made.
const BALANCERS: usize = 3;

/// What the Prepared Roll block shows: `RollScope`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct RollScope {
    pub measured: Option<usize>,
    pub unmeasured: Vec<String>,
    pub reference: bool,
}

/// A run of the balance key under way.
#[derive(Clone, Copy, Debug)]
pub(super) struct Batch {
    pub done: usize,
    /// The frames to measure, none yet while the targets are read.
    pub total: usize,
    pub started: std::time::Instant,
}

/// The balance's run under way, the choice picked last, which a choice of Each or Average carries, and the photo followed.
#[derive(Clone)]
pub(super) struct Balancing {
    pub run: Option<Batch>,
    pub auto: oni_core::balance::Auto,
    /// The open photo whose balance is laid as its reading lands, none being kept for it when it opened.
    pub follow: Option<String>,
    /// The open photo whose White point is laid as its reading lands, as `follow` is for its balance.
    pub white: Option<String>,
}

impl Default for Balancing {
    fn default() -> Balancing {
        Balancing { run: None, auto: oni_core::balance::Auto::Neutral, follow: None, white: None }
    }
}

/// A balance run shows in the status bar once it lasts this long; a quicker one never flashes it.
pub(super) const BALANCE_BAR_AFTER: std::time::Duration = std::time::Duration::from_millis(300);

impl super::State {
    /// `rollMembers`: the targets carrying a roll, in the gallery only.
    pub(super) fn roll_members(&self, gallery: bool) -> Vec<String> {
        if !gallery {
            return Vec::new();
        }
        let targets: HashSet<String> = self.preset_targets().into_iter().collect();
        self.rows().iter().filter(|e| e.film.is_some() && targets.contains(&e.path)).map(|e| e.path.clone()).collect()
    }

    /// `rollScope`: the frames measured with the open frame's roll, and those of its folder not.
    pub(super) fn roll_scope(&mut self) -> RollScope {
        let Some(id) = self.store.settings().roll_reference.as_ref().map(|r| r.id) else { return RollScope::default() };
        let members = self.store.measured_with(id);
        let open = self.open_path().map(str::to_string);
        let folder: Vec<String> = self
            .org
            .bands
            .iter()
            .find(|b| b.entries.iter().any(|e| Some(&e.path) == open.as_ref()))
            .map(|b| b.entries.iter().map(|e| e.path.clone()).collect())
            .unwrap_or_default();
        RollScope { reference: true, measured: Some(members.len()), unmeasured: folder.into_iter().filter(|p| !members.contains(p)).collect() }
    }
}

impl Ctl {
    pub(super) fn wire_rolls(me: &Rc<Ctl>, window: &crate::MainWindow) {
        let panel = window.global::<PanelState>();
        let p = me.clone();
        panel.on_join_roll(move || p.join_roll());
        let p = me.clone();
        panel.on_make_roll(move || p.make_roll_of_measured());
        let p = me.clone();
        window.global::<Choice>().on_chosen(move |i| p.balance_chosen(usize::try_from(i).ok()));
    }

    /// The Prepared Roll block and the balance key's note, from the open frame and the targets.
    pub(super) fn publish_rolls(&self) {
        let Some(w) = self.window() else { return };
        let (scope, count, open_alone) = {
            let mut s = self.state.borrow_mut();
            let targets = s.balance_targets();
            let open_alone = targets.len() == 1 && s.open_path() == targets.first().map(String::as_str);
            (s.roll_scope(), targets.len(), open_alone)
        };
        let panel = w.global::<PanelState>();
        panel.set_roll_state(match (scope.reference, scope.measured) {
            (false, _) => crate::RollState::Alone,
            (true, Some(_)) => crate::RollState::Prepared,
            (true, None) => crate::RollState::Finding,
        });
        panel.set_roll_measured(scope.measured.unwrap_or(0) as i32);
        panel.set_roll_unmeasured(scope.unmeasured.len() as i32);
        // Stated before the click, while the target can still change.
        let note = if !choice::needs_run(count, open_alone) || count == 0 {
            String::new()
        } else if count > 1 {
            tr!("Acts on {count} photos.", count = count)
        } else {
            tr("Acts on the selected photo, not the one on screen.").to_string()
        };
        panel.set_balance_note(note.into());
    }

    /// `applyRollToUnmeasured`: the roll's measurement and settings on the folder's frames it missed.
    fn join_roll(self: &Rc<Self>) {
        let paths = self.state.borrow_mut().roll_scope().unmeasured;
        if paths.is_empty() {
            return;
        }
        self.gesture(&paths, |store| store.join_roll(&paths));
    }

    /// `makeRollOfMeasured`: the frames measured together made a roll of their own.
    fn make_roll_of_measured(self: &Rc<Self>) {
        let all: HashSet<String> = {
            let mut s = self.state.borrow_mut();
            let Some(id) = s.store.settings().roll_reference.as_ref().map(|r| r.id) else { return };
            let open = s.open_path().map(str::to_string);
            let store = &mut s.store;
            let mut all: HashSet<String> = store.measured_with(id).into_iter().collect();
            all.extend(open);
            all
        };
        self.new_roll_from(&all);
        self.state.borrow_mut().store.forget_measured();
        self.publish_bar();
    }

    /// `applyFilm(nil, to: rollMembers, label: "Ungroup")`.
    pub(super) fn ungroup(self: &Rc<Self>) {
        let gallery = self.window().is_some_and(|w| w.global::<App>().get_gallery());
        let members = self.state.borrow().roll_members(gallery);
        if members.is_empty() {
            return;
        }
        self.gesture(&members, |store| store.apply_film(&members, None, tr("Ungroup")));
    }

    /// `targets`, else in the gallery the roll it stands on: Prepare the Roll's and Reset the Roll's.
    pub(in crate::app) fn roll_targets(&self) -> Vec<String> {
        let gallery = self.window().is_some_and(|w| w.global::<App>().get_gallery());
        self.state.borrow().roll_targets(gallery)
    }

    // MARK: - Reset the Roll

    /// `askResetToDefault`: the reach read off this thread, then a confirm naming what goes.
    pub(super) fn ask_reset_to_default(self: &Rc<Self>) {
        let picked = self.roll_targets();
        let library: Vec<String> = self.state.borrow().rows().iter().map(|e| e.path.clone()).collect();
        if picked.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            let reach = roll_membership::reset_reach(&picked, &library);
            with_shell(move |c| c.confirm_reset_to_default(reach));
        });
    }

    fn confirm_reset_to_default(self: &Rc<Self>, reach: ResetReach) {
        let count = reach.frames.len();
        if count == 0 {
            return;
        }
        let title = trn("Reset the Roll of This Photo?", "Reset the Roll of {n} Photos?", count as u64);
        let message = tr("Every photo of the roll goes back as it was scanned: the roll's preparation, the crops and every setting of the look go, a frame shot in RGB passes splits back into its three shots. Dust corrections, flat-fields, medals and EXIF stay. Undo brings them back.");
        let key = trn("Reset Photo", "Reset {n} Photos", count as u64);
        self.ask(&title, message, &key, true, Pending::ResetToDefault(reach));
    }

    pub(super) fn reset_to_default(self: &Rc<Self>, reach: ResetReach) {
        let touched: Vec<String> = reach.frames.iter().cloned().collect();
        self.gesture_as(tr("Reset the Roll"), &touched, |store| store.reset_to_default(&reach));
    }

    // MARK: - Auto White Balance over several frames

    /// `press(.balance)`: the open frame alone balances at once; a selection asks Each or Average;
    /// frames shown together take the average of their balances, as one look across them. `auto` is the choice picked.
    pub(super) fn auto_balance(self: &Rc<Self>, auto: oni_core::balance::Auto) {
        self.state.borrow_mut().balancing.auto = auto;
        if auto == oni_core::balance::Auto::Original {
            // Original reads nothing: laid at once on every target, one step, the outcome it is handed never read.
            let targets = self.together_paths().unwrap_or_else(|| self.state.borrow().balance_targets());
            let rest = oni_core::balance::Outcome { reference: None, filters: [0.0; 3] };
            let outcomes = targets.iter().map(|p| (p.clone(), rest.clone())).collect();
            return self.land_balance(self.take_off(), targets, Strategy::Each, auto, outcomes);
        }
        if self.together_shown() {
            return self.run_auto_balance(Strategy::Average, auto);
        }
        let count = self.state.borrow().balance_targets().len();
        if count == 0 || self.state.borrow().balancing.run.is_some() {
            return;
        }
        if !choice::asks_choice(count) {
            return self.run_auto_balance(Strategy::Each, auto);
        }
        let Some(w) = self.window() else { return };
        let (title, detail) = balance_words::asked(count);
        let c = w.global::<Choice>();
        c.set_title(title.into());
        c.set_message(detail.into());
        let keys = choice::STRATEGIES.iter().map(|&s| crate::AskKey { text: balance_words::label(s, count).into(), role: crate::AskRole::Option });
        c.set_keys(ModelRc::new(VecModel::from(keys.collect::<Vec<_>>())));
        c.set_shown(true);
        w.invoke_refocus();
        self.publish_bar();
    }

    fn balance_chosen(self: &Rc<Self>, i: Option<usize>) {
        if let Some(w) = self.window() {
            w.global::<Choice>().set_shown(false);
            w.invoke_refocus();
        }
        match i.and_then(|i| choice::STRATEGIES.get(i)) {
            Some(&strategy) => {
                let auto = self.state.borrow().balancing.auto;
                self.run_auto_balance(strategy, auto)
            }
            None => self.publish_bar(),
        }
    }

    /// `runAutoBalance`: every target read and measured off this thread, the key showing how far the run is, one undo
    /// step; `auto` is the segment pressed, Neutral for a preset naming the key.
    pub(super) fn run_auto_balance(self: &Rc<Self>, strategy: Strategy, auto: oni_core::balance::Auto) {
        if self.state.borrow().balancing.run.is_some() || self.busy_said(tr("Balance")) {
            return;
        }
        let (targets, open) = {
            let s = self.state.borrow();
            let open = s.open_path().map(|path| (path.to_string(), s.store.settings().clone()));
            (self.together_paths().unwrap_or_else(|| s.balance_targets()), open)
        };
        if targets.is_empty() {
            return;
        }
        self.disarm_window();
        // The open frame alone, its balance held for it this session, lands within the press, nothing read.
        if let (Some((o, s)), [only]) = (&open, targets.as_slice())
            && let Some(outcome) = (o == only).then(|| crate::measuring::held(o, s)).flatten()
        {
            return self.land_balance(self.take_off(), targets.clone(), strategy, auto, HashMap::from([(o.clone(), outcome)]));
        }
        // Held and shown from the press to its landing, so no second one starts; it counts once a frame is to be measured.
        self.state.borrow_mut().balancing.run = Some(Batch { done: 0, total: 0, started: std::time::Instant::now() });
        self.publish_batch();
        let aloft = self.take_off();
        std::thread::spawn(move || {
            // The open frame on its live settings, the others on their own sidecars, read here as a roll on a card
            // reads slowly; a frame whose balance is kept for them lands with the others, unmeasured.
            let (mut kept, mut lacking) = (HashMap::new(), Vec::new());
            for path in &targets {
                let s = match &open {
                    Some((o, s)) if o == path => s.clone(),
                    _ => {
                        let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
                        oni_settings::sidecar::read(Path::new(path), mosaic).map(|l| l.settings).unwrap_or_default()
                    }
                };
                match crate::measuring::kept(path, &s) {
                    Some(outcome) => drop(kept.insert(path.clone(), outcome)),
                    None => lacking.push((path.clone(), s)),
                }
            }
            if lacking.is_empty() {
                return with_shell(move |c| c.land_balance(aloft, targets, strategy, auto, kept));
            }
            let total = lacking.len();
            with_shell(move |c| {
                if let Some(b) = c.state.borrow_mut().balancing.run.as_mut() {
                    b.total = total;
                }
                c.publish_batch();
            });
            // Each frame's measuring copy is a decode, 0.35 s of the 0.4 s a frame takes, made off the
            // GPU's lock: a few at once, as Edit Together opens its frames.
            let frames = Arc::new(lacking);
            let (next, done, outcomes) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(Mutex::new(kept)));
            let workers: Vec<_> = (0..BALANCERS.min(frames.len()))
                .map(|_| {
                    let (frames, next, done, outcomes) = (frames.clone(), next.clone(), done.clone(), outcomes.clone());
                    std::thread::spawn(move || {
                        crate::decode_gate::in_background();
                        while let Some((path, s)) = frames.get(next.fetch_add(1, Ordering::Relaxed)) {
                            if let Some(found) = crate::measuring::measured(path, s) {
                                outcomes.lock().expect("outcomes").insert(path.clone(), found);
                            }
                            let count = done.fetch_add(1, Ordering::Relaxed) + 1;
                            with_shell(move |c| {
                                if let Some(b) = c.state.borrow_mut().balancing.run.as_mut() {
                                    b.done = b.done.max(count);
                                }
                                c.publish_batch();
                            });
                        }
                    })
                })
                .collect();
            for worker in workers {
                let _ = worker.join();
            }
            let outcomes = std::mem::take(&mut *outcomes.lock().expect("outcomes"));
            with_shell(move |c| c.land_balance(aloft, targets, strategy, auto, outcomes));
        });
    }

    /// The outcomes laid on the targets where they lie, one undo step, once no gesture on the disk runs: its step never
    /// cuts the one whose writes still run. The run ends here, the key held until then.
    fn land_balance(self: &Rc<Self>, aloft: Aloft, targets: Vec<String>, strategy: Strategy, auto: Auto, outcomes: HashMap<String, Outcome>) {
        let carry = self.moved_since(aloft);
        let (targets, outcomes) = (carry.paths(targets), carry.keyed(outcomes));
        if self.landing_held() {
            return self.after_disk(move |c| c.land_balance(aloft, targets, strategy, auto, outcomes));
        }
        let laid = {
            let mut s = self.state.borrow_mut();
            s.store.defer_rewrites(true);
            let laid = s.store.lay_balance(&targets, strategy, auto, &outcomes);
            s.store.defer_rewrites(false);
            laid.map(|failure| (failure, s.store.parked()))
        };
        let Ok((failure, parked)) = laid else {
            return self.after_disk(move |c| c.land_balance(aloft, targets, strategy, auto, outcomes));
        };
        self.touched_down(aloft);
        self.state.borrow_mut().last_change = Some(std::time::Instant::now());
        self.state.borrow_mut().balancing.run = None;
        self.publish_batch();
        // The open photo's balance is an edit of it, written at the hand's rest as a slider's is: only the other photos'
        // sidecars were written, so only their rows are read again and the gallery laid again for them.
        let open = self.state.borrow().open_path().map(str::to_string);
        let written: Vec<String> = targets.iter().filter(|p| Some(*p) != open.as_ref()).cloned().collect();
        let balanced = move |c: &Rc<Ctl>, reread: Option<crate::library::Reread>| {
            c.landed_with(&written, reread);
            // What the disk refused, as every landing says it, else the frames left unbalanced.
            let said = c.state.borrow_mut().store.failure.take().or(failure);
            if let Some(f) = said {
                c.say(&f);
            }
        };
        match parked {
            Some(deferred) => self.rewrite_off(tr("Balance"), deferred, Vec::new(), move |c, _, _, reread| balanced(c, Some(reread))),
            None => balanced(self, None),
        }
    }

    fn publish_batch(&self) {
        let Some(w) = self.window() else { return };
        let batch = self.state.borrow().balancing.run;
        let panel = w.global::<PanelState>();
        panel.set_balancing(batch.is_some());
        if let Some(b) = batch.filter(|b| b.total > 0) {
            panel.set_balance_fraction(b.done as f32 / b.total.max(1) as f32);
            panel.set_balance_progress(balance_words::progress(b.done, b.total).into());
        }
    }
}

impl super::State {
    /// Whether the balance key's run, from its press to its landing, is under way.
    pub fn balancing_run(&self) -> bool {
        self.balancing.run.is_some()
    }

    /// The balance key's targets, in the gallery's order: the selection, else the open frame.
    pub(super) fn balance_targets(&self) -> Vec<String> {
        crate::export::targets(&self.order, &self.selection(), self.open_path())
    }
}
