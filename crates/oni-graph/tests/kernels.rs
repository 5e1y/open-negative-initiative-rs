//! The kernels' machine code kept from one launch to the next, each launch a process of its own as the app's are.

use oni_graph::stages::{BoxBlur3, Gain};
use oni_graph::{Graph, Image};
use std::path::{Path, PathBuf};
use std::process::Command;

const FOLDER: &str = "ONI_TEST_KERNELS";

/// A launch: a render through two kernels, then what the driver compiled kept. Run by the check below alone.
#[test]
fn a_launch() {
    let Some(folder) = std::env::var_os(FOLDER) else { return };
    oni_graph::keep_kernels_in(folder.into());
    let Ok(mut g) = Graph::new() else { return };
    let pixels = vec![[0.25, 0.5, 0.75, 1.0]; 64 * 64];
    let source = g.upload(64, 64, &pixels).expect("upload");
    let image = Image::new(&source).then(Gain([2.0, 1.0, 1.0, 1.0])).then(BoxBlur3);
    let out = g.render(&image, image.extent(), None).expect("a render");
    assert!((out[32 * 64 + 32][0] - 0.5).abs() < 1e-6, "{:?}", out[32 * 64 + 32]);
    oni_graph::keep_kernels().expect("the kernels are kept");
}

fn launched(folder: &Path) -> Option<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    let ended = Command::new(std::env::current_exe().unwrap()).args(["--exact", "a_launch"]).env(FOLDER, folder).status().unwrap();
    assert!(ended.success(), "a launch ends well");
    let file = std::fs::read_dir(folder).ok()?.flatten().next()?.path();
    Some((file.clone(), std::fs::read(&file).unwrap(), std::fs::metadata(&file).unwrap().modified().unwrap()))
}

#[test]
fn a_launch_reads_what_the_last_one_compiled_and_mends_a_damaged_file() {
    let folder = std::env::temp_dir().join(format!("oni-kernels-launch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let Some((file, kept, written)) = launched(&folder) else {
        eprintln!("SKIPPED: no adapter whose driver leaves its kernels to the app");
        return;
    };
    let (_, again, unwritten) = launched(&folder).unwrap();
    assert!(again == kept && unwritten == written, "a launch that compiles nothing new writes nothing");
    // Twin: a file damaged is no kernel, so the launch compiles them again and writes them whole.
    let mut damaged = kept.clone();
    let middle = damaged.len() / 2;
    damaged[middle] ^= 0xff;
    std::fs::write(&file, &damaged).unwrap();
    let (_, mended, _) = launched(&folder).unwrap();
    assert!(mended != damaged && mended.len() == kept.len(), "{} bytes mended, {} kept", mended.len(), kept.len());
    let _ = std::fs::remove_dir_all(&folder);
}
