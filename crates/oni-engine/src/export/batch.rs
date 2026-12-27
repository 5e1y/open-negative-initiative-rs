//! A batch written as a pipeline: two frames decoding, one on the GPU, one encoded and written, each
//! handed on in order, so a 24 Mpx batch runs at the decode's pace and holds two frames past its `DECODERS`.

use super::renders::render_held;
use super::{Target, file_beside};
use crate::render::{Held as Whole, Reading, Shared, held_full};
use oni_export::file::Ledger;
use oni_export::{ExifMetadata, Failure, Landing, Settings};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, mpsc};

#[cfg(test)]
mod tests;

/// Frames decoded at once: LibRaw demosaics on one core, and the app's decode gate admits two.
pub(crate) const DECODERS: usize = crate::decode_gate::DECODES;

/// One frame of a batch: its photo, its file, the line written into it and what a hand set of it.
#[derive(Clone, Debug)]
pub struct Job {
    pub target: Target,
    pub destination: PathBuf,
    pub metadata: ExifMetadata,
    pub typed: oni_settings::ExifLine,
}

/// How a batch ended: every file written, stopped by the hand, or the first frame that failed.
#[derive(Debug, PartialEq)]
pub enum End<E> {
    Done,
    Stopped,
    Failed(usize, E),
}

/// Where a frame stands on its way to its file; a stage is reached once the one before it is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Its file read and unpacked.
    Decoding,
    /// Its mosaic turned into a picture: skipped by a decode kept on disk and a file with no mosaic.
    Demosaicing,
    /// Laid on the GPU, developed at full size and read back.
    Rendering,
    /// Resized, converted and compressed into the file's bytes.
    Encoding,
    Writing,
}

/// How the stages hand frames on: one at a time, or, for the check that sees the bound, unbounded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hand {
    Bounded,
    Unbounded,
}

/// A frame counted from its decode until it is dropped, written or not.
struct Held<'a> {
    count: &'a AtomicUsize,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.count.fetch_sub(1, Ordering::SeqCst);
    }
}

struct Shelf<'a, A, E> {
    ready: BTreeMap<usize, (Held<'a>, Result<A, E>)>,
    /// The frame the GPU stage takes next.
    expected: usize,
    decoders: usize,
    closed: bool,
}

/// `count` frames through `decode` (on `decoders` threads), `render`, then `write` here, in order; after a
/// stop or a failure nothing starts and nothing is written. Returns the end and the most frames held.
#[allow(clippy::too_many_arguments)]
pub fn staged<A: Send, B: Send, E: Send>(
    count: usize,
    decoders: usize,
    stop: &AtomicBool,
    decode: impl Fn(usize) -> Result<A, E> + Sync,
    mut render: impl FnMut(usize, A) -> Result<B, E> + Send,
    mut write: impl FnMut(usize, B) -> Result<(), E>,
    mut landed: impl FnMut(usize),
    hand: Hand,
) -> (End<E>, usize) {
    let decoders = decoders.max(1);
    let (held, peak, failed, next) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(false), AtomicUsize::new(0));
    let halted = || stop.load(Ordering::SeqCst) || failed.load(Ordering::SeqCst);
    let enter = || {
        peak.fetch_max(held.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        Held { count: &held }
    };
    let shelf = Mutex::new(Shelf { ready: BTreeMap::new(), expected: 0, decoders, closed: false });
    let turn = Condvar::new();
    let lock = || shelf.lock().unwrap_or_else(|e| e.into_inner());
    let end = std::thread::scope(|scope| {
        for _ in 0..decoders {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    // A decoder starts a frame only while the GPU stage is at most `decoders` frames behind it.
                    let mut s = lock();
                    while hand == Hand::Bounded && !s.closed && i >= s.expected + decoders {
                        s = turn.wait(s).unwrap_or_else(|e| e.into_inner());
                    }
                    if i >= count || s.closed || halted() {
                        // A frame never decoded closes the batch, so no decoder waits on it.
                        s.closed |= i < count;
                        break;
                    }
                    drop(s);
                    let frame = enter();
                    let decoded = decode(i);
                    lock().ready.insert(i, (frame, decoded));
                    turn.notify_all();
                }
                lock().decoders -= 1;
                turn.notify_all();
            });
        }
        let (to_writer, from_renderer) = match hand {
            Hand::Bounded => {
                let (tx, rx) = mpsc::sync_channel(0);
                (Sender::Bounded(tx), rx)
            }
            Hand::Unbounded => {
                let (tx, rx) = mpsc::channel();
                (Sender::Unbounded(tx), rx)
            }
        };
        let (shelf, turn) = (&shelf, &turn);
        let halted = &halted;
        scope.spawn(move || {
            loop {
                let mut s = shelf.lock().unwrap_or_else(|e| e.into_inner());
                let taken = loop {
                    let expected = s.expected;
                    if let Some(frame) = s.ready.remove(&expected) {
                        s.expected += 1;
                        break Some((expected, frame));
                    }
                    if s.decoders == 0 {
                        break None;
                    }
                    s = turn.wait(s).unwrap_or_else(|e| e.into_inner());
                };
                if halted() {
                    s.closed = true;
                }
                drop(s);
                turn.notify_all();
                let Some((i, (frame, decoded))) = taken else { break };
                if halted() {
                    continue;
                }
                let rendered = decoded.and_then(|a| render(i, a));
                if !to_writer.send((i, frame, rendered)) {
                    break;
                }
            }
            shelf.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
            turn.notify_all();
        });
        let (mut end, mut written) = (End::Done, 0);
        for (i, frame, rendered) in from_renderer {
            if matches!(end, End::Done) && stop.load(Ordering::SeqCst) {
                end = End::Stopped;
            }
            if !matches!(end, End::Done) {
                continue;
            }
            match rendered.and_then(|b| write(i, b)) {
                Ok(()) => {
                    drop(frame);
                    written += 1;
                    landed(i);
                }
                Err(e) => {
                    failed.store(true, Ordering::SeqCst);
                    end = End::Failed(i, e);
                }
            }
        }
        // A stop that kept every frame left from reaching the writer, while still decoding, stopped it too.
        if matches!(end, End::Done) && written < count && stop.load(Ordering::SeqCst) {
            end = End::Stopped;
        }
        end
    });
    (end, peak.load(Ordering::SeqCst))
}

enum Sender<T> {
    Bounded(mpsc::SyncSender<T>),
    Unbounded(mpsc::Sender<T>),
}

impl<T> Sender<T> {
    fn send(&self, value: T) -> bool {
        match self {
            Sender::Bounded(tx) => tx.send(value).is_ok(),
            Sender::Unbounded(tx) => tx.send(value).is_ok(),
        }
    }
}

/// Frame `i` decoded whole, its demosaic told to `reached`.
fn decoded(i: usize, target: &Target, reached: &(dyn Fn(usize, Stage) + Sync)) -> Result<Whole, Failure> {
    held_full(&target.path, Reading::of(&target.settings), &|| reached(i, Stage::Demosaicing)).map_err(|_| Failure::Decode)
}

/// `writeExport`'s files: each frame decoded whole, rendered unproofed, written and its line kept in
/// its sidecar; `landed(i)` once frame i is on disk.
pub fn write_batch(
    engine: &Shared,
    jobs: &[Job],
    export: &Settings,
    ledger: &mut Ledger,
    replacing: bool,
    stop: &AtomicBool,
    landed: impl FnMut(usize),
) -> (End<Failure>, usize) {
    write_batch_heard(engine, jobs, export, ledger, replacing, stop, &|_, _| {}, landed)
}

/// `write_batch`, telling `reached(i, stage)` as frame i enters each stage, from the thread that runs it: a long
/// frame shows where it stands before it lands.
#[allow(clippy::too_many_arguments)]
pub fn write_batch_heard(
    engine: &Shared,
    jobs: &[Job],
    export: &Settings,
    ledger: &mut Ledger,
    replacing: bool,
    stop: &AtomicBool,
    reached: &(dyn Fn(usize, Stage) + Sync),
    landed: impl FnMut(usize),
) -> (End<Failure>, usize) {
    let ledger = Mutex::new(ledger);
    let decode = |i: usize| {
        reached(i, Stage::Decoding);
        let job = &jobs[i];
        let held = ledger.lock().map_err(|_| Failure::Render)?;
        oni_export::lands(&job.target.path, &job.destination, &held, replacing)?;
        drop(held);
        decoded(i, &job.target, reached)
    };
    let render = |i: usize, decoded| {
        reached(i, Stage::Rendering);
        render_held(engine, decoded, &jobs[i].target.settings)
    };
    let write = |i: usize, full| {
        let job = &jobs[i];
        reached(i, Stage::Encoding);
        let bytes = oni_export::file_bytes(full, &job.target.settings.paper_correction, export, &job.metadata)?;
        reached(i, Stage::Writing);
        let mut ledger = ledger.lock().map_err(|_| Failure::Render)?;
        oni_export::land(Landing { path: &job.destination, ledger: &mut ledger, replacing }, &bytes)?;
        drop(ledger);
        super::keep_line(&job.target.path, &job.typed);
        Ok(())
    };
    staged(jobs.len(), DECODERS, stop, decode, render, write, landed, Hand::Bounded)
}

/// A frame on its way to the GPU: decoded, or already laid there by whoever read it ahead.
pub enum Scan {
    Decoded(Whole),
    Laid(oni_graph::Source, [u32; 2]),
}

/// `write_batch_heard` through `file_beside`, a JPEG compressed as its bands come back; a frame `laid` returns
/// already on the GPU skips its decode and its upload. One frame decodes at a time: a phone's memory holds no second.
#[allow(clippy::too_many_arguments)]
pub fn write_batch_streamed(
    engine: &Shared,
    jobs: &[Job],
    export: &Settings,
    ledger: &mut Ledger,
    replacing: bool,
    stop: &AtomicBool,
    reached: &(dyn Fn(usize, Stage) + Sync),
    laid: &(dyn Fn(&Target) -> Option<(oni_graph::Source, [u32; 2])> + Sync),
    landed: impl FnMut(usize),
) -> (End<Failure>, usize) {
    let ledger = Mutex::new(ledger);
    let decode = |i: usize| {
        reached(i, Stage::Decoding);
        let job = &jobs[i];
        let held = ledger.lock().map_err(|_| Failure::Render)?;
        oni_export::lands(&job.target.path, &job.destination, &held, replacing)?;
        drop(held);
        match laid(&job.target) {
            Some((source, seed)) => Ok(Scan::Laid(source, seed)),
            None => decoded(i, &job.target, reached).map(Scan::Decoded),
        }
    };
    let render = |i: usize, scan: Scan| {
        reached(i, Stage::Rendering);
        let scan = match scan {
            Scan::Laid(source, seed) => (source, seed),
            Scan::Decoded(d) => (engine.upload_held(&d.frame).map_err(|_| Failure::Render)?, d.seed),
        };
        let job = &jobs[i];
        file_beside(engine, scan, &job.target.settings, export, &job.metadata, || reached(i, Stage::Encoding))
    };
    let write = |i: usize, bytes: Vec<u8>| {
        let job = &jobs[i];
        reached(i, Stage::Writing);
        let mut ledger = ledger.lock().map_err(|_| Failure::Render)?;
        oni_export::land(Landing { path: &job.destination, ledger: &mut ledger, replacing }, &bytes)?;
        drop(ledger);
        super::keep_line(&job.target.path, &job.typed);
        Ok(())
    };
    staged(jobs.len(), 1, stop, decode, render, write, landed, Hand::Bounded)
}
