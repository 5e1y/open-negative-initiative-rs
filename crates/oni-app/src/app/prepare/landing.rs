//! A prepared roll's landing: its step laid on the store and its sidecars written off this thread, the status bar
//! counting them and the window answering, then the roll landed and the editor on its first frame.

use super::*;
use crate::app::gestures::Aloft;
use crate::library;
use crate::timing::Laps;

/// What a measure's landing takes back to this thread once its sidecars are written.
struct Measured {
    written: Written,
    passes: Vec<String>,
    /// Every file the landing wrote: the frames, their passes, the roll's frames the measure left.
    touched: Vec<String>,
    asked: Vec<String>,
    blank: Vec<String>,
}

impl Ctl {
    /// `landRoll`: nothing measured keeps the roll open and says why; else every frame written where it lies as one
    /// gallery step, off this thread, the editor on the roll's first frame alone, what was left out named.
    pub(in crate::app) fn land_measure(self: &Rc<Self>, aloft: Aloft, session: u64, written: Option<Written>, stopped: bool, asked: &[String], blank: &[String]) {
        let carry = self.moved_since(aloft);
        let written: Option<Written> = written.map(|w| w.into_iter().map(|(p, before, now)| (carry.path(&p), before, now)).collect());
        let (asked, blank) = (carry.paths(asked.to_vec()), carry.paths(blank.to_vec()));
        if self.landing_held() {
            return self.after_disk(move |c| c.land_measure(aloft, session, written, stopped, &asked, &blank));
        }
        self.touched_down(aloft);
        if self.state.borrow().prepare.session != session {
            return;
        }
        let Some(written) = written.filter(|w| !w.is_empty()) else {
            let _ = self.prepare_ended(session);
            self.state.borrow_mut().store.forget_measured();
            if !stopped {
                self.advise(tr("Something Went Wrong"), tr("No frame of this roll could be measured: the files could not be read, or the measuring window holds nothing to balance."));
            }
            self.publish_prepare();
            self.publish_bar();
            return;
        };
        let picked = self.state.borrow().prepare.stock.clone();
        // The folder prepared is marked a roll in the measure's own step, on the stock picked if any.
        let marker = written.first().and_then(|(first, _, _)| self.state.borrow().roll_marker_at(first, picked.as_deref()));
        let marked = marker.is_some();
        let laps = Laps::new(format!("prepare landing, measured, {} photos", written.len()));
        let passes: Vec<String> = written
            .iter()
            .filter_map(|(lead, _, now)| now.rgb_passes.as_ref().map(|p| (lead, p)))
            .flat_map(|(lead, p)| rgb_passes::paths_beside(p, lead).into_iter().filter(move |f| f != lead))
            .collect();
        // A roll its frames alone name takes the stock picked on each of them, in the measure's own step.
        let mut lay = written.clone();
        let named = (!marked).then(|| picked.as_deref().zip(written.first())).flatten();
        let beside = named.and_then(|(stock, (first, _, _))| self.state.borrow().roll_named_stock(first, stock)).map(|(film, frames, dyes)| {
            let named = move |s: &mut PipelineSettings| {
                s.film = Some(film.clone());
                crate::app::organising::roll_card::dyed(s, dyes.as_deref());
            };
            lay.iter_mut().for_each(|(_, _, now)| named(now));
            let lay: oni_core::store::roll::Beside = (frames, Arc::new(move |s: &PipelineSettings| {
                let mut s = s.clone();
                named(&mut s);
                s
            }));
            lay
        });
        let rest: Vec<String> = beside.iter().flat_map(|(frames, _)| frames.iter()).filter(|p| !written.iter().any(|(w, _, _)| w == *p)).cloned().collect();
        let touched: Vec<String> = written.iter().map(|(p, _, _)| p.clone()).chain(passes.iter().cloned()).chain(rest).collect();
        // The passes are marked under their leads in the library where the rows are read again, off this thread.
        let leads: Written = written.iter().filter(|(_, _, now)| now.rgb_passes.is_some()).cloned().collect();
        let index = move |i: &oni_library::LibraryIndex| super::passes::passes_indexed(i, &leads);
        let measured = Measured { written, passes, touched: touched.clone(), asked: asked.to_vec(), blank: blank.to_vec() };
        self.land_off(session, touched, laps, index, move |store| store.land_roll(&lay, marker.clone(), beside.clone()), move |c, landed, failure, reread, laps| {
            c.land_measured(session, measured, (landed, failure, reread), laps);
        });
    }

    /// The measure's sidecars written: the journal noted, then the roll landed.
    fn land_measured(self: &Rc<Self>, session: u64, measured: Measured, (landed, failure, reread): (usize, Option<String>, Option<library::Reread>), mut laps: Laps) {
        let Measured { written, passes, touched, asked, blank } = measured;
        let frames: Vec<String> = written.iter().map(|(p, _, _)| p.clone()).collect();
        let Some(prepared) = self.prepare_ended(session) else { return self.landed_with(&touched, reread) };
        let support = self.state.borrow().support.clone();
        crate::app::year::journal_in(&support).note(oni_library::journal::Kind::Measured, None, 0, landed as u32, None, oni_settings::Date::now());
        let message = failure.or_else(|| left_out(&asked, &written, &blank));
        laps.lap("the journal noted");
        // Indexed with the rows where the roll was written; else here, the roll having been written here.
        let indexed = reread.is_some();
        let index = move |c: &Rc<Ctl>| if indexed { rgb_passes::release() } else { c.index_passes(&written, &passes) };
        self.land_prepared(&frames, (&touched, reread), prepared, message, index, laps);
    }

    /// A roll's step laid on the store by `lay`, its sidecars rewritten off this thread where it has any, the progress
    /// counting them and `touched` read again in the library there; then `landed` with the frames it changed and what
    /// the disk refused. A step the store refuses waits for its writes; a rewrite that stops halfway ends the Prepare.
    pub(super) fn land_off(
        self: &Rc<Self>,
        session: u64,
        touched: Vec<String>,
        mut laps: Laps,
        index: impl FnOnce(&oni_library::LibraryIndex) + Send + 'static,
        lay: impl Fn(&mut oni_core::EditorStore) -> Result<usize, oni_core::store::Writing> + 'static,
        landed: impl FnOnce(&Rc<Self>, usize, Option<String>, Option<library::Reread>, Laps) + Send + 'static,
    ) {
        let laid = {
            let mut s = self.state.borrow_mut();
            let store = &mut s.store;
            store.defer_rewrites(true);
            let laid = lay(store);
            store.defer_rewrites(false);
            laid.map(|count| (count, store.failure.take(), store.parked()))
        };
        let Ok((count, failure, parked)) = laid else {
            return self.after_disk(move |c| c.land_off(session, touched, laps, index, lay, landed));
        };
        laps.lap("the step laid");
        let Some(deferred) = parked else { return landed(self, count, failure, None, laps) };
        self.rewrite_indexed(tr("Writing the roll"), deferred, touched, index, move |c, written, _, reread| {
            laps.lap("the sidecars written");
            let failure = c.state.borrow_mut().store.failure.take().or(failure);
            landed(c, count + written, failure, Some(reread), laps);
        });
        self.state.borrow_mut().prepare.writing = true;
        self.after_disk(move |c| c.landing_abandoned(session));
        self.publish_prepare();
    }

    /// The Prepare a roll's rewrite served, ended when the rewrite stopped halfway; a landed one has ended it already.
    fn landing_abandoned(self: &Rc<Self>, session: u64) {
        let writing = {
            let r = &self.state.borrow().prepare;
            r.session == session && r.writing
        };
        if writing && self.prepare_ended(session).is_some() {
            self.publish_prepare();
            self.publish_bar();
        }
    }

    /// The roll prepared on `written`, its first frame leading: the surface left with its drafts, the
    /// `touched` files laid again in the gallery, from their rows read where they were written, then `indexed` run; the editor on the first frame alone, or on the
    /// `prepared` roll as Settings asks, and `message` told; each part's time in the log after the `laps` before it.
    pub(super) fn land_prepared(
        self: &Rc<Self>,
        written: &[String],
        (touched, reread): (&[String], Option<library::Reread>),
        prepared: Vec<String>,
        message: Option<String>,
        indexed: impl FnOnce(&Rc<Self>),
        mut laps: crate::timing::Laps,
    ) {
        {
            let mut s = self.state.borrow_mut();
            s.last_change = Some(Instant::now());
            s.prepare.landed += 1;
            s.prepare.draft_id = None;
            s.prepare.set_shown(false);
        }
        self.drop_drafts();
        laps.lap("the drafts dropped");
        let open = self.state.borrow().open_path().map(str::to_string);
        if let Some(w) = self.window() {
            w.global::<App>().set_gallery(false);
        }
        if written.iter().any(|p| Some(p) == open.as_ref()) {
            self.disarm_window();
        }
        self.landed_with(touched, reread);
        laps.lap("the frames read again");
        indexed(self);
        laps.lap("the index written");
        // The roll's first frame alone, so a first edit never reaches the roll unseen; Settings may ask
        // for every frame together instead, led by the open frame when it was prepared (owner's call).
        let whole = self.state.borrow().preferences.whole_roll_after_prepare();
        if (!whole || !written.iter().any(|p| Some(p) == open.as_ref()))
            && let Some(first) = written.first()
        {
            self.state.borrow_mut().designate(first);
            if !self.aims_at(first) {
                self.open_photo(first);
            }
        }
        laps.lap("the first photo asked");
        if whole {
            self.state.borrow_mut().picks.selection = prepared.into_iter().collect();
        }
        self.follow_selection();
        laps.lap("the selection followed");
        // Laid once the first photo has opened, as an opening leaves the frame a measure landed on.
        self.after_opening(move |c| {
            c.state.borrow_mut().prepare.landed_alone = !whole;
            c.publish_landed();
        });
        self.publish_tiles();
        self.publish_organising();
        self.publish_tree();
        if let Some(m) = message {
            self.advise(tr("Prepare the Roll"), &m);
        }
        self.tell_fell_back();
        self.publish_prepare();
        self.publish_bar();
        laps.lap("the screens published");
        laps.whole();
    }
}

/// The frames a measure could not read, then those that held nothing to read, each by its name.
fn left_out(asked: &[String], written: &Written, blank: &[String]) -> Option<String> {
    let names = |paths: Vec<&String>| paths.iter().map(|p| oni_library::paths::name(p)).collect::<Vec<_>>().join(", ");
    let unread: Vec<&String> = asked.iter().filter(|p| !written.iter().any(|(w, _, _)| w == *p)).collect();
    let empty: Vec<&String> = blank.iter().filter(|p| written.iter().any(|(w, _, _)| w == *p)).collect();
    let lines: Vec<String> = [
        (!unread.is_empty()).then(|| trn("{names} could not be read and was left as it was.", "{names} could not be read and were left as they were.", unread.len() as u64).replace("{names}", &oni_i18n::named(&names(unread)))),
        (!empty.is_empty()).then(|| trn("{names} holds nothing to measure: it takes the roll's settings without weighing on them.", "{names} hold nothing to measure: they take the roll's settings without weighing on them.", empty.len() as u64).replace("{names}", &oni_i18n::named(&names(empty)))),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!lines.is_empty()).then(|| lines.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_measure_names_the_frames_it_could_not_read_and_those_that_held_nothing() {
        let asked: Vec<String> = ["/r/a.RW2", "/r/b.RW2", "/r/c.RW2"].map(String::from).into();
        let written: Written = asked[..2].iter().map(|p| (p.clone(), PipelineSettings::default(), PipelineSettings::default())).collect();
        let said = oni_i18n::spoken(&left_out(&asked, &written, &asked[1..2]).expect("two frames to name"));
        assert!(said.contains("c.RW2 could not be read") && said.contains("b.RW2 holds nothing to measure"), "{said}");
        assert!(!said.contains("a.RW2"));
        // Twin: every frame read and voting, nothing is said.
        assert_eq!(left_out(&asked[..2], &written, &[]), None);
    }
}
