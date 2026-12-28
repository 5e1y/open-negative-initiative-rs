//! `session <folder> [rounds] [photos] [raw]`: the memory a long session holds, round after round over the same digital photos: each opened,
//! edited, walked away from and drawn on the grid; a round that holds more than the one before is a leak.

use oni_mobile_ffi::*;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The process's memory now, the software GPU's textures in it, and the most it held since the last look, in MB.
fn memory() -> (u64, u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let of = |name: &str| status.lines().find_map(|l| l.strip_prefix(name)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) / 1024;
    let seen = (of("VmRSS:"), of("RssShmem:"), of("VmHWM:"));
    let _ = std::fs::write("/proc/self/clear_refs", "5");
    seen
}

/// The GPU's pieces of memory, the largest first, each size with how many hold it: `ONI_TRACE=1` names what stays.
fn pieces() -> String {
    let maps = std::fs::read_to_string("/proc/self/smaps").unwrap_or_default();
    let mut sizes = std::collections::BTreeMap::<u64, usize>::new();
    let mut shared = false;
    for line in maps.lines() {
        match line.strip_prefix("Rss:") {
            Some(kb) if shared => *sizes.entry(kb.trim().trim_end_matches(" kB").parse::<u64>().unwrap_or(0) / 1024).or_default() += 1,
            Some(_) => {}
            None if line.contains('-') && !line.contains("kB") => shared = line.contains("memfd") || line.contains("/dev/shm") || line.contains("deleted"),
            None => {}
        }
    }
    sizes.iter().rev().filter(|(mb, _)| **mb > 0).map(|(mb, n)| format!("{n}×{mb}")).collect::<Vec<_>>().join(" ")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = PathBuf::from(args.first().expect("a folder of its own"));
    let count = |i: usize, rest: usize| args.get(i).and_then(|n| n.parse().ok()).unwrap_or(rest);
    let (rounds, photos) = (count(1, 4), count(2, 6));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("dcim")).expect("a folder");
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    let one = folder.join("one.dng");
    match args.get(3) {
        Some(raw) => drop(std::fs::copy(raw, &one).expect("the RAW")),
        None => oni_fixtures::dng::mosaic_dng_of(&one, 6048, 4032),
    }
    let shots: Vec<String> = (0..photos)
        .map(|i| {
            let shot = folder.join("dcim").join(format!("shot{i}.dng"));
            std::fs::hard_link(&one, &shot).expect("a photo");
            text(shot)
        })
        .collect();
    let core = Core::new(text(folder.join("support")), text(folder.join("caches")), "en".into()).expect("an engine");
    core.warmed();
    let began = Instant::now();
    let told = |name: &str| {
        let (now, textures, most) = memory();
        println!("{name:<28} {:>6.1} s {now:>6} MB now, {textures:>5} of them the GPU's {most:>6} MB at most", began.elapsed().as_secs_f64());
        if std::env::var_os("ONI_TRACE").is_some() {
            println!("  {}", pieces());
            println!("  {}", core.held().map(|(name, bytes)| format!("{name} {} MB", bytes >> 20)).join(", "));
        }
    };
    told("the engine ready");
    core.open_photos(text(folder.join("support").join("Photos")), shots).expect("the photos");
    core.stage(1080, 1920);
    for round in 0..rounds {
        for i in 0..photos as u32 {
            core.ask_photo(i);
            core.open_photo(i).expect("a photo");
            if round == 0 {
                core.set_film(Film::Digital).expect("a digital photo");
            }
            // Another film and exposure each round: what a render keeps by its settings would pile up.
            core.set_stock(["kodak-portra-400", "kodak-gold-200", "ilford-hp5"][(round + i as usize) % 3].into()).expect("its film");
            for step in 0..4 {
                core.set_slider("lighting.exposure".into(), step as f32 * 0.1 + round as f32 * 0.01).expect("a slider");
                core.render(1080, false).expect("a picture");
            }
            core.flush();
            core.thumbnail(i, 480).expect("a tile");
        }
        std::thread::sleep(Duration::from_secs(1));
        told(&format!("round {}", round + 1));
    }
    core.detach();
    std::thread::sleep(Duration::from_millis(500));
    told("Home");
    core.in_view(false);
    core.trim(false);
    told("hidden");
    core.trim(true);
    std::thread::sleep(Duration::from_millis(500));
    told("cached");
}
