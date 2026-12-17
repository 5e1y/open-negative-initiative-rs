//! What the app says about its own speed: the GPU it runs on and each render's job and times, on stderr
//! and in the log file beside the support folder's other files.

use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// `<support>/Logs/oni.log`, appended to by every run.
pub fn log_path(support: &Path) -> PathBuf {
    support.join("Logs").join("oni.log")
}

/// The lines are written on a thread of their own, so a render's line never waits on the disk.
struct Sink {
    start: Instant,
    file: Mutex<Option<File>>,
    writer: Mutex<Sender<Written>>,
}

enum Written {
    Line(String),
    /// Answered once every line before it is written.
    Flush(Sender<()>),
}

static SINK: OnceLock<Sink> = OnceLock::new();

#[cfg(target_os = "android")]
#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32;
}

/// A line on stderr, which Android shows nowhere, so on its system log there; a closed stderr fails the write, which
/// `eprintln!` would turn into this thread's end.
fn echoed(line: &str) {
    #[cfg(target_os = "android")]
    {
        let text = std::ffi::CString::new(line.replace('\0', " ")).unwrap_or_default();
        // SAFETY: both strings are NUL-terminated and outlive the call.
        unsafe { __android_log_write(4, c"oni".as_ptr(), text.as_ptr()) };
    }
    #[cfg(not(target_os = "android"))]
    let _ = writeln!(std::io::stderr().lock(), "{line}");
}

fn sink() -> &'static Sink {
    SINK.get_or_init(|| {
        let (tx, rx) = channel::<Written>();
        std::thread::Builder::new()
            .name("log".into())
            .spawn(move || {
                let home = crate::anonymity::home();
                for w in rx {
                    match w {
                        Written::Line(stamped) => {
                            // Masked here, off the caller's thread: no line reaches the file with a path or a marked name.
                            let stamped = crate::anonymity::scrubbed(&stamped, &home);
                            echoed(&stamped);
                            if let Ok(mut file) = sink().file.lock()
                                && let Some(f) = file.as_mut()
                            {
                                let _ = writeln!(f, "{stamped}");
                            }
                        }
                        Written::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            })
            .expect("log thread");
        Sink { start: Instant::now(), file: Mutex::new(None), writer: Mutex::new(tx) }
    })
}

/// Waits until every line said so far is written, before the log is read or the run ends.
pub fn flush() {
    let (tx, rx) = channel();
    let sent = sink().writer.lock().map(|w| w.send(Written::Flush(tx)).is_ok()).unwrap_or(false);
    if sent {
        let _ = rx.recv_timeout(Duration::from_secs(2));
    }
}

/// The last run's log, beside this run's.
pub(crate) const PREVIOUS_LOG: &str = "oni.previous.log";

/// Opens a fresh log file for the rest of the run, the last run's kept beside it as `PREVIOUS_LOG`
/// and never sent: a report seals this run alone. Without it, lines go to stderr alone.
pub fn open_file(path: &Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::rename(path, path.with_file_name(PREVIOUS_LOG));
    let file = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| e.to_string())?;
    *sink().file.lock().map_err(|_| "the log failed earlier")? = Some(file);
    Ok(())
}

/// One line, stamped with the seconds since the first line, to stderr and to the file.
pub fn line(text: &str) {
    let s = sink();
    let stamped = format!("[{:9.3}] {text}", s.start.elapsed().as_secs_f64());
    if let Ok(w) = s.writer.lock() {
        let _ = w.send(Written::Line(stamped));
    }
}

/// A notice the interface showed, in the app's language, its names left out.
pub fn shown(title: &str, message: &str) {
    line(&format!("shown · {} · {}", crate::anonymity::unnamed(title), crate::anonymity::unnamed(message).replace('\n', " ")));
}

/// A panic's thread, message, place and backtrace written to the log, then the default hook's words:
/// a windowed Windows build and an app opened from the Finder have no stderr to read them on.
pub fn keep_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed");
        line(&format!("panic on thread {name}: {info}\n{}", std::backtrace::Backtrace::force_capture()));
        // The log thread cannot wait on its own queue.
        if name != "log" {
            flush();
        }
        default(info);
    }));
}

/// The three jobs a render serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A setting moved on the open frame.
    Notch,
    Thumbnail,
    /// The first render of a frame just opened, its decode included.
    Open,
    /// A zoom or a pan over the open frame.
    View,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Notch => "notch",
            Kind::Thumbnail => "thumbnail",
            Kind::Open => "open",
            Kind::View => "view",
        }
    }
}

/// One render's line: its job, its frame, the pipeline's time and the time from the ask to the screen.
pub fn render(kind: Kind, frame: &str, pipeline: Duration, end_to_end: Duration) {
    line(&format!("render {} {frame}: pipeline {:.1} ms, end to end {:.1} ms", kind.word(), ms(pipeline), ms(end_to_end)));
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests;
