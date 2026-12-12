//! One gesture on the disk at a time: a move, a rename or a rewrite of many photos runs off the interface thread, and
//! another waits for it, said so, as it would act on paths the first one moves.

use crate::studio::Studio;
use gpui::Context;
use oni_i18n::tr;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

thread_local! {
    /// The photos the gesture on the disk acts on and when it began, which a close names should it not end.
    static FLYING: RefCell<Option<(Vec<String>, Instant)>> = const { RefCell::new(None) };
}

/// Steps waiting for the disk gesture under way to land.
pub type AfterDisk = Vec<Box<dyn FnOnce(&mut Studio, &mut Context<Studio>)>>;

/// The photos the gesture on the disk under way acts on and when it began; none while the disk is free.
pub fn flying() -> Option<(Vec<String>, Instant)> {
    FLYING.with(|f| f.borrow().clone())
}

impl Studio {
    /// The gesture on the disk under way: a move or a rename, a reading whose writes follow, the roll's rewrites,
    /// Prepare or an export; the edit under way recorded first.
    pub fn disk_gesture(&mut self) -> Option<String> {
        self.store.settle_under_way();
        let writing = self.editor.reading.is_some() || self.store.deferring();
        self.disk_busy
            .clone()
            .or_else(|| writing.then(|| tr("Writing…").to_string()))
            .or_else(|| self.prepare.progress.is_some().then(|| tr("Prepare the Roll").to_string()))
            .or_else(|| self.export.running.is_some().then(|| tr("Export").to_string()))
    }

    /// Whether a gesture on the disk runs, said so under the name of the gesture `title` the hand asked.
    pub fn busy_said(&mut self, title: &str) -> bool {
        let Some(running) = self.disk_gesture() else { return false };
        self.notice.tell(title, oni_i18n::tr!("“{gesture}” is still under way: try again once it is done.", gesture = running));
        true
    }

    /// Whether files move or photos are rewritten, said so under the gesture `title` the hand asked: a photo opened or
    /// written meanwhile would be read or written where the move takes it from, or before the rewrite reaches it.
    pub fn moving_said(&mut self, title: &str) -> bool {
        self.store.settle_under_way();
        (self.disk_busy.is_some() || self.store.deferring()) && self.busy_said(title)
    }

    /// Whether a gesture's photos are being written, said so under its own name for a photo asked meanwhile: opened
    /// before the writes reach it, it would show and keep what they replace.
    pub fn writes_said(&mut self) -> bool {
        let running = self.disk_gesture().filter(|_| self.store.deferring());
        running.is_some_and(|running| self.busy_said(&running))
    }

    /// `then` once no gesture runs on the disk, at once while none does: a step the store refuses under another's writes.
    pub fn after_disk(&mut self, then: impl FnOnce(&mut Studio, &mut Context<Studio>) + 'static, cx: &mut Context<Self>) {
        match self.disk_busy {
            None => then(self, cx),
            Some(_) => self.after_disk.push(Box::new(then)),
        }
    }

    /// `run` off the interface thread as the gesture `busy` on `photos`, every other gesture on the disk waiting, then
    /// `land` here with what it did; a run that never starts or never ends frees the disk all the same, said so.
    pub fn on_disk<T: Send + 'static>(
        &mut self,
        (busy, photos): (String, Vec<String>),
        run: impl FnOnce() -> T + Send + 'static,
        land: impl FnOnce(&mut Studio, T, &mut Context<Studio>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.disk_busy = Some(busy);
        FLYING.with(|f| *f.borrow_mut() = Some((photos, Instant::now())));
        let (tx, rx) = futures::channel::oneshot::channel();
        let spawned = std::thread::Builder::new().name("disk gesture".into()).spawn(move || drop(tx.send(catch_unwind(AssertUnwindSafe(run)).ok())));
        if spawned.is_err() {
            return self.disk_freed(None::<T>, land, tr("It could not start: nothing was changed."), cx);
        }
        cx.spawn(async move |this, cx| {
            let done = rx.await.ok().flatten();
            let _ = this.update(cx, |this, cx| this.disk_freed(done, land, tr("It stopped halfway: read the folder again to see where each file is."), cx));
        })
        .detach();
    }

    /// The disk free again, `done` landed, or the store taking hands again and `lost` said when the run gave nothing; a
    /// close that waited for it goes on.
    fn disk_freed<T>(&mut self, done: Option<T>, land: impl FnOnce(&mut Studio, T, &mut Context<Studio>), lost: &str, cx: &mut Context<Self>) {
        let gesture = self.disk_busy.take().unwrap_or_default();
        FLYING.with(|f| f.borrow_mut().take());
        match done {
            Some(done) => land(self, done, cx),
            None => {
                self.store.abandoned();
                self.told_in(&gesture, lost.to_string(), None);
            }
        }
        for then in std::mem::take(&mut self.after_disk) {
            self.after_disk(then, cx);
        }
        crate::app::quitting::close_goes_on(cx);
        cx.notify();
    }
}
