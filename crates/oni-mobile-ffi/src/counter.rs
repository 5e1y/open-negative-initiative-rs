//! How far a long step has gone: the frames Prepare measured or an export landed, counted as they are done, and the
//! stage each has reached.

use crate::Picture;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Where the frame a step waits on stands; an export says it, Prepare never does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, uniffi::Enum)]
pub enum Stage {
    Waiting,
    Decoding,
    Demosaicing,
    Rendering,
    Encoding,
    Writing,
}

impl From<oni_engine::export::batch::Stage> for Stage {
    fn from(stage: oni_engine::export::batch::Stage) -> Stage {
        use oni_engine::export::batch::Stage as Engine;
        match stage {
            Engine::Decoding => Stage::Decoding,
            Engine::Demosaicing => Stage::Demosaicing,
            Engine::Rendering => Stage::Rendering,
            Engine::Encoding => Stage::Encoding,
            Engine::Writing => Stage::Writing,
        }
    }
}

/// How far a long step has gone: `done` frames of `total` are written, and the earliest frame in flight is at `stage`. A
/// step running is `begun` once its first frame is being read: before, it reads what the whole roll needs first.
#[derive(uniffi::Record)]
pub struct Progress {
    pub done: u32,
    pub total: u32,
    pub running: bool,
    pub begun: bool,
    pub stage: Stage,
    /// The photo, by its roll index, whose `stage` is told: an export's earliest frame in flight; none for Prepare.
    pub at: Option<u32>,
}

/// What the engine does to the photos a hand waits on, as it does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Act {
    /// The disk asked, nothing heard from it yet: one asleep, or far away.
    Waiting,
    Reading,
    /// The film's bare base looked for, which its black stands on.
    Black,
    Measuring,
    Converting,
    Writing,
}

/// The engine at work under a hand that waits: its `act`, and where that takes several photos, `done` of `total`, with
/// those of the roll still under it; where it reads one photo, the `share` of its file come from the disk.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Doing {
    pub act: Act,
    pub done: u32,
    pub total: u32,
    pub under: Vec<u32>,
    pub share: Option<f32>,
}

/// A frame Prepare has measured: its photo, its negative as the measure read it, and whether it voted for the roll.
#[derive(uniffi::Record, Clone)]
pub struct Measured {
    pub photo: u32,
    pub negative: Option<Picture>,
    pub voted: bool,
}

/// The longest side of a measured frame's picture: a film strip's frame and the hero shown while the next is read.
const MEASURED_SIDE: usize = 480;

/// A linear light, held to 0…1, as the sRGB screen's 8-bit code.
pub(crate) fn srgb_code(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let e = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (e * 255.0).round() as u8
}

/// A measure's tile, linear and premultiplied, as the sRGB screen shows it, reduced by whole blocks to `MEASURED_SIDE`.
pub(crate) fn shown(tile: &oni_measure::tiles::Picture) -> Option<Picture> {
    let (w, h) = (tile.width, tile.height);
    if w == 0 || h == 0 || tile.pixels.len() != w * h {
        return None;
    }
    let k = w.max(h).div_ceil(MEASURED_SIDE).max(1);
    let (sw, sh) = (w / k, h / k);
    let mut rgba = Vec::with_capacity(sw * sh * 4);
    for y in 0..sh {
        for x in 0..sw {
            let mut sum = [0.0f32; 4];
            for dy in 0..k {
                for dx in 0..k {
                    let p = tile.pixels[(y * k + dy) * w + x * k + dx];
                    sum.iter_mut().zip(p).for_each(|(s, v)| *s += v);
                }
            }
            let n = (k * k) as f32;
            let a = sum[3] / n;
            let un = |c: f32| if a > 0.0 { c / n / a } else { 0.0 };
            rgba.extend([srgb_code(un(sum[0])), srgb_code(un(sum[1])), srgb_code(un(sum[2])), 255]);
        }
    }
    Some(Picture::of((rgba, sw, sh)))
}

#[derive(Default)]
pub(crate) struct Counter {
    /// Prepare's frames in the order they were measured.
    pub(crate) measured: Mutex<Vec<Measured>>,
    pub(crate) done: AtomicU32,
    pub(crate) total: AtomicU32,
    pub(crate) running: AtomicBool,
    /// Held while a step looks at `exporting` and `preparing` and takes its own, so two never start at once.
    pub(crate) taking: Mutex<()>,
    /// An export runs, whose frames this counter counts.
    pub(crate) exporting: AtomicBool,
    /// A Prepare runs, measuring the roll without holding the state.
    pub(crate) preparing: AtomicBool,
    /// The step's first frame is being read.
    begun: AtomicBool,
    pub(crate) stop: AtomicBool,
    /// Prepare ends its reading at the next frame and writes the roll from the frames read.
    pub(crate) commit: AtomicBool,
    /// The furthest stage each frame of the step has reached, and since when.
    stages: Mutex<Vec<Frame>>,
    /// An export's frames in the order they landed, each its photo's roll index.
    pub(crate) exported: Mutex<Vec<u32>>,
    /// Each frame's photo, by its roll index, where the step names them.
    pub(crate) photos: Mutex<Vec<u32>>,
    /// Seconds spent in decoding, its demosaic included, rendering, encoding and writing, summed over the frames.
    pub(crate) spent: Mutex<[f64; 4]>,
    /// The work told, and which `Acting` tells it.
    doing: Mutex<(u64, Option<Doing>)>,
}

/// One piece of work's word on what it does, silent once dropped; a newer one takes the word from it.
pub(crate) struct Acting<'a>(&'a Counter, u64);

impl Acting<'_> {
    fn tell(&self, tell: impl FnOnce(&mut Option<Doing>)) {
        let mut doing = self.0.doing();
        if doing.0 == self.1 {
            tell(&mut doing.1);
        }
    }

    pub(crate) fn at(&self, act: Act) {
        self.over(act, 0, Vec::new());
    }

    /// `act` on `total` photos, `under` those the screen can point at.
    pub(crate) fn over(&self, act: Act, total: usize, under: Vec<u32>) {
        self.tell(|d| *d = Some(Doing { act, done: 0, total: total as u32, under, share: None }));
    }

    /// One more photo done, the roll's `photo` where it is one of those `under` the work.
    pub(crate) fn one(&self, photo: Option<u32>) {
        self.tell(|d| {
            if let Some(d) = d {
                d.done += 1;
                d.under.retain(|p| Some(*p) != photo);
            }
        });
    }
}

impl Drop for Acting<'_> {
    fn drop(&mut self) {
        self.tell(|d| *d = None);
    }
}

/// A frame of a step: the furthest stage it has reached, since when, and whether it has landed.
#[derive(Clone, Copy)]
struct Frame {
    pub(crate) stage: Stage,
    pub(crate) since: Option<std::time::Instant>,
    pub(crate) landed: bool,
}

impl Counter {
    fn doing(&self) -> std::sync::MutexGuard<'_, (u64, Option<Doing>)> {
        self.doing.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The word taken for a piece of work that begins with `act`.
    pub(crate) fn acting(&self, act: Act) -> Acting<'_> {
        let acting = {
            let mut doing = self.doing();
            doing.0 += 1;
            Acting(self, doing.0)
        };
        acting.at(act);
        acting
    }

    /// The work told, with the `share` of the photo waited for come from the disk: reading it says so even where no work
    /// took the word, as the screen's own decode, and once it has all come, what is left is its conversion.
    pub(crate) fn told(&self, share: Option<f32>) -> Option<Doing> {
        let told = self.doing().1.clone();
        let Some(share) = share.filter(|_| told.as_ref().is_none_or(|d| d.act == Act::Reading && d.total == 0)) else { return told };
        let come = share >= 1.0;
        Some(Doing { act: if come { Act::Converting } else { Act::Reading }, done: 0, total: 0, under: Vec::new(), share: (!come).then_some(share) })
    }

    pub(crate) fn begin(&self, total: usize) {
        self.begin_on(total, Vec::new());
    }

    /// A step over `total` frames, frame `i` being photo `photos[i]` of the roll where given.
    pub(crate) fn begin_on(&self, total: usize, photos: Vec<u32>) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total as u32, Ordering::Relaxed);
        self.stop.store(false, Ordering::Relaxed);
        self.commit.store(false, Ordering::Relaxed);
        *self.stages.lock().unwrap_or_else(|e| e.into_inner()) = vec![Frame { stage: Stage::Waiting, since: None, landed: false }; total];
        self.exported.lock().unwrap_or_else(|e| e.into_inner()).clear();
        *self.photos.lock().unwrap_or_else(|e| e.into_inner()) = photos;
        *self.spent.lock().unwrap_or_else(|e| e.into_inner()) = [0.0; 4];
        self.measured.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.begun.store(false, Ordering::Relaxed);
        self.running.store(true, Ordering::Relaxed);
    }

    /// A frame of the step is being read.
    pub(crate) fn reading(&self) {
        self.begun.store(true, Ordering::Relaxed);
    }

    /// Frame `frame` has entered `stage`; frames overlap, so a stage never goes back.
    pub(crate) fn reached(&self, frame: usize, stage: Stage) {
        self.reading();
        if let Some(at) = self.stages.lock().unwrap_or_else(|e| e.into_inner()).get_mut(frame) {
            self.close(at);
            (at.stage, at.since) = (at.stage.max(stage), Some(std::time::Instant::now()));
        }
    }

    /// Frame `frame` is on disk: its last stage's time is counted, and its photo told in the order frames land.
    pub(crate) fn landed(&self, frame: usize) {
        if let Some(at) = self.stages.lock().unwrap_or_else(|e| e.into_inner()).get_mut(frame) {
            self.close(at);
            at.landed = true;
        }
        if let Some(photo) = self.photos.lock().unwrap_or_else(|e| e.into_inner()).get(frame) {
            self.exported.lock().unwrap_or_else(|e| e.into_inner()).push(*photo);
        }
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    /// The photos landed from the `since`-th on.
    pub(crate) fn landed_since(&self, since: u32) -> Vec<u32> {
        self.exported.lock().unwrap_or_else(|e| e.into_inner()).iter().skip(since as usize).copied().collect()
    }

    fn close(&self, at: &mut Frame) {
        let slot = match at.stage {
            Stage::Waiting => None,
            Stage::Decoding | Stage::Demosaicing => Some(0),
            Stage::Rendering => Some(1),
            Stage::Encoding => Some(2),
            Stage::Writing => Some(3),
        };
        if let (Some(i), Some(since)) = (slot, at.since.take()) {
            self.spent.lock().unwrap_or_else(|e| e.into_inner())[i] += since.elapsed().as_secs_f64();
        }
    }

    pub(crate) fn spent(&self) -> Vec<f64> {
        self.spent.lock().unwrap_or_else(|e| e.into_inner()).to_vec()
    }

    /// Frames overlap and land out of order: the stage told is the earliest frame's that has begun and not landed, else
    /// the earliest waiting one's.
    pub(crate) fn read(&self) -> Progress {
        let done = self.done.load(Ordering::Relaxed);
        let (frame, stage) = {
            let stages = self.stages.lock().unwrap_or_else(|e| e.into_inner());
            let open = || stages.iter().enumerate().filter(|(_, f)| !f.landed);
            let earliest = open().find(|(_, f)| f.stage != Stage::Waiting).or_else(|| open().next());
            earliest.map_or((None, Stage::Waiting), |(i, f)| (Some(i), f.stage))
        };
        let at = frame.and_then(|i| self.photos.lock().unwrap_or_else(|e| e.into_inner()).get(i).copied());
        let running = self.running.load(Ordering::Relaxed);
        Progress { done, total: self.total.load(Ordering::Relaxed), running, begun: running && self.begun.load(Ordering::Relaxed), stage, at }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_begun_from_its_first_frame_read_to_its_end() {
        let counter = Counter::default();
        counter.begin(3);
        assert!(counter.read().running && !counter.read().begun, "a roll's setup is no frame");
        counter.reading();
        assert!(counter.read().begun);
        counter.running.store(false, Ordering::Relaxed);
        assert!(!counter.read().begun, "an ended step is begun no more");
        // Twin: the next step starts unbegun, never on the last one's state.
        counter.begin(2);
        assert!(!counter.read().begun);
        counter.reached(0, Stage::Decoding);
        assert!(counter.read().begun, "an export's frame reaching a stage is read");
    }

    /// Two opens overlap as a hand goes on to the next photo: the first one's end never silences the second.
    #[test]
    fn the_latest_work_alone_says_what_is_done_until_it_ends() {
        let counter = Counter::default();
        assert_eq!(counter.told(None), None);
        let first = counter.acting(Act::Reading);
        let second = counter.acting(Act::Reading);
        second.over(Act::Black, 2, vec![4, 9]);
        first.at(Act::Converting);
        drop(first);
        let black = |done, under| Some(Doing { act: Act::Black, done, total: 2, under, share: None });
        assert_eq!(counter.told(None), black(0, vec![4, 9]));
        second.one(Some(9));
        assert_eq!(counter.told(None), black(1, vec![4]));
        // Twin: the work that holds the word silences it as it ends.
        drop(second);
        assert_eq!(counter.told(None), None);
    }

    #[test]
    fn a_photo_read_from_a_slow_disk_tells_how_much_of_it_has_come() {
        let counter = Counter::default();
        let read = |share| counter.told(share).map(|d| (d.act, d.share));
        assert_eq!(read(Some(0.25)), Some((Act::Reading, Some(0.25))), "the screen's own decode takes no word");
        let work = counter.acting(Act::Reading);
        assert_eq!((read(None), read(Some(0.5))), (Some((Act::Reading, None)), Some((Act::Reading, Some(0.5)))));
        assert_eq!(read(Some(1.0)), Some((Act::Converting, None)));
        // Twin: work over several photos keeps its own count.
        work.over(Act::Reading, 36, Vec::new());
        assert_eq!((read(Some(0.5)), counter.told(Some(0.5)).map(|d| d.total)), (Some((Act::Reading, None)), Some(36)));
    }

    #[test]
    fn an_export_tells_its_photos_as_they_land_and_its_earliest_frame_in_flight() {
        let counter = Counter::default();
        // Three frames, photos 4, 7 and 9 of the roll; frames 1 and 2 run ahead of frame 0.
        counter.begin_on(3, vec![4, 7, 9]);
        assert_eq!((counter.read().at, counter.read().stage), (Some(4), Stage::Waiting));
        counter.reached(1, Stage::Rendering);
        counter.reached(2, Stage::Writing);
        assert_eq!((counter.read().at, counter.read().stage), (Some(7), Stage::Rendering), "the earliest begun frame");
        counter.landed(2);
        counter.reached(0, Stage::Decoding);
        assert_eq!((counter.read().at, counter.read().stage), (Some(4), Stage::Decoding));
        counter.landed(1);
        assert_eq!(counter.read().done, 2);
        let shared = counter.landed_since(0);
        assert_eq!(shared, vec![9, 7], "in the order they landed");
        assert_eq!(counter.landed_since(1), vec![7], "only what the screen lacks");
        // Twin: the frame at `done` read as the one in flight is frame 2, already landed.
        let done = counter.read().done as usize;
        let by_done = counter.stages.lock().unwrap()[done];
        assert!(by_done.landed && by_done.stage == Stage::Writing);
        // Prepare names no photo.
        counter.begin(2);
        assert_eq!(counter.read().at, None);
        assert!(counter.landed_since(0).is_empty());
    }

    #[test]
    fn a_demosaic_is_a_stage_of_its_own_whose_time_is_the_decodes() {
        let counter = Counter::default();
        counter.begin(1);
        counter.reached(0, oni_engine::export::batch::Stage::Decoding.into());
        counter.reached(0, oni_engine::export::batch::Stage::Demosaicing.into());
        assert_eq!(counter.read().stage, Stage::Demosaicing);
        std::thread::sleep(std::time::Duration::from_millis(20));
        counter.reached(0, Stage::Rendering);
        let spent = counter.spent();
        assert!(spent.len() == 4 && spent[0] >= 0.02, "{spent:?}");
        // Twin: the same wait in the render counts there, never in the decode.
        std::thread::sleep(std::time::Duration::from_millis(20));
        counter.reached(0, Stage::Encoding);
        assert!(counter.spent()[1] >= 0.02 && counter.spent()[0] == spent[0]);
    }

    #[test]
    fn a_measured_tile_is_shown_halved_in_blocks_on_the_srgb_curve() {
        // A linear grey of 0.2158 is the sRGB code 128; one red pixel in four at 0.856 lifts the block's red to code 165.
        let (w, h) = (960, 482);
        let lit = |i: usize| (i / w) % 2 == 0 && (i % w) % 2 == 0;
        let pixels = (0..w * h).map(|i| [if lit(i) { 0.856 } else { 0.2158 }, 0.2158, 0.2158, 1.0]).collect();
        let tile = oni_measure::tiles::Picture { width: w, height: h, pixels };
        let shown = shown(&tile).expect("a picture");
        assert_eq!((shown.width, shown.height), (480, 241));
        assert_eq!(&shown.rgba[..4], &[165, 128, 128, 255]);
        // Twin: the block's mean written as a plain byte, off the curve, is another code.
        assert_ne!(shown.rgba[1], (0.2158f32 * 255.0).round() as u8);
    }
}
