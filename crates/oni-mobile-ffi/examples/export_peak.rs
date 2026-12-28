//! `export_peak <folder> [raw|-] [jpeg|tiff] [photos] [edge|-] [stock]`: the memory each step of a digital photo's export holds, the GPU's
//! included where it is the software one, whose textures lie in the process as a phone's do; `-` makes a 47 MP mosaic.

use oni_mobile_ffi::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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

/// The most the GPU's allocator reserved and lent since the last call, in MB: a phone counts a room whole, touched or not.
static RESERVED: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

fn watch_reserved() {
    std::thread::spawn(|| {
        let Ok(gpu) = oni_graph::gpu() else { return };
        loop {
            if let Some(r) = gpu.device.generate_allocator_report() {
                RESERVED[0].fetch_max(r.total_reserved_bytes >> 20, Ordering::Relaxed);
                RESERVED[1].fetch_max(r.total_allocated_bytes >> 20, Ordering::Relaxed);
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    });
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
            let side = |name: &str, usual: usize| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual);
            oni_fixtures::dng::mosaic_dng_of(&to, side("ONI_WIDE", 8368), side("ONI_TALL", 5584));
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
    watch_reserved();
    let told = |name: &str, began: Instant| {
        let (now, most) = memory();
        let [reserved, lent] = [0, 1].map(|i| RESERVED[i].swap(0, Ordering::Relaxed));
        println!("{name:<44} {:>7.1} s   {now:>6} MB now {most:>6} MB at most, GPU {reserved} reserved, {lent} lent", began.elapsed().as_secs_f64());
        reset();
    };
    let began = Instant::now();
    told("the engine ready", began);
    core.open_photos(text(&folder.join("support").join("Photos")), shots).expect("the photos");
    core.stage(1080, 1920);
    core.ask_photo(0);
    core.open_photo(0).expect("a photo");
    core.set_film(Film::Digital).expect("a digital photo");
    core.set_stock(arg(5).unwrap_or("kodak-portra-400").into()).expect("its film");
    if let Some(edge) = arg(4).filter(|e| *e != "-") {
        core.choose("film.edge".into(), Some(edge.into())).expect("its edge");
    }
    if let Some(at) = std::env::var("ONI_HALO").ok().and_then(|v| v.parse().ok()) {
        core.begin_gesture();
        core.set_slider("film.halation".into(), at).expect("its halation");
        core.end_gesture();
    }
    core.render(1200, false).expect("its picture");
    core.flush();
    told("the photo open on its film", began);
    std::thread::sleep(Duration::from_secs(3));
    told("the hand at rest", began);
    core.weigh((0..photos as u32).collect()).expect("its weight");
    core.ready_export();
    // The slot is taken by the thread that readies the photo: a hand reads the screen before it presses.
    std::thread::sleep(Duration::from_secs(5));
    told("the export's screen open", began);
    if std::env::var_os("ONI_TRACE").is_some() {
        println!("  {}", core.held().map(|(name, bytes)| format!("{name} {} MB", bytes >> 20)).join(", "));
    }
    let done = AtomicBool::new(false);
    let pressed = Instant::now();
    std::thread::scope(|scope| {
        if std::env::var_os("ONI_TRACE").is_some() {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    let gpu = oni_graph::gpu().ok().and_then(|g| g.device.generate_allocator_report());
                    let (reserved, lent) = gpu.map_or((0, 0), |r| (r.total_reserved_bytes >> 20, r.total_allocated_bytes >> 20));
                    println!("  {:>6.2} s {:>6} MB, GPU {reserved} reserved {lent} lent  {:?}", pressed.elapsed().as_secs_f64(), memory().0, core.progress().stage);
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
