//! A photo's unit moves with its sidecar held: a write asked meanwhile lands before it or after it, never between the
//! sidecar's move and the photo's.

use super::*;
use oni_settings::sidecar::writer::{Outcome, Snapshot, land};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// A write of `original` asked on a thread of its own, its outcome sent once it lands or is refused.
fn asked(original: &str, outcomes: &mpsc::Sender<(String, Outcome)>) -> std::thread::JoinHandle<()> {
    let settings = PipelineSettings { density: 0.4, ..PipelineSettings::default() };
    let snapshot = Snapshot::new(original.into(), settings);
    let (said, name) = (outcomes.clone(), original.to_owned());
    std::thread::spawn(move || said.send((name, land(&snapshot))).unwrap())
}

#[test]
fn a_write_asked_while_its_photo_moves_leaves_no_sidecar_behind() {
    let scratch = Scratch::new("roll-folder-held");
    let root = root(&scratch);
    let (a, b) = (paths::join(&root, "a.tif"), paths::join(&root, "b.tif"));
    touch(&a, b"a photo");
    touch(&b, b"a photo that stays");
    sidecar::write(&PipelineSettings::default(), Path::new(&a), WriteOptions::default()).unwrap();
    let roll = paths::join(&root, "Roll");
    std::fs::create_dir_all(&roll).unwrap();
    let units = plan_units(std::slice::from_ref(&a), &roll);
    let (outcomes, heard) = mpsc::channel::<(String, Outcome)>();
    let (heard, threads) = (Arc::new(Mutex::new(heard)), Arc::new(Mutex::new(Vec::new())));
    // Once a's sidecar has moved, a write of a and one of b are asked, each given 300 ms to land before a moves.
    let (listen, started, moving, staying) = (heard.clone(), threads.clone(), a.clone(), b.clone());
    let rename = move |from: &Path, to: &Path| -> io::Result<()> {
        std::fs::rename(from, to)?;
        if from == sidecar::url_for(Path::new(&moving)) {
            started.lock().unwrap().extend([asked(&moving, &outcomes), asked(&staying, &outcomes)]);
            let early: Vec<_> = (0..2).map_while(|_| listen.lock().unwrap().recv_timeout(Duration::from_millis(300)).ok()).collect();
            assert_eq!(early.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), [staying.as_str()], "only the write of a photo not moving lands");
        }
        Ok(())
    };
    let carried = carry(&units, &rename);
    assert_eq!((carried.made.len(), carried.stayed), (1, Vec::new()));
    std::mem::take(&mut *threads.lock().unwrap()).into_iter().for_each(|t| t.join().unwrap());
    let late = heard.lock().unwrap().recv().unwrap();
    assert_eq!(late, (a.clone(), Outcome::Away), "the write of a waited for its unit, then found it gone");
    assert!(!exists(&side(&a)), "no sidecar left behind the photo");
    // Twin: the photo that stays took its write at once.
    assert!(exists(&side(&b)));
}
