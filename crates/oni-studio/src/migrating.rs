//! The sweep of sidecars seen from the window, as the app's: the new format said once where the support folder held
//! something, a line while the sweep runs, and at its end one sheet of the files it left as they were.

use crate::ds;
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, FontWeight, MouseButton, div, prelude::*, px};
use oni_engine::migration::{self, Place, Sweep, ledger::Why};
use oni_i18n::{tr, trn};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// How often the line follows the sweep.
const WATCH: Duration = Duration::from_millis(250);

/// The sheet shown, the sweep under way, and its folders done and to do while it runs.
#[derive(Default)]
pub struct Migrating {
    pub sheet: Option<Said>,
    sweep: Option<Sweep>,
    pub line: Option<(usize, usize)>,
}

/// What the sheet says: the sidecars' new format, or the files a sweep left, its title and one line a reason.
pub enum Said {
    Upgraded,
    Left(String, Vec<String>),
}

impl Migrating {
    /// The sweep under way handed over, as the app quits.
    pub fn take_sweep(&mut self) -> Option<Sweep> {
        self.sweep.take()
    }
}

impl Studio {
    /// The launch's part: the new format said where it is owed, then the sweep started when one is.
    pub fn migrate(&mut self, tell: bool, cx: &mut Context<Self>) {
        if tell {
            self.migrating.sheet = Some(Said::Upgraded);
            migration::told(&self.support);
        }
        if self.migrating.sweep.is_some() {
            return;
        }
        let place = Place { support: self.support.clone(), caches: oni_engine::system::caches(), computer: oni_library::navigator::Computer::system() };
        let Some(sweep) = migration::start(place) else { return };
        self.migrating.sweep = Some(sweep);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(WATCH).await;
                if !this.update(cx, |s, cx| s.follow_migration(cx)).unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// The line while the sweep runs; at its end the line goes and the files left are said. Whether it still runs.
    fn follow_migration(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(sweep) = self.migrating.sweep.as_ref() else { return false };
        let (done, total) = (sweep.progress.done.load(Ordering::Relaxed), sweep.progress.total.load(Ordering::Relaxed));
        let running = sweep.running();
        self.migrating.line = running.then_some((done, total.max(done)));
        if !running {
            self.migrating.sweep = None;
            self.tell_left();
        }
        cx.notify();
        running
    }

    /// The files a sweep left and has not said yet, said once by their reasons, never over the new format's sheet.
    fn tell_left(&mut self) {
        if self.migrating.sheet.is_some() {
            return;
        }
        let Some(ledger) = migration::ledger::read(&self.support) else { return };
        let mut counts: BTreeMap<Why, u64> = BTreeMap::new();
        ledger.left.values().filter(|l| !l.said).for_each(|l| *counts.entry(l.why).or_default() += 1);
        let total: u64 = counts.values().sum();
        if total == 0 {
            return;
        }
        let title = trn("{n} photo keeps its earlier settings file", "{n} photos keep their earlier settings file", total);
        self.migrating.sheet = Some(Said::Left(title.to_string(), counts.iter().map(|(why, n)| said(*why, *n)).collect()));
        if let Err(e) = migration::ledger::update(&self.support, |l| l.left.values_mut().for_each(|left| left.said = true)) {
            oni_engine::timing::line(&format!("migration: the ledger could not be written ({e})"));
        }
    }

    /// The sheet put away; the files a sweep left are said after it.
    pub fn migration_read(&mut self, cx: &mut Context<Self>) {
        self.migrating.sheet = None;
        self.tell_left();
        cx.notify();
    }

    /// The sheet over the window while it says something.
    pub fn migration_sheet(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let (title, lines) = match self.migrating.sheet.as_ref()? {
            Said::Upgraded => (tr("Your Edits, Brought Up to Date").to_string(), upgraded()),
            Said::Left(title, lines) => (title.clone(), lines.clone()),
        };
        let head = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).child(title);
        let lines = lines.into_iter().map(|l| div().flex().gap(px(theme::SPACE_SM)).child(ds::note("•", false)).child(div().flex_1().child(ds::note(l, false))));
        let commit = ds::cap("migration-commit", None, tr("GOT IT"), theme::ACCENT, true).on_click(cx.listener(|s, _e, _w, cx| s.migration_read(cx)));
        let foot = div().flex().justify_end().pt(px(theme::SPACE_SM)).child(commit);
        let card = ds::sheet().id("migration-card").w(px(theme::NOTICE_WIDTH)).on_mouse_down(MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        let card = card.child(head).child(div().flex().flex_col().gap(px(theme::SPACE_SM)).children(lines)).child(foot);
        Some(ds::veil("migration-veil", card).into_any_element())
    }

    /// What the window reads of the migration: the sheet's kind and the sweep's line.
    pub fn migration_state(&self) -> serde_json::Value {
        let sheet = self.migrating.sheet.as_ref().map(|s| match s {
            Said::Upgraded => "upgraded".to_string(),
            Said::Left(title, _) => title.clone(),
        });
        serde_json::json!({ "sheet": sheet, "line": self.migrating.line })
    }
}

/// The new format's four lines: what moves, what never does, the way back, and a disk away.
fn upgraded() -> Vec<String> {
    [
        tr("ONI now keeps each photo's settings in a new format. It is converting the ones you have, in the background: you can keep working."),
        tr("Your photos are never touched, only the small settings file beside each one."),
        tr("There is no way back: an older version of ONI opens these photos read-only and changes nothing."),
        tr("A disk that is not connected is converted the next time ONI sees it."),
    ]
    .map(str::to_string)
    .to_vec()
}

/// One reason the sheet gives, with its count: each true of every file it counts.
fn said(why: Why, n: u64) -> String {
    match why {
        Why::Unwritable => trn(
            "{n} on a disk that refused the new file: read-only, full or locked. It shows its edits, and a change to it is refused until the disk takes it.",
            "{n} on a disk that refused the new file: read-only, full or locked. They show their edits, and a change to them is refused until the disk takes it.",
            n,
        ),
        Why::Unreadable => trn(
            "{n} whose settings file, or its folder's Prepare the Roll file, cannot be read. It is left exactly as it is.",
            "{n} whose settings file, or their folder's Prepare the Roll file, cannot be read. They are left exactly as they are.",
            n,
        ),
        Why::Away => trn("{n} whose original is not downloaded. It is converted once ONI opens it.", "{n} whose original is not downloaded. They are converted once ONI opens them.", n),
        Why::Original => trn(
            "{n} whose original could not be read to place its dust strokes or name its camera. It opens read-only.",
            "{n} whose original could not be read to place their dust strokes or name their camera. They open read-only.",
            n,
        ),
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reason_says_only_what_its_files_do() {
        // A read writes nothing: a file on a disk that refused the new one opens with its edits.
        let refused = said(Why::Unwritable, 2);
        assert!(!refused.contains("open read-only") && refused.contains("refused until the disk takes it"), "{refused}");
        // Twin: a file held back for its original opens read-only, and says so.
        assert!(said(Why::Original, 2).contains("open read-only"));
    }
}
