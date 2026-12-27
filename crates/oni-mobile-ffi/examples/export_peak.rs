//! `export_peak <folder> [raw|-] [jpeg|tiff] [photos] [edge]`: the memory each step of a digital photo's export holds, the GPU's
//! included where it is the software one, whose textures lie in the process as a phone's do; `-` makes a 47 MP mosaic.

use oni_mobile_ffi::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The process's memory now and the most it held since `reset`, in MB.
fn memory() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let of = |name: &str| status.lines().find_map(|l| l.strip_prefix(name)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) / 1024;
    (of("VmRSS:"), of("VmHWM:"))
}

fn reset() {
    let _ = std::fs::write("/proc/self/clear_refs", "5");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let folder = PathBuf::from(arg(0).expect("a folder of its own"));
    let jpeg = arg(2) != Some("tiff");
    let photos: usize = arg(3).and_then(|n| n.parse().ok()).unwrap_or(1);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("dcim")).expect("a folder");
    let one = match arg(1).filter(|r| *r != "-") {
        Some(raw) => {
            let to = folder.join("one").with_extension(Path::new(raw).extension().unwrap_or_default());
            std::fs::copy(raw, &to).expect("the RAW");
            to
        }
        None => {
            let to = folder.join("one.dng");
            oni_fixtures::dng::mosaic_dng_of(&to, 8368, 5584);
            to
        }
    };
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let shots: Vec<String> = (0..photos)
        .map(|i| {
            let shot = folder.join("dcim").join(format!("shot{i}")).with_extension(one.extension().unwrap_or_default());
            std::fs::hard_link(&one, &shot).expect("a photo");
            text(&shot)
        })
        .collect();
    let core = Core::new(text(&folder.join("support")), text(&folder.join("caches")), "en".into()).expect("an engine");
    core.warmed();
    let told = |name: &str, began: Instant| {
        let (now, most) = memory();
        println!("{name:<44} {:>7.1} s   {now:>6} MB now {most:>6} MB at most", began.elapsed().as_secs_f64());
        reset();
    };
    let began = Instant::now();
    told("the engine ready", began);
    core.open_photos(text(&folder.join("support").join("Photos")), shots).expect("the photos");
    core.stage(1080, 1920);
    core.ask_photo(0);
    core.open_photo(0).expect("a photo");
    core.set_film(Film::Digital).expect("a digital photo");
    core.set_stock("kodak-portra-400".into()).expect("its film");
    if let Some(edge) = arg(4) {
        core.choose("film.edge".into(), Some(edge.into())).expect("its edge");
    }
    core.render(1200, false).expect("its picture");
    core.flush();
    told("the photo open on its film", began);
    std::thread::sleep(Duration::from_secs(3));
    told("the hand at rest", began);
    core.ready_export();
    core.weigh((0..photos as u32).collect()).expect("its weight");
    // The slot is taken by the thread that readies the photo: a hand reads the screen before it presses.
    std::thread::sleep(Duration::from_secs(5));
    told("the export's screen open", began);
    let done = AtomicBool::new(false);
    let pressed = Instant::now();
    std::thread::scope(|scope| {
        if std::env::var_os("ONI_TRACE").is_some() {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    println!("  {:>6.2} s {:>6} MB  {:?}", pressed.elapsed().as_secs_f64(), memory().0, core.progress().stage);
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        }
        let out = core.export((0..photos as u32).collect(), jpeg, Some(text(&folder.join("out")))).expect("an export");
        done.store(true, Ordering::Relaxed);
        assert!(out.failure.is_none(), "{:?}", out.failure);
        println!("  {} files, stages {:.1?}", out.files.len(), out.seconds);
    });
    told("exported", began);
    std::thread::sleep(Duration::from_secs(1));
    told("two seconds after", began);
}
