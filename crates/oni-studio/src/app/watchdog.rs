//! The watchdog: the interface thread is asked to answer every 0.1 s from a thread of its own, a request unanswered past 0.35 s
//! a block logged and counted, its stack sampled past `LONG_BLOCK`; a turn of its run loop past 0.1 s is logged as a hitch.

use oni_engine::timing;
use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The floor past which an unanswered request is a block, and how often the interface thread is asked.
pub const STALL_FLOOR: Duration = Duration::from_millis(350);
pub const BEAT: Duration = Duration::from_millis(100);
/// A block this long is no slow frame but a wait that may never end: its stack is worth the log.
pub const LONG_BLOCK: Duration = Duration::from_secs(5);
/// A run-loop turn this long, from the thread's wake to its next rest, is a hitch the hand feels: timed by the loop's own
/// observer, exact where the requests' beat would miss up to 0.1 s of it.
pub const SLOW_TURN: Duration = Duration::from_millis(100);

#[derive(Default)]
struct Store {
    /// When the request still unanswered was asked.
    asked: Option<Instant>,
    /// How long the last answered request waited.
    waited: Duration,
    witness: String,
    reporting: bool,
    sampled: bool,
    stalls: usize,
    /// When the interface thread last woke in its run loop, the turn under way's start.
    woke: Option<Instant>,
}

static STORE: Mutex<Store> =
    Mutex::new(Store { asked: None, waited: Duration::ZERO, witness: String::new(), reporting: false, sampled: false, stalls: 0, woke: None });

thread_local! {
    /// What the interface shows, read by the thread that answers: the interface thread alone sets it.
    static SHOWS: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// What the interface thread shows, said as it answers; set on that thread as the screen changes.
pub fn shows(said: String) {
    SHOWS.set(Some(said));
}

/// The studio's screen as a block's line names it: the gallery, or the photo edited by its token, never its name.
pub fn watch(studio: &gpui::Entity<crate::studio::Studio>, cx: &mut gpui::App) {
    let mut seen = None;
    cx.observe(studio, move |studio, cx| {
        let s = studio.read(cx);
        let now = s.editing.then_some(s.index);
        if seen != Some(now) {
            seen = Some(now);
            let path = now.and_then(|i| s.paths.get(i));
            shows(path.map_or_else(|| "the gallery".into(), |p| format!("editing photo {}", oni_engine::anonymity::token(p))));
        }
    })
    .detach();
}

/// Whether the interface thread waits in its event loop for work: a thread at rest is never blocked, however late
/// the system wakes it, as App Nap does a hidden window's by seconds.
static RESTING: AtomicBool = AtomicBool::new(false);

/// The interface thread about to wait in its event loop, `true`, answering the request waiting; woken, `false`, a request
/// still waiting timed from now, as its wait so far was the system's. The turn ending, logged, when past `SLOW_TURN`.
pub fn rest(resting: bool, now: Instant) -> Option<Duration> {
    RESTING.store(resting, Ordering::SeqCst);
    let (waiting, slow) = STORE.lock().map_or((false, None), |mut s| {
        if !resting {
            if let Some(asked) = s.asked.as_mut() {
                *asked = (*asked).max(now);
            }
            s.woke = Some(now);
            return (s.asked.is_some(), None);
        }
        // A turn a block was written for is not written again.
        let turn = s.woke.take().map(|woke| now.saturating_duration_since(woke));
        (s.asked.is_some(), turn.filter(|t| *t > SLOW_TURN && !s.reporting))
    });
    if let Some(turn) = slow {
        timing::line(&format!("slow · the interface thread worked {:.2} s without resting · shows: {}", turn.as_secs_f64(), shown()));
    }
    if resting && waiting {
        answered_here();
    }
    slow
}

/// The interface thread answers the request waiting, if any, with what it shows.
pub fn answer(at: Instant, witness: String) {
    if let Ok(mut s) = STORE.lock() {
        if let Some(asked) = s.asked.take() {
            s.waited = at.saturating_duration_since(asked);
        }
        s.witness = witness;
    }
}

/// One turn of the watchdog at `now`: a block begun or ended is written to the log, a new request handed to `ask`
/// when none waits; how long the interface thread has left a request unanswered while blocked.
pub fn check(now: Instant, ask: impl FnOnce()) -> Option<Duration> {
    let (since, seen, blocked, began, ended, long, asking) = {
        let mut s = STORE.lock().ok()?;
        let waiting = s.asked.map(|asked| now.saturating_duration_since(asked));
        let blocked = waiting.is_some_and(|w| w > STALL_FLOOR) && !RESTING.load(Ordering::SeqCst);
        let since = waiting.unwrap_or(s.waited);
        let (began, ended) = (blocked && !s.reporting, !blocked && s.reporting);
        if began {
            s.stalls += 1;
            s.sampled = false;
        }
        let long = blocked && since > LONG_BLOCK && !s.sampled;
        s.sampled |= long;
        s.reporting = blocked;
        let asking = s.asked.is_none();
        if asking {
            s.asked = Some(now);
        }
        (since, s.witness.clone(), blocked, began, ended, long, asking)
    };
    if asking {
        ask();
    }
    if long {
        let _ = std::thread::Builder::new().name("watchdog sample".into()).spawn(|| {
            let frames = waiting_frames();
            let said = if frames.is_empty() { "unread".to_string() } else { frames.join(" ← ") };
            timing::line(&format!("BLOCKED · where the interface thread waits, innermost first: {said}"));
        });
    }
    let mb = footprint().map_or_else(|| "unknown".to_string(), |b| format!("{:.0} MB", b as f64 / 1_048_576.0));
    if began {
        timing::line(&format!("BLOCKED · the interface thread has not answered for {:.2} s · footprint {mb} · was: {seen}", since.as_secs_f64()));
    } else if ended {
        timing::line(&format!("recovered · the interface thread answers again after {:.2} s · footprint {mb}", since.as_secs_f64()));
    }
    blocked.then_some(since)
}

/// The blocks counted this session.
pub fn blocks() -> usize {
    STORE.lock().map_or(0, |s| s.stalls)
}

/// Watches from a thread of its own, a detector on the blocked thread writing nothing; called on the interface thread.
pub fn start() {
    observe_rest();
    let _ = std::thread::Builder::new().name("watchdog".into()).spawn(|| {
        loop {
            std::thread::sleep(BEAT);
            check(Instant::now(), ask_interface);
        }
    });
}

/// The interface thread asked through the main dispatch queue, served whenever the thread is free, the system's modal
/// loops included, and never while code holds it: a timer stops in those loops and sleeps under App Nap.
fn ask_interface() {
    #[repr(C)]
    struct Queue {
        _opaque: [u8; 0],
    }
    unsafe extern "C" {
        static _dispatch_main_q: Queue;
        fn dispatch_async_f(queue: *const Queue, context: *mut std::ffi::c_void, work: extern "C" fn(*mut std::ffi::c_void));
    }
    extern "C" fn answered(_: *mut std::ffi::c_void) {
        answered_here();
    }
    // SAFETY: the main queue lives as long as the process, and `answered` reads nothing through its context.
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, std::ptr::null_mut(), answered) };
}

/// The main run loop's waits told to `rest`, in its common modes, so the system's modal loops count as well.
fn observe_rest() {
    type Ref = *mut std::ffi::c_void;
    const BEFORE_WAITING: usize = 1 << 5;
    const AFTER_WAITING: usize = 1 << 6;
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFRunLoopCommonModes: Ref;
        fn CFRunLoopGetMain() -> Ref;
        fn CFRunLoopObserverCreate(allocator: Ref, activities: usize, repeats: u8, order: isize, callout: extern "C" fn(Ref, usize, Ref), context: Ref) -> Ref;
        fn CFRunLoopAddObserver(run_loop: Ref, observer: Ref, mode: Ref);
    }
    extern "C" fn seen(_: Ref, activity: usize, _: Ref) {
        let _ = rest(activity == BEFORE_WAITING, Instant::now());
    }
    // SAFETY: CoreFoundation's own calls, the observer kept by the main run loop for the process's life.
    unsafe {
        let observer = CFRunLoopObserverCreate(std::ptr::null_mut(), BEFORE_WAITING | AFTER_WAITING, 1, 0, seen, std::ptr::null_mut());
        CFRunLoopAddObserver(CFRunLoopGetMain(), observer, kCFRunLoopCommonModes);
    }
}

/// The answer, on the interface thread.
fn answered_here() {
    answer(Instant::now(), shown());
}

/// What the interface shows, as it says, read on the interface thread.
fn shown() -> String {
    SHOWS.with_borrow(|s| s.clone().unwrap_or_else(|| "the starter".to_string()))
}

/// The interface thread's frames as the system's `sample` reads them over a second, innermost first: each
/// function and the module it lies in, never a path or an address; none where the tool is missing.
fn waiting_frames() -> Vec<String> {
    let Ok(out) = std::process::Command::new("/usr/bin/sample").args([&std::process::id().to_string(), "1"]).output() else { return Vec::new() };
    main_thread_frames(&String::from_utf8_lossy(&out.stdout))
}

/// The heaviest path of the main thread's call tree in a `sample` report, innermost first, each frame as
/// `function (module)`. The call graph lists the main thread first, named `main` or by the main queue as it falls.
pub fn main_thread_frames(report: &str) -> Vec<String> {
    let mut lines = report.lines().skip_while(|l| l.trim_end() != "Call graph:").skip(1);
    let thread = lines.next().and_then(|l| l.trim_start().split_once(' ')).is_some_and(|(_, named)| named.starts_with("Thread_"));
    if !thread {
        return Vec::new();
    }
    heaviest_path(lines)
}

/// The frames under a thread's line of a call graph, down its first line at each depth, the heaviest, innermost first.
fn heaviest_path<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut frames = Vec::new();
    let mut depth = 0;
    for l in lines {
        let Some(at) = l.find(|c: char| c.is_ascii_digit()) else { break };
        if at <= depth && !frames.is_empty() || !l.trim_start().starts_with(['+', '!', ':', '|', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9']) {
            break;
        }
        depth = at;
        let body = l[at..].split_once(' ').map_or("", |(_, rest)| rest).trim();
        let function = body.split("  (in ").next().unwrap_or(body).trim();
        let module = body.split("  (in ").nth(1).and_then(|m| m.split(')').next()).unwrap_or("?");
        frames.push(format!("{function} ({module})"));
    }
    frames.reverse();
    frames.truncate(24);
    frames
}

/// What the system charges the process, swap included, as Activity Monitor shows.
pub fn footprint() -> Option<u64> {
    // SAFETY: the system fills the zeroed record of the version asked, for this process.
    let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    let read = unsafe { libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V2, (&raw mut info).cast()) };
    (read == 0).then_some(info.ri_phys_footprint)
}

#[cfg(test)]
mod tests;
