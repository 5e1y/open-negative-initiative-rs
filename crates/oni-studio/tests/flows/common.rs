//! A flow check's studio: its own folder, a roll of synthetic frames in it, the studio launched on it with its own
//! support and caches and a script, and the states the script wrote read back.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A run longer than this is a studio that hung: killed, and the check fails with its last words.
const LIMIT: Duration = Duration::from_secs(180);

/// A check's own folder under the system's temporary one, emptied at its start and removed when it drops.
pub struct Root(PathBuf);

impl Root {
    pub fn new(name: &str) -> Root {
        // Flows run side by side in one process: two of one name would write in one folder and fail each other.
        static TAKEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        let mut taken = TAKEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(!taken.iter().any(|n| n == name), "two flows share the folder {name}");
        taken.push(name.to_string());
        let root = std::env::temp_dir().join(format!("oni-studio-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Scans")).unwrap();
        Root(root)
    }

    pub fn scans(&self) -> PathBuf {
        self.0.join("Scans")
    }

    pub fn support(&self) -> PathBuf {
        self.0.join("Support")
    }

    pub fn caches(&self) -> PathBuf {
        self.0.join("Caches")
    }

    /// Where the script's `state <n>` writes.
    pub fn state_file(&self, n: &str) -> PathBuf {
        self.0.join(format!("state-{n}.json"))
    }

    /// The state the script wrote under `n`; a run stopped before that step fails the check.
    pub fn state(&self, n: &str) -> Value {
        let file = self.state_file(n);
        let text = std::fs::read_to_string(&file).unwrap_or_else(|_| panic!("state {n} never written: the run stopped before it\n{}", self.said()));
        serde_json::from_str(&text).unwrap()
    }

    /// The studio's stderr, for a failure's message.
    pub fn said(&self) -> String {
        let text = std::fs::read_to_string(self.0.join("stderr.txt")).unwrap_or_default();
        text.lines().rev().take(30).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n")
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// `names` written in the roll as 96 × 64 LinearRaw TIFFs, darker one after the other, each prepared as a negative.
pub fn roll(root: &Root, names: &[&str]) -> Vec<PathBuf> {
    let frames: Vec<PathBuf> = names.iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::linear_tiff(f, 96, 64, 1.0 - 0.2 * i as f32);
    }
    prepared(&frames);
    frames
}

/// The `frames` as Prepare the Roll leaves a roll of negatives, one reference written on each.
pub fn prepared(frames: &[impl AsRef<Path>]) {
    use oni_settings::{ConversionMode, Id, PipelineSettings, frame::RollReference, sidecar};
    let mut s = PipelineSettings::rest(ConversionMode::Negative, false);
    s.roll_reference = Some(RollReference { id: Id::new(), stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false, generic: false, sheet: false, plain: false, stock: None, kept: None });
    for path in frames {
        sidecar::write(&s, path.as_ref(), sidecar::WriteOptions::default()).unwrap();
    }
}

/// The studio run on the roll through `steps`, `quit` added, under `env` besides its folders; its exit checked.
pub fn run(root: &Root, steps: &[&str], env: &[(&str, &str)]) {
    launch(root, Some(&root.scans()), steps, env);
}

/// The studio launched as from the Finder, handed no folder, through `steps`.
pub fn run_bare(root: &Root, steps: &[&str]) {
    launch(root, None, steps, &[]);
}

/// The studio run on the roll through `steps`, its exit returned unchecked.
pub fn launched(root: &Root, steps: &[&str]) -> std::process::ExitStatus {
    spawned(root, Some(&root.scans()), steps, &[])
}

fn launch(root: &Root, folder: Option<&Path>, steps: &[&str], env: &[(&str, &str)]) {
    let status = spawned(root, folder, steps, env);
    assert!(status.success(), "the studio ended on {status}\n{}", root.said());
    let text = std::fs::read_to_string(root.0.join("stderr.txt")).unwrap_or_default();
    let off: Vec<&str> = text.lines().filter(|l| l.starts_with("whole points:")).collect();
    assert!(off.is_empty(), "lengths off the whole points\n{}", off.join("\n"));
}

fn spawned(root: &Root, folder: Option<&Path>, steps: &[&str], env: &[(&str, &str)]) -> std::process::ExitStatus {
    let state = |s: &str| s.strip_prefix("state ").map(|n| format!("state {}", root.state_file(n).display()));
    let mut script: Vec<String> = steps.iter().map(|s| state(s).unwrap_or_else(|| s.replace("{root}", &root.0.to_string_lossy()))).collect();
    script.push("quit".into());
    let err = std::fs::File::create(root.0.join("stderr.txt")).unwrap();
    // A home of its own, so no preference of the machine's former app is taken in at launch.
    let home = root.0.join("Home");
    std::fs::create_dir_all(&home).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_oni"));
    cmd.args(folder).env("ONI_SUPPORT", root.support()).env("ONI_CACHES", root.caches()).env("ONI_BACKGROUND", "1").env("HOME", home);
    cmd.env("ONI_LANGUAGE", "en").env("ONI_STUDIO_STEPS", script.join("; ")).stdout(Stdio::null()).stderr(err);
    // The size every flow's places were read at, the app's least being smaller.
    cmd.env("ONI_WINDOW", "1600x1000");
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("the studio launched");
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if start.elapsed() > LIMIT {
            let _ = child.kill();
            panic!("the studio ran past {LIMIT:?}\n{}", root.said());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// A photo's settings as its sidecar holds them.
/// A slider's value as `photo`'s sidecar keeps it.
pub fn kept(photo: &Path, id: &str) -> f64 {
    f64::from(oni_params::get(id).and_then(|p| p.slider()).expect("a slider").knob.get(&sidecar(photo)))
}

pub fn sidecar(photo: &Path) -> oni_settings::PipelineSettings {
    loaded(photo).settings
}

/// A photo's sidecar as read, its medal and versions with its settings.
pub fn loaded(photo: &Path) -> oni_settings::sidecar::Loaded {
    oni_settings::sidecar::read(photo, false).unwrap_or_else(|e| panic!("no sidecar for {}: {e:?}", photo.display()))
}

/// A number of a state, as f64.
pub fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}
