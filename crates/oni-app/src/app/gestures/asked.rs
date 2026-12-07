//! The index asked off this thread: its keeper answers, or a volume's line reads a gesture's photos again, and the answer
//! is laid here once it comes, in the order the keeper gave them; a check's pump waits for every answer asked.

use super::*;
use std::sync::atomic::{AtomicIsize, Ordering};

/// The answers asked and not laid yet; this thread alone counts them, so the count never passes below none.
static ASKED: AtomicIsize = AtomicIsize::new(0);

/// Whether an answer of the index asked by this thread is still to be laid.
pub(super) fn awaited() -> bool {
    ASKED.load(Ordering::SeqCst) > 0
}

fn asked(n: usize) {
    ASKED.fetch_add(isize::try_from(n).unwrap_or(isize::MAX), Ordering::SeqCst);
}

fn answered() {
    ASKED.fetch_sub(1, Ordering::SeqCst);
}

impl Ctl {
    /// `ask` run on the index's keeper after what was handed before it, then `land` laid here with its answer; none
    /// lands where the index cannot be opened.
    pub(in crate::app) fn ask_index<T: Send + 'static>(
        &self,
        ask: impl FnOnce(&LibraryIndex) -> T + Send + 'static,
        land: impl FnOnce(&Rc<Ctl>, T) + Send + 'static,
    ) {
        self.ask_keeper(move |index| index.map(ask), move |c, answer| {
            if let Some(answer) = answer {
                land(c, answer);
            }
        });
    }

    /// `ask_index`, asked and landed with `None` where the index cannot be opened, so a gesture can say so.
    pub(in crate::app) fn ask_keeper<T: Send + 'static>(
        &self,
        ask: impl FnOnce(Option<&LibraryIndex>) -> T + Send + 'static,
        land: impl FnOnce(&Rc<Ctl>, T) + Send + 'static,
    ) {
        asked(1);
        self.state.borrow().rereads.keeper().post(move |index| {
            let answer = ask(index);
            busy::hand(Box::new(move |c| {
                land(c, answer);
                answered();
            }));
        });
    }

    /// `write` handed to the index's keeper, run after what was handed before it; returns at once.
    pub(in crate::app) fn index_write(&self, write: impl FnOnce(&LibraryIndex) + Send + 'static) {
        self.state.borrow().rereads.keeper().post(move |index| {
            if let Some(index) = index {
                write(index);
            }
        });
    }

    /// Rows whose sidecar a gesture wrote read again on their volumes' lines and laid by the keeper; the gallery is then
    /// laid here from the index, a volume at a time, so a photo marked or restored leaves or joins it.
    pub(in crate::app) fn reread(self: &Rc<Self>, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let (rereads, opened) = {
            let s = self.state.borrow();
            (s.rereads.clone(), s.shown().map(str::to_owned))
        };
        let parts = rereads.post(paths, opened, |part, reread| {
            busy::hand(Box::new(move |c| {
                c.reread_landed(&part, reread);
                answered();
            }));
        });
        asked(parts);
    }
}
