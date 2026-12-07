//! The automatic keys' reader in the app: a graph of its own on the app's device, made on the first
//! press, so a reading never waits on the canvas's engine.

use crate::render;
use oni_core::balance::{Kept, Measure, Outcome};
use oni_measure::key::{Decoded, Measurer};
use oni_settings::PipelineSettings;
use oni_pipeline::flat_field::Mask;
use oni_pipeline::corrections::PatchKey;
use oni_pipeline::resident::Files;
use crate::latest::{Latest, Taken};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

pub mod white;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// The support folder the custom masks are kept in and the caches the dust patches are kept in,
/// as the canvas's engine reads them; set as the window is made.
static FOLDERS: RwLock<(Option<PathBuf>, Option<PathBuf>)> = RwLock::new((None, None));

pub fn set_folders(support: &Path, caches: Option<PathBuf>) {
    if let Ok(mut f) = FOLDERS.write() {
        *f = (Some(support.to_path_buf()), caches);
    }
}

/// The images a measure or a roll preview lays, read where the canvas reads them.
pub struct Folders;

impl Files for Folders {
    fn mask(&self, id: &str) -> Option<Mask> {
        let support = FOLDERS.read().ok()?.0.clone()?;
        crate::flat_fields::read(&support, id)
    }

    fn patch(&self, key: PatchKey) -> Option<(u32, u32, Vec<[f32; 4]>)> {
        let caches = FOLDERS.read().ok()?.1.clone()?;
        crate::patches::read(&caches, key)
    }
}

pub fn folders() -> Arc<dyn Files> {
    Arc::new(Folders)
}

/// The reader, or `None` where no GPU adapter answers; it decodes each file as the canvas does.
pub fn measurer() -> Option<&'static Measurer> {
    static MEASURER: OnceLock<Option<Measurer>> = OnceLock::new();
    MEASURER
        .get_or_init(|| {
            let graph = render::graph()?;
            Some(Measurer::new(
                graph,
                Box::new(|path: &Path, s: &PipelineSettings| {
                    let d = render::decode_for(path, render::Reading::of(s), render::PREVIEW_SIDE)?;
                    Ok(Decoded { width: d.linear.width as u32, height: d.linear.height as u32, pixels: d.linear.pixels, full_width: d.full_width })
                }),
                Box::new(|path: &Path, s: &PipelineSettings| format!("{:?} {:?}", render::Reading::of(s), sources(path, s))),
            )
            .laying(folders()))
        })
        .as_ref()
}

/// Auto White Point on a frame, read on its measuring copy; `None` where nothing reads.
pub fn white_point(path: &str, s: &PipelineSettings) -> Option<f32> {
    oni_core::auto::Reads::white_point(measurer().filter(|_| oni_core::auto::whitens(s))?, path, s)
}

/// Every frame's Auto White Balance outcome on the settings given, the one kept when it still holds;
/// one read here is not kept, as these settings may be a preview's. A frame that reads nothing is absent.
pub fn balance_outcomes(frames: &[(String, PipelineSettings)]) -> HashMap<String, Outcome> {
    let m = measurer();
    frames.iter().filter_map(|(path, s)| kept(path, s).or_else(|| m?.balance(path, s)).map(|o| (path.clone(), o))).collect()
}

/// A file's size and change date, which any rewrite of it moves.
fn stat(path: &Path) -> Option<String> {
    let _wait = oni_settings::waits::wait("measuring::stat");
    let m = std::fs::metadata(path).ok()?;
    let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some(format!("{}@{at}", m.len()))
}

/// What a frame's decode reads: its original and its passes, each by size and change date; `None`
/// when the original cannot be looked at.
fn sources(original: &Path, s: &PipelineSettings) -> Option<String> {
    let mut out = stat(original)?;
    if let Some(p) = &s.rgb_passes {
        let beside = |name: &str| original.parent().map_or_else(|| PathBuf::from(name), |f| f.join(name));
        for name in [&p.red, &p.green, &p.blue] {
            out += &format!(" pass {name} {:?}", stat(&beside(name)));
        }
    }
    Some(out)
}

/// What a frame's reading reads besides its settings and the reading's code: its decode's files,
/// the custom mask it lays and its dust patches; `None` when the original cannot be looked at.
pub fn facts(path: &str, s: &PipelineSettings) -> Option<String> {
    let mut out = sources(Path::new(path), s)?;
    let (support, caches) = FOLDERS.read().map(|f| f.clone()).unwrap_or_default();
    if s.flat_field.mask == oni_settings::frame::FlatFieldMask::Custom
        && let (Some(id), Some(support)) = (&s.flat_field.custom, &support)
    {
        // The id is the mask's content and its passes, which fix how it lays.
        out += &format!("\nmask {id} {:?}", stat(&crate::flat_fields::file(support, id)));
    }
    for c in &s.corrections {
        let key = PatchKey::of(s, c);
        out += &format!("\npatch {} {:?}", c.id, caches.as_ref().and_then(|at| stat(&crate::patches::file(at, key))));
    }
    Some(out)
}

/// Outcomes kept this session, newest last, a few a frame so an undo finds the one before; a press
/// reads no sidecar for a frame read here.
static KEPT: Mutex<VecDeque<(String, Kept)>> = Mutex::new(VecDeque::new());
const REMEMBERED: usize = 512;
/// The fingerprint each frame was last read for: a reading overtaken by a newer one is never kept.
static ASKED: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
/// The readings made, which the checks count.
pub static READINGS: AtomicUsize = AtomicUsize::new(0);

/// The frame's balance fingerprint as it reads now; `None` when its original cannot be looked at.
pub fn fingerprint(path: &str, s: &PipelineSettings) -> Option<String> {
    Some(oni_measure::key::balance_fingerprint(s, &facts(path, s)?))
}

/// The outcome kept for the frame as it reads now, from this session or its sidecar; never one
/// kept for anything else. A roll of one stands on a roll of its own at each press, as Swift's does.
pub fn kept(path: &str, s: &PipelineSettings) -> Option<Outcome> {
    found(path, s, true)
}

/// `kept` from this session alone, no sidecar read: what a press may lay within itself on the interface thread.
pub fn held(path: &str, s: &PipelineSettings) -> Option<Outcome> {
    found(path, s, false)
}

/// What an opening read for its balance off the interface thread: the settings looked at, their `facts`, and the
/// balance the photo's sidecar keeps.
pub struct Looked {
    settings: PipelineSettings,
    facts: Option<String>,
    stored: Option<oni_settings::AutoBalance>,
}

impl Looked {
    /// `s` looked at on disk for `path`, beside the balance its sidecar read gave.
    pub fn of(path: &str, s: PipelineSettings, stored: Option<oni_settings::AutoBalance>) -> Looked {
        Looked { facts: facts(path, &s), settings: s, stored }
    }
}

/// `kept` on what was `looked` at off the interface thread: no disk read here unless the files `facts` reads moved since.
pub fn kept_looked(path: &str, s: &PipelineSettings, looked: &Looked) -> Option<Outcome> {
    if read_on(&looked.settings) != read_on(s) {
        return kept(path, s);
    }
    let print = oni_measure::key::balance_fingerprint(s, looked.facts.as_ref()?);
    held_by(path, s, &print, || looked.stored.clone())
}

/// What `facts` reads for `s` besides the original: its passes, its custom mask and its patches.
fn read_on(s: &PipelineSettings) -> (Option<oni_settings::frame::RgbPasses>, Option<Option<String>>, Vec<PatchKey>) {
    let mask = (s.flat_field.mask == oni_settings::frame::FlatFieldMask::Custom).then(|| s.flat_field.custom.clone());
    (s.rgb_passes.clone(), mask, s.corrections.iter().map(|c| PatchKey::of(s, c)).collect::<Vec<_>>())
}

fn found(path: &str, s: &PipelineSettings, read: bool) -> Option<Outcome> {
    let print = fingerprint(path, s)?;
    let stored = || read.then(|| oni_settings::sidecar::auto_balance(Path::new(path), oni_decode::decodes_via_mosaic(Path::new(path)))).flatten();
    held_by(path, s, &print, stored)
}

/// The outcome kept for `print`, this session's, else the sidecar's `stored` one, which is then remembered.
fn held_by(path: &str, s: &PipelineSettings, print: &str, stored: impl FnOnce() -> Option<oni_settings::AutoBalance>) -> Option<Outcome> {
    let held = KEPT.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find_map(|(p, k)| if p == path { k.outcome_for(print) } else { None });
    let mut found = match held {
        Some(found) => found,
        None => {
            let k = Kept::of(&stored()?);
            let found = k.outcome_for(print)?;
            written(path, print);
            remember(path, k);
            found
        }
    };
    if s.roll_reference.is_none()
        && let Some(r) = found.reference.as_mut() {
            r.id = oni_settings::Id::new();
        }
    Some(found)
}

fn remember(path: &str, k: Kept) {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    kept.retain(|(p, q)| !(p == path && q.fingerprint == k.fingerprint));
    if kept.len() >= REMEMBERED {
        kept.pop_front();
    }
    kept.push_back((path.to_string(), k));
}

/// Reads the frame and keeps what it found under the fingerprint taken before the read, in this
/// session and in its sidecar, unless a newer reading of the frame was asked meanwhile.
pub fn measured(path: &str, s: &PipelineSettings) -> Option<Outcome> {
    let print = fingerprint(path, s);
    // A press during the read-ahead's reading of the same frame waits for it and takes what it kept.
    let _flight = print.as_ref().map(|p| Flight::take(path, p));
    if let Some(found) = print.as_ref().and_then(|_| kept(path, s)) {
        return Some(found);
    }
    if let (Some(p), Ok(mut asked)) = (&print, ASKED.lock()) {
        asked.retain(|(q, _)| q != path);
        if asked.len() >= REMEMBERED {
            asked.remove(0);
        }
        asked.push((path.to_string(), p.clone()));
    }
    let found = measurer()?.balance(path, s)?;
    READINGS.fetch_add(1, Ordering::SeqCst);
    let Some(print) = print else { return Some(found) };
    // A file the reading read moved under it, or a newer reading asked: nothing is kept.
    let current = ASKED.lock().ok().is_some_and(|a| a.iter().any(|(q, p)| q == path && *p == print));
    if current && fingerprint(path, s).as_ref() == Some(&print) {
        let k = Kept::new(print, &found);
        remember(path, k.clone());
        if oni_settings::sidecar::set_auto_balance(Path::new(path), oni_decode::decodes_via_mosaic(Path::new(path)), &k.stored()).is_ok_and(|w| w) {
            written(path, &k.fingerprint);
        }
    }
    Some(found)
}

/// A frame's reading under way for a fingerprint: the next asker for the same waits until it is let go.
struct Flight((String, String));

static FLYING: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static LANDED: std::sync::Condvar = std::sync::Condvar::new();

impl Flight {
    fn take(path: &str, print: &str) -> Flight {
        let key = (path.to_string(), print.to_string());
        let mut flying = FLYING.lock().unwrap_or_else(|e| e.into_inner());
        while flying.contains(&key) {
            flying = LANDED.wait(flying).unwrap_or_else(|e| e.into_inner());
        }
        flying.push(key.clone());
        Flight(key)
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        FLYING.lock().unwrap_or_else(|e| e.into_inner()).retain(|k| *k != self.0);
        LANDED.notify_all();
    }
}

/// The frames and fingerprints this session knows their sidecar keeps, so a rest never reads a sidecar again for them.
static IN_SIDECAR: Mutex<VecDeque<(String, String)>> = Mutex::new(VecDeque::new());

fn written(path: &str, print: &str) {
    let mut known = IN_SIDECAR.lock().unwrap_or_else(|e| e.into_inner());
    if !known.iter().any(|(p, f)| p == path && f == print) {
        if known.len() >= REMEMBERED {
            known.pop_front();
        }
        known.push_back((path.to_string(), print.to_string()));
    }
}

fn in_sidecar(path: &str, print: &str) -> bool {
    IN_SIDECAR.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(p, f)| p == path && f == print)
}

/// Whether an outcome is kept for the frame as it reads now; the session's written into its sidecar once it has one, as
/// a photo read before its first edit wrote it. A sidecar is never seeded.
fn kept_written(path: &str, s: &PipelineSettings) -> bool {
    let Some(print) = fingerprint(path, s) else { return false };
    if in_sidecar(path, &print) {
        return true;
    }
    let held = KEPT.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find(|(p, k)| p == path && k.fingerprint == print).map(|(_, k)| k.clone());
    match held {
        Some(k) => {
            let (original, mosaic) = (Path::new(path), oni_decode::decodes_via_mosaic(Path::new(path)));
            let _ = oni_settings::sidecar::set_auto_balance(original, mosaic, &k.stored());
            if oni_settings::sidecar::auto_balance(original, mosaic).as_ref() == Some(&k.stored()) {
                written(path, &print);
            }
            true
        }
        None => kept(path, s).is_some(),
    }
}

/// A frame read ahead: its path, its settings or `None` for its sidecar's, and whether it is the open frame, whose
/// measuring copy is made even when its balance is kept, as the other keys read it, and whose reading is heard.
pub type Ahead = (String, Option<PipelineSettings>, bool);

static AHEAD: Latest<(Vec<Ahead>, fn(String, Looked))> = Latest::new();
static WARMER: std::sync::Once = std::sync::Once::new();

/// Reads the frames' balances ahead of a press, one at a time off the interface thread and behind any decode the hand
/// waits on; a newer list replaces this one, from its next frame. `heard` hears the open frame once it is kept, as looked.
pub fn ahead(frames: Vec<Ahead>, heard: fn(String, Looked)) {
    for (path, s, open) in &frames {
        if let (true, Some(s)) = (*open, s) {
            white::asked(path, s);
        }
    }
    WARMER.call_once(|| {
        let _ = std::thread::Builder::new().name("balance ahead".into()).spawn(|| {
            crate::decode_gate::in_background();
            while let Taken::Value((frames, heard)) = AHEAD.take(None) {
                let mut prepared = None;
                for (path, s, open) in frames {
                    if AHEAD.waiting() {
                        break;
                    }
                    let mosaic = oni_decode::decodes_via_mosaic(Path::new(&path));
                    let Some(s) = s.or_else(|| oni_settings::sidecar::read(Path::new(&path), mosaic).ok().map(|l| l.settings)) else { continue };
                    // A frame that cannot be read leaves the frames after it to be read.
                    let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        if open && let Some(m) = measurer() {
                            m.prepare(&path, &s);
                        }
                        kept_written(&path, &s) || measured(&path, &s).is_some()
                    }));
                    // The White point is kept for the photo's next rest; nothing lays it as it lands.
                    if oni_core::auto::Modes::current().white {
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| white::read(&path, &s, open)));
                    }
                    if open {
                        if read.unwrap_or(false) {
                            let stored = oni_settings::sidecar::auto_balance(Path::new(&path), mosaic);
                            heard(path.clone(), Looked::of(&path, s.clone(), stored));
                        }
                        prepared = Some((path, s));
                    }
                }
                // The open frame's copy made last, so the copies of the frames read after it never push it out.
                if let (Some((path, s)), Some(m)) = (prepared, measurer()) {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.prepare(&path, &s)));
                }
            }
        });
    });
    AHEAD.put((frames, heard));
}
