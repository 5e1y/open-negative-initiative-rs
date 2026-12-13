//! The load bar under the card: what loads, its count on the glass and its progress, the export's Stop beside it; a
//! load nothing counts is drawn as hope, never an empty bar: a climb, a leap near its end, a hold until it lands.

use crate::ds::theme::{self, c, px};
use crate::ds::{self, Told};
use crate::studio::Studio;
use gpui::{Context, Div, div, prelude::*};
use oni_i18n::tr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// An opening shorter than this shows no bar: a decode kept on disk or in memory lands within it.
const HOPE_AFTER: Duration = Duration::from_millis(120);
/// How long a bar shown stays full once its photo has landed, so it is seen to end.
const FILLED: Duration = Duration::from_millis(250);
/// How long the bar climbs before it leaps toward its end, in seconds.
const CLIMB: f64 = 0.3;
/// An Auto White Balance run quicker than this shows no bar.
pub const BALANCE_AFTER: Duration = Duration::from_millis(300);
/// How often the bar is looked at again while its hope climbs, a full bar waits to leave or a run counts.
const PULSE: Duration = Duration::from_millis(50);
/// The bar's own tween, forgotten as a new job starts so it rises from its own share, never back from the last's.
const TWEEN: &str = "load-bar";

/// A load no one can count drawn as hope: from an eighth it climbs past half in `CLIMB`, then leaps to between 90 and
/// 99 % (`seed` picks where) and holds there until the work lands.
pub fn hoped(elapsed: Duration, seed: u64) -> f32 {
    let t = (elapsed.as_secs_f64() / CLIMB).min(1.0);
    if t < 1.0 { (0.125 + 0.425 * (1.0 - (1.0 - t) * (1.0 - t))) as f32 } else { 0.9 + 0.09 * (seed % 1000) as f32 / 999.0 }
}

/// The opening's bar after it has lasted `opening`, `landed` that long ago once its picture is in: none for an opening
/// quicker than `HOPE_AFTER`, hope while it lasts, full for `FILLED` once it has landed.
pub fn opening_hope(opening: Duration, landed: Option<Duration>, seed: u64) -> Option<f32> {
    match landed {
        _ if opening < HOPE_AFTER => None,
        None => Some(hoped(opening, seed)),
        Some(since) => (since < FILLED).then_some(1.0),
    }
}

/// A photo's own seed for its bar's hold: the same photo holds at the same place.
pub fn seeded(path: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    h.finish()
}

/// An Auto White Balance run: when it began, the photos it has read, of how many.
pub struct Run {
    started: Instant,
    pub read: Arc<AtomicUsize>,
    total: usize,
}

impl Run {
    pub fn new(total: usize) -> Run {
        Run { started: Instant::now(), read: Arc::default(), total }
    }
}

/// A folder's read the bar follows: its generation, when it began, and the rolls looked at of all, none known until
/// the survey of a folder of rolls ends.
pub struct Read {
    pub generation: u64,
    pub began: Instant,
    pub rolls: (usize, usize),
}

/// The read's line while it is the gallery's own and has lasted past `HOPE_AFTER`: hope until its rolls are known, then
/// their count.
fn reading_bar(read: Option<&Read>, generation: u64, now: Instant) -> Option<LoadBar> {
    let r = read.filter(|r| r.generation == generation && now.duration_since(r.began) >= HOPE_AFTER)?;
    let title = tr("Reading the library");
    Some(match r.rolls {
        (_, 0) => LoadBar::hoped(title, hoped(now.duration_since(r.began), r.generation)),
        (done, of) => LoadBar::counted(title, done, of),
    })
}

/// The opening the bar follows: its photo, when it was asked, and when its render landed.
struct Opening {
    path: String,
    asked: Instant,
    landed: Option<Instant>,
}

/// What the bar follows beside the studio's own state: the photo opening, the full resolution under way, the balance.
#[derive(Default)]
pub struct Loading {
    opening: Option<Opening>,
    full: Option<(String, Instant)>,
    pub balance: Option<Run>,
    pub reading: Option<Read>,
    /// The photos' marks reads under way, and when the first of them began.
    marks: Option<(usize, Instant)>,
    pulsing: bool,
    /// What the bar shows busy, read once a frame as the window is laid.
    busy: Option<Busy>,
}

impl Loading {
    /// A read of the photos' marks begun.
    pub fn marks_began(&mut self) {
        self.marks = Some(self.marks.map_or((1, Instant::now()), |(n, began)| (n + 1, began)));
    }

    /// A read of the photos' marks landed.
    pub fn marks_landed(&mut self) {
        self.marks = self.marks.filter(|(n, _)| *n > 1).map(|(n, began)| (n - 1, began));
    }
}

/// A line of the bar: what loads, and its count when the work has one.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadBar {
    pub title: String,
    pub progress: Option<(usize, usize)>,
    /// A load nothing counts, shown as `hoped` draws it.
    pub hope: Option<f32>,
}

impl LoadBar {
    fn counted(title: &str, done: usize, total: usize) -> LoadBar {
        LoadBar { title: title.into(), progress: Some((done, total)), hope: None }
    }

    fn busy(title: &str) -> LoadBar {
        LoadBar { title: title.into(), progress: None, hope: None }
    }

    fn hoped(title: &str, hope: f32) -> LoadBar {
        LoadBar { title: title.into(), progress: None, hope: Some(hope) }
    }

    /// The count on the glass, `3/38`; nothing when the work does not count.
    pub fn count(&self) -> String {
        self.progress.map(|(done, total)| format!("{done}/{total}")).unwrap_or_default()
    }

    /// The share done, below zero when the bar sweeps.
    pub fn fraction(&self) -> f32 {
        self.hope.unwrap_or_else(|| self.progress.map_or(-1.0, |(done, total)| done as f32 / total.max(1) as f32))
    }
}

/// The balance run's line once it has lasted past `BALANCE_AFTER`.
fn balance_bar(run: Option<&Run>, now: Instant) -> Option<LoadBar> {
    let r = run.filter(|r| now.duration_since(r.started) >= BALANCE_AFTER)?;
    let read = r.read.load(Ordering::Relaxed).min(r.total);
    Some(if r.total == 0 { LoadBar::busy(tr("Auto white balance")) } else { LoadBar::counted(tr("Auto white balance"), read, r.total) })
}

impl Studio {
    /// The opening and the full resolution followed as the canvas shows them, and the bar looked at again while it moves.
    pub fn lay_load_bar(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let open = self.editing.then(|| self.path().to_string()).filter(|p| !p.is_empty());
        let shown = self.canvas.read(cx).shown.as_ref().map(|l| l.path.clone());
        let l = &mut self.loading;
        match (&open, l.opening.as_mut()) {
            (None, _) => l.opening = None,
            (Some(p), Some(o)) if o.path == *p => {
                if o.landed.is_none() && shown.as_ref() == Some(p) {
                    o.landed = Some(now);
                }
            }
            (Some(p), _) => l.opening = Some(Opening { path: p.clone(), asked: now, landed: (shown.as_ref() == Some(p)).then_some(now) }),
        }
        let enlarged = open.clone().filter(|p| shown.as_ref() == Some(p) && self.zoom_reach(cx).0);
        self.loading.full = match (enlarged, self.loading.full.take()) {
            (Some(p), Some((q, began))) if p == q => Some((q, began)),
            (Some(p), _) => Some((p, now)),
            (None, _) => None,
        };
        // A new job's bar rises from its own share.
        let busy = self.busy(now, &self.gallery.frame);
        if busy.as_ref().is_some_and(|b| self.loading.busy.as_ref().is_none_or(|last| last.job != b.job)) {
            crate::ds::motion::forget(TWEEN);
        }
        self.loading.busy = busy;
        if self.loading.pulsing || !self.load_moves(now) {
            return;
        }
        self.loading.pulsing = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PULSE).await;
                let on = this.update(cx, |s, cx| {
                    cx.notify();
                    s.loading.pulsing = s.load_moves(Instant::now());
                    s.loading.pulsing
                });
                if !on.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Whether the bar changes on its own soon: a hope climbing or waiting to show, a full bar waiting to leave, a run.
    fn load_moves(&self, now: Instant) -> bool {
        let climbing = |since: Instant| now.duration_since(since).as_secs_f64() < CLIMB;
        let l = &self.loading;
        let opening = l.opening.as_ref().is_some_and(|o| o.landed.map_or(climbing(o.asked), |at| now.duration_since(at) < FILLED));
        let reading = l.reading.as_ref().is_some_and(|r| climbing(r.began)) || l.marks.is_some_and(|(_, began)| climbing(began));
        opening || reading || l.full.as_ref().is_some_and(|(_, began)| climbing(*began)) || l.balance.is_some()
    }

    /// What the bar shows loading, in every mode but export: a gesture on the disk, a long balance run, the thumbnails,
    /// the folder's read, the photo opening, then its full resolution.
    pub fn load_bar(&self, now: Instant, listing: &crate::gallery::listing::Listing) -> Option<LoadBar> {
        if let Some(gesture) = &self.disk_busy {
            return Some(LoadBar::busy(gesture));
        }
        if let Some(bar) = balance_bar(self.loading.balance.as_ref(), now) {
            return Some(bar);
        }
        if !self.editing {
            let shown = &listing.shown;
            let drawn = shown.iter().filter(|&&i| self.paths.get(i).is_some_and(|p| self.gallery.tiles.made(p))).count();
            if drawn < shown.len() {
                return Some(LoadBar::counted(tr("Creating thumbnails"), drawn, shown.len()));
            }
        }
        if let Some(bar) = reading_bar(self.loading.reading.as_ref(), self.gallery.reading, now) {
            return Some(bar);
        }
        if let Some((_, began)) = self.loading.marks.filter(|(_, began)| now.duration_since(*began) >= HOPE_AFTER) {
            return Some(LoadBar::hoped(tr("Reading the library"), hoped(now.duration_since(began), 0)));
        }
        if let Some((done, total)) = self.together_loading() {
            return Some(LoadBar::counted(tr("Opening the frames together"), done, total));
        }
        let failed = |p: &str| self.converting.failure.as_ref().is_some_and(|f| f.path == p);
        if let Some(o) = self.loading.opening.as_ref().filter(|o| !failed(&o.path)) {
            let hope = opening_hope(now.duration_since(o.asked), o.landed.map(|at| now.duration_since(at)), seeded(&o.path));
            if let Some(hope) = hope {
                return Some(LoadBar::hoped(tr("Loading the photo"), hope));
            }
        }
        let full = self.loading.full.as_ref().filter(|(p, _)| !failed(p));
        full.map(|(p, began)| LoadBar::hoped(tr("Loading full resolution"), hoped(now.duration_since(*began), seeded(p))))
    }

    /// What the bar shows busy: its words, its count, its share done and the job it follows, the load first, then the
    /// export under way, then the gallery's settings brought up to date; none while nothing runs.
    fn busy(&self, now: Instant, listing: &crate::gallery::listing::Listing) -> Option<Busy> {
        if let Some(bar) = self.load_bar(now, listing) {
            let job = format!("{}:{}", bar.title, self.loading.opening.as_ref().map_or(0, |o| seeded(&o.path)));
            return Some(Busy { count: bar.count(), fraction: bar.fraction(), title: bar.title, job });
        }
        if let Some(stop) = self.export.running.as_ref() {
            let (done, total) = self.export.written;
            let title = if stop.load(Ordering::Relaxed) { tr("Stopping after this photo…") } else { tr("Exporting…") };
            let count = if total > 0 { oni_i18n::tr!("{done} of {total}", done = done, total = total) } else { String::new() };
            return Some(Busy { title: title.into(), count, fraction: if total > 0 { done as f32 / total as f32 } else { -1.0 }, job: EXPORT.into() });
        }
        let (done, total) = self.migrating.line.filter(|_| !self.editing)?;
        let title = oni_i18n::tr!("Bringing settings up to date: {done} of {total} folders", done = done, total = total);
        Some(Busy { title, count: String::new(), fraction: if total > 0 { done as f32 / total as f32 } else { -1.0 }, job: "migrating".into() })
    }

    /// The bar's busy line, as the window's frame read it, Stop beside it while the export runs; none while nothing runs.
    pub fn busy_line(&self, cx: &Context<Self>) -> Option<Div> {
        let b = self.loading.busy.as_ref()?;
        let words = div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap();
        let words = words.text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(b.title.clone());
        let busy = div().flex_1().min_w_0().flex().items_center().gap(px(theme::SPACE_SM)).child(words);
        let busy = busy.when(!b.count.is_empty(), |d| d.child(ds::readout(b.count.clone()).flex_none()));
        let busy = busy.child(div().flex_1().min_w(px(theme::SPACE_LG)).child(ds::progress_of(TWEEN, b.fraction)));
        let stop = self.export.running.clone().filter(|_| b.job == EXPORT).map(|stop| {
            let stopping = stop.load(Ordering::Relaxed);
            let key = ds::mini("load-stop", None, Some(tr("Stop").into()), !stopping).told(tr("Stop after the photo being written"));
            key.when(!stopping, |k| k.on_click(cx.listener(move |_this, _e, _w, cx| {
                stop.store(true, Ordering::Relaxed);
                cx.notify();
            })))
        });
        Some(busy.children(stop))
    }

    /// What the scripts read of the bar: its words, count and share done.
    pub fn load_state(&self) -> Option<(String, String, f32)> {
        self.busy(Instant::now(), &self.listing()).map(|b| (b.title, b.count, b.fraction))
    }
}

/// The export's job, the one Stop acts on.
const EXPORT: &str = "export";

/// What the bar shows busy.
struct Busy {
    title: String,
    count: String,
    fraction: f32,
    job: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_uncounted_load_climbs_leaps_near_its_end_and_holds_there() {
        let at = |ms: u64, seed: u64| hoped(Duration::from_millis(ms), seed);
        assert!(at(0, 7) > 0.1, "never an empty bar");
        let climb: Vec<f32> = (0..=300).step_by(20).map(|ms| at(ms, 7)).collect();
        assert!(climb.windows(2).all(|w| w[1] >= w[0]), "it climbs: {climb:?}");
        for seed in [0, 1, 499, 998, 999, 123_456_789] {
            let held = at(5000, seed);
            assert!((0.9..=0.99).contains(&held), "held at {held} for seed {seed}");
            assert_eq!(at(400, seed), held, "and holds there until the work lands");
        }
        // Twin: a bar that ran on to its end would read whole before the work landed.
        assert!(at(60_000, 999) < 1.0);
        assert_ne!(at(5000, 0), at(5000, 999), "photos hold at their own places");
    }

    #[test]
    fn the_opening_s_bar_shows_past_a_quick_decode_and_fills_as_it_ends() {
        let ms = Duration::from_millis;
        assert_eq!(opening_hope(ms(60), None, 3), None, "a decode kept lands before any bar");
        assert_eq!(opening_hope(ms(80), Some(ms(10)), 3), None, "and shows none once landed");
        assert!(opening_hope(ms(200), None, 3).is_some_and(|h| h > 0.1 && h < 1.0), "a cold decode shows hope");
        assert_eq!(opening_hope(ms(500), Some(ms(100)), 3), Some(1.0), "full as it lands");
        assert_eq!(opening_hope(ms(500), Some(ms(400)), 3), None, "twin: then gone");
    }

    #[test]
    fn a_balance_run_counts_in_the_status_bar_once_it_outlasts_its_delay() {
        let run = Run::new(4);
        run.read.store(1, Ordering::Relaxed);
        let late = balance_bar(Some(&run), run.started + BALANCE_AFTER + Duration::from_millis(1)).expect("a long run shows");
        assert_eq!((late.count(), late.fraction()), ("1/4".to_string(), 0.25));
        // Twin: a run quicker than its delay shows nothing, nor does no run.
        assert!(balance_bar(Some(&run), run.started + BALANCE_AFTER - Duration::from_millis(1)).is_none());
        assert!(balance_bar(None, run.started + Duration::from_secs(5)).is_none());
    }

    #[test]
    fn a_folder_s_read_counts_its_rolls_once_it_outlasts_a_quick_one() {
        let began = Instant::now();
        let read = Read { generation: 4, began, rolls: (3, 12) };
        let late = reading_bar(Some(&read), 4, began + HOPE_AFTER).expect("a long read shows");
        assert_eq!((late.title.as_str(), late.count(), late.fraction()), ("Reading the library", "3/12".to_string(), 0.25));
        let surveying = Read { rolls: (0, 0), ..read };
        assert!(reading_bar(Some(&surveying), 4, began + HOPE_AFTER).is_some_and(|b| b.count().is_empty() && b.fraction() > 0.1), "hope while surveyed");
        // Twins: a read quicker than a glance, or one a newer read left, shows nothing.
        assert!(reading_bar(Some(&surveying), 4, began + HOPE_AFTER - Duration::from_millis(1)).is_none());
        assert!(reading_bar(Some(&surveying), 5, began + HOPE_AFTER).is_none());
    }

    #[test]
    fn a_counted_load_reads_its_count_and_fraction_and_a_busy_one_sweeps() {
        let counted = LoadBar::counted("Creating thumbnails", 3, 12);
        assert_eq!((counted.count(), counted.fraction()), ("3/12".to_string(), 0.25));
        let busy = LoadBar::busy("Writing…");
        assert_eq!((busy.count(), busy.fraction()), (String::new(), -1.0), "a load no one counts sweeps");
        assert_eq!(LoadBar::counted("x", 0, 0).fraction(), 0.0, "twin: an empty count reads none done, never a sweep");
        assert_eq!(LoadBar::hoped("x", 0.4).fraction(), 0.4);
    }
}
