//! A roll's preparation left halfway, kept in its folder's draft so the next launch resumes it where it stood: written
//! from the window step on, at each choice and, in order on a thread of its own; dropped once measured.

use crate::prepare::window::Placing;
use crate::studio::Studio;
use gpui::Context;
use oni_engine::prepare::{Capture, Step};
use oni_library::paths;
use oni_settings::prepare::{Draft, Mark};
use oni_settings::{ConversionMode, Id};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError, mpsc};

/// A folder's frames and the draft they are in, none taking them out, its refusal answered; or the writes before it done.
enum Job {
    Write(PathBuf, Vec<String>, Option<Draft>, futures::channel::oneshot::Sender<Option<String>>),
    Written(mpsc::Sender<()>),
}

fn writer() -> &'static Mutex<mpsc::Sender<Job>> {
    static WRITER: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
    WRITER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        let _ = std::thread::Builder::new().name("prepare drafts".into()).spawn(move || {
            for job in rx {
                match job {
                    Job::Write(folder, names, draft, said) => {
                        let refused = oni_settings::prepare::write(&folder, &names, draft.as_ref()).err();
                        let _ = said.send(refused.map(|e| e.to_string()));
                    }
                    Job::Written(done) => drop(done.send(())),
                }
            }
        });
        Mutex::new(tx)
    })
}

/// A draft's frames by file name: the roll's ticked, measured with it, and the frame taken as its flat-field not.
pub fn marked(frames: &[String], mask: Option<&str>) -> std::collections::BTreeMap<String, Mark> {
    let ticked = frames.iter().map(|f| (paths::name(f), Mark { ticked: true }));
    ticked.chain(mask.map(|m| (paths::name(m), Mark { ticked: false }))).collect()
}

/// The frame a draft keeps out of the measure, taken as its flat-field.
pub fn unticked(d: &Draft) -> Option<&str> {
    d.frames.iter().find(|(_, m)| !m.ticked).map(|(n, _)| n.as_str())
}

fn send(job: Job) -> bool {
    writer().lock().unwrap_or_else(PoisonError::into_inner).send(job).is_ok()
}

/// A wait on every draft queued so far, for a thread about to move a roll's files: a draft landing during the move
/// would write into the folder as it was.
pub fn drafts_drained() -> impl FnOnce() + Send + 'static {
    let (done, written) = mpsc::channel();
    let queued = send(Job::Written(done));
    move || {
        if queued {
            let _ = written.recv();
        }
    }
}

impl Studio {
    /// The roll's draft as it stands: none before its window step was reached, while it measures, or on a digital roll,
    /// which holds no choice to resume.
    fn draft(&mut self) -> Option<Draft> {
        let p = &self.prepare;
        if p.film == ConversionMode::Digital || p.busy() || (p.placing.is_none() && p.draft_id.is_none()) {
            return None;
        }
        let id = *self.prepare.draft_id.get_or_insert_with(Id::new);
        let frames = marked(&self.roll_frames(), self.prepare.digitised.mask_frame.as_deref());
        let (capture, p) = (self.capture(), &self.prepare);
        Some(Draft {
            id,
            step: if p.placing.is_some() { Step::Window } else { Step::Film }.name().into(),
            film: p.film,
            stock: p.stock.clone(),
            capture: capture.raw().into(),
            pass_order: p.digitised.order,
            pass_offset: Some(p.digitised.offset),
            flat_field: p.digitised.flat.clone(),
            window: p.placing.map(|w| w.window).or(p.drawn),
            frames,
        })
    }

    /// The draft written where it moved since it was last.
    pub fn save_draft(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.draft() else { return };
        if self.prepare.written.as_ref() != Some(&draft) {
            self.prepare.written = Some(draft.clone());
            self.queue_draft(Some(draft), cx);
        }
    }

    /// The roll measured: its frames taken out of the folder's draft, so it opens again on its first step.
    pub fn drop_draft(&mut self, cx: &mut Context<Self>) {
        if self.prepare.draft_id.take().is_some() {
            self.prepare.written = None;
            self.queue_draft(None, cx);
        }
    }

    /// As the window closes or the app quits: the draft written, its write and those before it waited for.
    pub fn close_draft(&mut self, cx: &mut Context<Self>) {
        self.save_draft(cx);
        drafts_drained()();
    }

    fn queue_draft(&self, draft: Option<Draft>, cx: &mut Context<Self>) {
        let Some(folder) = Some(self.roll_folder()).filter(|f| !f.is_empty()).map(PathBuf::from) else { return };
        let names = marked(&self.roll_frames(), self.prepare.digitised.mask_frame.as_deref()).into_keys().collect();
        self.queue_draft_in(folder, names, draft, cx);
    }

    /// `draft` queued for the frames `names` of `folder`, none taking them out of its drafts; a refusal said.
    pub(crate) fn queue_draft_in(&self, folder: PathBuf, names: Vec<String>, draft: Option<Draft>, cx: &mut Context<Self>) {
        let n = names.len() as u64;
        let (said, heard) = futures::channel::oneshot::channel();
        if !send(Job::Write(folder, names, draft, said)) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let Ok(Some(cause)) = heard.await else { return };
            let said = oni_i18n::trn("One frame's preparation could not be saved: {cause}", "{n} frames' preparation could not be saved: {cause}", n);
            let _ = this.update(cx, |this, cx| {
                this.notice.tell(oni_i18n::tr("Prepare the Roll"), said.replace("{cause}", &crate::editor::reader::said(&cause)));
                cx.notify();
            });
        })
        .detach();
    }

    /// The draft of the roll Prepare stands on, read off this thread once the drafts queued before are written, laid
    /// unless the roll or its photos changed or a hand chose meanwhile.
    pub fn resume_draft(&mut self, cx: &mut Context<Self>) {
        let Some(roll) = self.prepare.on.clone() else { return };
        let names: Vec<String> = self.paths.iter().filter(|p| self.in_roll(p)).map(|p| paths::name(p)).collect();
        let (folder, drained) = (PathBuf::from(&roll), drafts_drained());
        let read = cx.background_executor().spawn(async move {
            drained();
            (oni_settings::migrate::draft::found(&folder, &names), names)
        });
        cx.spawn(async move |this, cx| {
            let (drafts, names) = read.await;
            let _ = this.update(cx, |this, cx| this.lay_draft(drafts, &roll, &names, cx));
        })
        .detach();
    }

    /// The draft most of `roll`'s photos are in: its choices laid, its window step shown while the photo selected waits
    /// on its Prepare and no Prepare waits to go on, else its window kept for that step.
    fn lay_draft(&mut self, drafts: Vec<Draft>, roll: &str, names: &[String], cx: &mut Context<Self>) {
        let here = |d: &Draft| names.iter().filter(|n| d.frames.contains_key(*n)).count();
        let lead = drafts.iter().map(here).max().filter(|&n| n > 0);
        let Some(d) = drafts.into_iter().find(|d| Some(here(d)) == lead) else { return };
        let p = &self.prepare;
        let same = self.paths.iter().filter(|p| self.in_roll(p)).map(|p| paths::name(p)).eq(names.iter().cloned());
        if p.on.as_deref() != Some(roll) || !same || p.draft_id.is_some() || p.busy() || p.placing.is_some() {
            return;
        }
        let mask = unticked(&d).and_then(|n| self.paths.iter().find(|p| self.in_roll(p) && paths::name(p) == n).cloned());
        let window = matches!(Step::named(&d.step), Some(Step::Window)) && !self.prepare.goes_on && self.waits_on_prepare(self.index);
        let p = &mut self.prepare;
        (p.film, p.stock, p.draft_id, p.digitised.mask_frame) = (d.film, d.stock.clone(), Some(d.id), mask);
        p.digitised.capture = Capture::from_raw(&d.capture);
        (p.digitised.order, p.digitised.offset) = (d.pass_order, d.pass_offset.unwrap_or(0));
        p.digitised.flat = d.flat_field.or(p.digitised.flat.take());
        match window {
            true => self.window_step(d.window.map_or_else(Placing::default, Placing::at), cx),
            false => self.prepare.drawn = d.window,
        }
        self.prepare.written = self.draft();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frame taken as flat-field is kept in the draft unticked and read back as the mask's frame; twin: a draft of
    /// ticked frames alone names none.
    #[test]
    fn a_draft_keeps_the_flat_field_frame_out_of_the_measure() {
        let frames = ["/r/A.NEF".to_string(), "/r/B.NEF".to_string()];
        let marks = marked(&frames, Some("/r/F.NEF"));
        assert_eq!(marks.len(), 3);
        assert_eq!(marks["F.NEF"], Mark { ticked: false });
        assert_eq!(marks["A.NEF"], Mark { ticked: true });
        let d = |frames| Draft {
            id: Id::new(),
            step: "window".into(),
            film: ConversionMode::Negative,
            stock: None,
            capture: "camera".into(),
            pass_order: None,
            pass_offset: None,
            flat_field: None,
            window: None,
            frames,
        };
        assert_eq!(unticked(&d(marks)), Some("F.NEF"));
        assert_eq!(unticked(&d(marked(&frames, None))), None, "twin: no frame taken, none left out");
    }
}
