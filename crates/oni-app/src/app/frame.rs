//! The frame the editor holds: its path and reading, what was decoded and rendered of it and what the
//! canvas asked, owned together so another frame or a close lets all of it go at once.

use super::*;

/// A state the hand chose on the history's column: a version the photo kept, by its place in the list, or a step, by its
/// mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Choice {
    Version(usize),
    Step(u64),
}

pub(in crate::app) struct Frame {
    pub path: String,
    /// How its preview was decoded: a sidecar naming another reading decodes it again.
    pub reading: render::Reading,
    /// Its preview, which the canvas renders, and its full-resolution pixels once built.
    pub negative: Option<Arc<Negative>>,
    pub full: Option<oni_graph::Source>,
    /// The heal run cutting patches on `full`, which ends with it.
    pub heal: Option<rendering::Healing>,
    /// What the canvas asked of it and was given, and Compare over it.
    pub requests: rendering::Requests,
    pub compare: rendering::Compare,
    /// The last render of it placed.
    pub placed: Option<Placed>,
    /// Its settings as a canvas tool found them, which the tool's Cancel puts back.
    pub tool_entry: Option<oni_settings::PipelineSettings>,
    pub frame_gesture: Option<cropping::FrameGesture>,
    /// The frame a straightening gesture set out from, the one it last wrote, and when.
    pub straightening: Option<(Geometry, Geometry, Instant)>,
    /// The stroke being painted, in fractions of the rendered frame, y down.
    pub painting_stroke: dedusting::live::Live,
    /// Opened read-only as its original was in the cloud: read again once the decode downloaded it.
    pub away: bool,
    /// The Film Base block as the hand folded it on this frame; none folds it on its pick.
    pub base_fold: Option<bool>,
    /// The Film Base key pressed: the photo's next click picks the bare film.
    pub base_armed: bool,
    /// When its preview's decode landed, and whether its decode or its render failed: the load bar reads both.
    pub decoded_at: Option<Instant>,
    pub failed: bool,
    /// The way its walk goes, played once its first picture comes, its JPEG or its render.
    pub walk: Option<i32>,
    /// The states the hand chose on the history's column: the one shown, or two compared.
    pub chosen: Vec<Choice>,
}

impl Frame {
    /// The two states compared while Compare is on, the earlier choice on the before.
    pub fn versus(&self) -> Option<(Choice, Choice)> {
        let [before, after] = self.chosen[..] else { return None };
        self.compare.split.map(|_| (before, after))
    }

    /// `path` opened under `reading`. The full resolution and its heal run stay when `previous` held the same frame.
    pub fn opened(path: &str, reading: render::Reading, previous: Option<Frame>) -> Frame {
        let (full, heal) = previous.filter(|p| p.path == path).map_or((None, None), |mut p| (p.full.take(), p.heal.take()));
        Frame {
            path: path.to_string(),
            reading,
            negative: None,
            full,
            heal,
            requests: rendering::Requests::default(),
            compare: rendering::Compare::default(),
            placed: None,
            tool_entry: None,
            frame_gesture: None,
            straightening: None,
            painting_stroke: Default::default(),
            away: false,
            base_fold: None,
            base_armed: false,
            decoded_at: None,
            failed: false,
            walk: None,
            chosen: Vec::new(),
        }
    }

    /// Its full resolution let go, up to 1.6 GB on a 24 MP frame, and the run cutting patches on it; the
    /// view builds it again once it asks.
    pub fn release_full(&mut self) {
        self.full = None;
        self.heal = None;
    }

    /// Read again under `reading`: what was decoded under the last one goes.
    pub fn reread(&mut self, reading: render::Reading) {
        self.reading = reading;
        self.negative = None;
        self.full = None;
        self.heal = None;
    }
}

impl State {
    /// The open frame when it is `path`'s: the one guard every landing of a background read goes
    /// through, as one for a frame left is stale.
    pub(in crate::app) fn frame_for(&mut self, path: &str) -> Option<&mut Frame> {
        self.frame.as_mut().filter(|f| f.path == path)
    }

    /// Whether a decode of `path` under `reading` is the open frame's: any other is superseded.
    pub(super) fn wants(&mut self, path: &str, reading: &render::Reading) -> bool {
        self.frame_for(path).is_some_and(|f| f.reading == *reading)
    }

    pub fn open_path(&self) -> Option<&str> {
        self.frame.as_ref().map(|f| f.path.as_str())
    }

    /// What `choice` lays on the open photo, its name and the photo's settings there, while the photo still lists it.
    pub(in crate::app) fn chosen_state(&self, choice: Choice) -> Option<(String, oni_settings::PipelineSettings)> {
        match choice {
            Choice::Version(at) => self.store.versions().get(at).map(|v| (v.name.clone(), v.settings.clone())),
            Choice::Step(mark) => {
                let (path, step) = (self.open_path()?, self.store.history().step(mark)?);
                let name = super::menus::step_name(step, Some(path)).unwrap_or_else(|| tr("Edits").to_owned());
                Some((name, step.after.get(path)?.clone()))
            }
        }
    }

    /// The two photos either side of `path` in the gallery's order, the next first: where a step goes from it.
    pub(in crate::app) fn neighbours(&self, path: &str) -> Vec<String> {
        let Some(at) = self.order.iter().position(|p| p == path) else { return Vec::new() };
        [at + 1, at.wrapping_sub(1), at + 2, at.wrapping_sub(2)].iter().filter_map(|&i| self.order.get(i)).cloned().collect()
    }

    /// The open frame's preview, once decoded.
    pub(in crate::app) fn negative(&self) -> Option<&Arc<Negative>> {
        self.frame.as_ref()?.negative.as_ref()
    }

    /// The open frame's path and preview, once decoded, for a thread to carry.
    pub(in crate::app) fn decoded(&self) -> Option<(String, Arc<Negative>)> {
        let f = self.frame.as_ref()?;
        Some((f.path.clone(), f.negative.clone()?))
    }
}

impl Ctl {
    /// The one close of the open frame, whose file is gone or moved out: everything of it goes, the
    /// held crop handle let go and Compare's split taken off the canvas with it.
    pub(in crate::app) fn close_frame(self: &Rc<Self>) {
        self.end_frame_gesture();
        let comparing = self.state.borrow_mut().frame.take().is_some_and(|f| f.compare.split.is_some());
        if comparing {
            self.show_split(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(path: &str) -> Frame {
        let mut f = Frame::opened(path, render::Reading::default(), None);
        f.placed = Some(Placed { x: 0.0, y: 0.0, width: 600.0, height: 400.0, full: (6048.0, 4032.0), whole: true, at_full_resolution: false });
        f
    }

    #[test]
    fn another_frame_opened_takes_no_place_from_the_last() {
        let next = Frame::opened("b", render::Reading::default(), Some(held("a")));
        assert!(next.placed.is_none(), "the last picture's place is not this one's");
        assert!(next.full.is_none() && next.negative.is_none() && next.requests.rendered == 0);
        assert!(held("a").placed.is_some(), "twin: a frame whose render was placed holds its place");
    }

    #[test]
    fn a_heal_run_ends_with_the_full_resolution_it_reads() {
        let running = |f: &mut Frame| {
            let (run, latest) = rendering::Healing::new(oni_settings::PipelineSettings::default());
            f.heal = Some(run);
            latest
        };
        let reads = |latest: &std::sync::Arc<std::sync::Mutex<Option<oni_settings::PipelineSettings>>>| latest.lock().unwrap().is_some();
        let mut f = held("a");
        let latest = running(&mut f);
        f.reread(render::Reading { slide: true, ..render::Reading::default() });
        assert!(!reads(&latest), "a reread left the run cutting on the old decode");
        let latest = running(&mut f);
        f.release_full();
        assert!(!reads(&latest), "the full resolution let go left its run");
        let latest = running(&mut f);
        let other = Frame::opened("b", render::Reading::default(), Some(f));
        assert!(!reads(&latest), "another frame opened left the last one's run");
        let mut f = other;
        let latest = running(&mut f);
        drop(f);
        assert!(!reads(&latest), "a closed frame left its run");
        // Twins: a frame still held, or opened again with its full resolution, keeps its run.
        let mut f = held("a");
        let latest = running(&mut f);
        f.requests = rendering::Requests::default();
        assert!(reads(&latest), "a run ended though its frame was held");
        let again = Frame::opened("a", render::Reading::default(), Some(f));
        assert!(reads(&latest) && again.heal.is_some(), "the same frame opened again lost its run");
    }
}
