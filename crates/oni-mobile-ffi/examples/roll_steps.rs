//! `roll_steps <folder> [frames] [raw] [seconds]`: what each gesture on an open roll costs its hand, from the call to its
//! answer, on `frames` photos of `folder`, all one 24 MP mosaic (`-`) or the file `raw`, its film chosen in `seconds`.

use oni_mobile_ffi::*;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().expect("a folder of its own"));
    let frames: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(38);
    let raw = args.next().filter(|r| r != "-").map(PathBuf::from);
    let chosen: u64 = args.next().and_then(|n| n.parse().ok()).unwrap_or(4);
    let roll = folder.join("roll");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&roll).expect("a folder");
    let one = folder.join("one.dng");
    match &raw {
        Some(raw) => drop(std::fs::copy(raw, &one).expect("the RAW")),
        None => oni_fixtures::dng::mosaic_dng_of(&one, 6048, 4032),
    }
    (0..frames).for_each(|i| std::fs::hard_link(&one, roll.join(format!("frame{i:02}.dng"))).expect("a photo"));
    let at = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let core = Core::new(at("support"), at("caches"), "en".into()).expect("an engine");
    let timed = |name: &str, run: &mut dyn FnMut()| {
        let at = Instant::now();
        run();
        println!("{name:<44} {:>8.1} ms", at.elapsed().as_secs_f64() * 1e3);
    };
    timed("the roll opened, never prepared", &mut || drop(core.open_roll(at("roll")).expect("a roll")));
    timed("its film asked", &mut || core.prepare_ahead(Film::Colour));
    // The hand looks through the stocks before it prepares the roll.
    std::thread::sleep(std::time::Duration::from_secs(chosen));
    timed("laid on its film", &mut || drop(core.prepare_generic("kodak-gold200".into()).expect("a roll")));
    core.ask_photo(1);
    timed("a photo opened, nothing kept", &mut || drop(core.open_photo(1).expect("a photo")));
    timed("its picture, developed", &mut || drop(core.render(1200, false).expect("a picture")));
    // A hand looks at the photo before it reaches for the base.
    std::thread::sleep(std::time::Duration::from_secs(2));
    timed("the base probed", &mut || drop(core.probe_base(0.5, 0.5)));
    timed("the base probed again beside", &mut || drop(core.probe_base(0.51, 0.5)));
    // The hand stands on the film before it picks it.
    std::thread::sleep(std::time::Duration::from_secs(1));
    timed("the base picked", &mut || drop(core.pick_base(0.51, 0.5).expect("a base")));
    timed("its panel read", &mut || drop(core.panel()));
    timed("the base picked again, never aimed at", &mut || drop(core.pick_base(0.52, 0.5).expect("a base")));
    timed("the pick undone", &mut || drop(core.undo()));
    timed("the pick redone", &mut || drop(core.redo()));
    core.ask_photo(2);
    timed("the next photo opened", &mut || drop(core.open_photo(2).expect("a photo")));
    timed("its picture, developed", &mut || drop(core.render(1200, false).expect("a picture")));
    core.ask_photo(3);
    timed("the one after", &mut || drop(core.open_photo(3).expect("a photo")));
    timed("its picture, developed", &mut || drop(core.render(1200, false).expect("a picture")));
    timed("a slider moved", &mut || drop(core.set_slider("lighting.exposure".into(), 0.6)));
    timed("the hand off it", &mut || core.end_gesture());
    timed("the roll measured", &mut || drop(core.measure_roll(Whites::Extremes).expect("its lights")));
    timed("its whites on its film", &mut || drop(core.set_whites(Whites::Film).expect("its film")));
    timed("its whites on its lights", &mut || drop(core.set_whites(Whites::Extremes).expect("its lights")));
    timed("a base picked on the roll measured", &mut || drop(core.pick_base(0.53, 0.5).expect("a base")));
    timed("the marks of its strip", &mut || drop(core.frames()));
    timed("the roll opened again", &mut || drop(core.open_roll(at("roll")).expect("a roll")));
}
