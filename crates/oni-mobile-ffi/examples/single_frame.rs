//! A photo prepared alone against the same photo prepared with its roll, on the host: each frame of `points` (a line
//! `name x y`, the bare film's place as fractions of the photo) developed both ways inside one window on the generic
//! colour negative, the film base picked by hand at that place, written as `roll/<name>.ppm` and `one/<name>.ppm`.

use oni_mobile_ffi::*;
use std::path::{Path, PathBuf};

const WINDOW: Window = Window { x: 0.06, y: 0.07, width: 0.88, height: 0.81 };
const SIDE: u32 = 1200;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (source, points, out) = (Path::new(&args[1]), &args[2], PathBuf::from(&args[3]));
    let frames: Vec<(String, f64, f64)> = std::fs::read_to_string(points)
        .unwrap()
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some((w.next()?.to_owned(), w.next()?.parse().ok()?, w.next()?.parse().ok()?))
        })
        .collect();
    let file = |name: &str| source.join(format!("{name}.RW2"));
    // Links, so every sidecar the engine writes lands beside them and the originals stay untouched.
    let folder = |dir: &Path, names: &[&str]| {
        std::fs::create_dir_all(dir).unwrap();
        for n in names {
            let link = dir.join(format!("{n}.RW2"));
            if !link.exists() {
                std::os::unix::fs::symlink(file(n), link).unwrap();
            }
        }
    };
    let write = |path: PathBuf, p: &Picture| {
        let mut ppm = format!("P6 {} {} 255\n", p.width, p.height).into_bytes();
        ppm.extend(p.rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, ppm).unwrap();
    };
    let core = |tag: &str| Core::new(out.join(tag).join("support").to_string_lossy().into(), out.join(tag).join("caches").to_string_lossy().into(), "en".into()).unwrap();
    let stock = || "generic-color-negative".to_owned();
    // `original`: both ways again with the balance at rest, into `orig_roll/` and `orig_one/`.
    if args.get(4).is_some_and(|a| a == "original") {
        for (n, _, _) in &frames {
            for (dir, to) in [(out.join("folders/roll"), "orig_roll"), (out.join(format!("folders/one.measured/{n}")), "orig_one")] {
                let c = core("orig-engine");
                let r = c.open_roll(dir.to_string_lossy().into()).unwrap();
                let i = r.photos.iter().position(|p| p.starts_with(n.as_str())).unwrap() as u32;
                c.ask_photo(i);
                c.open_photo(i).unwrap();
                c.press("balance.original".into()).unwrap();
                write(out.join(format!("{to}/{n}.ppm")), &c.render(SIDE, false).unwrap());
                drop(c);
                let _ = std::fs::remove_dir_all(out.join("orig-engine/caches"));
            }
        }
        return;
    }
    // `render`: each frame alone developed again as its sidecar now stands, into `again/`; `render original` with the balance at rest.
    if args.get(4).is_some_and(|a| a == "render") {
        for (n, _, _) in &frames {
            let c = core("one-engine");
            c.open_roll(out.join(format!("folders/one/{n}")).to_string_lossy().into()).unwrap();
            c.ask_photo(0);
            c.open_photo(0).unwrap();
            if args.get(5).is_some_and(|a| a == "original") {
                c.press("balance.original".into()).unwrap();
            }
            write(out.join(format!("again/{n}.ppm")), &c.render(SIDE, false).unwrap());
            drop(c);
            let _ = std::fs::remove_dir_all(out.join("one-engine/caches"));
        }
        return;
    }

    // The roll: every frame measured together, the base picked once on the first frame's bare film.
    let names: Vec<&str> = frames.iter().map(|(n, _, _)| n.as_str()).collect();
    let dir = out.join("folders/roll");
    folder(&dir, &names);
    let c = core("roll-engine");
    let roll = c.open_roll(dir.to_string_lossy().into()).unwrap();
    c.set_flat(None).unwrap();
    println!("roll: prepared {}", c.prepare(Film::Colour, stock(), WINDOW).unwrap());
    let at = |n: &str| roll.photos.iter().position(|p| p.starts_with(n)).unwrap() as u32;
    let (first, x, y) = &frames[0];
    c.ask_photo(at(first));
    c.open_photo(at(first)).unwrap();
    let picked = c.pick_base(*x, *y).unwrap();
    println!("roll: base picked, awaiting {}", picked.awaiting_base);
    for (n, _, _) in &frames {
        c.ask_photo(at(n));
        c.open_photo(at(n)).unwrap();
        write(out.join(format!("roll/{n}.ppm")), &c.render(SIDE, false).unwrap());
    }
    drop(c);
    let _ = std::fs::remove_dir_all(out.join("roll-engine/caches"));

    // Each frame alone: its own roll of one, its own base picked on its own bare film.
    for (n, x, y) in &frames {
        let dir = out.join(format!("folders/one/{n}"));
        folder(&dir, &[n.as_str()]);
        let c = core("one-engine");
        c.open_roll(dir.to_string_lossy().into()).unwrap();
        c.set_flat(None).unwrap();
        match c.prepare(Film::Colour, stock(), WINDOW) {
            Ok(_) => {
                c.ask_photo(0);
                c.open_photo(0).unwrap();
                c.pick_base(*x, *y).unwrap();
                write(out.join(format!("one/{n}.ppm")), &c.render(SIDE, false).unwrap());
                println!("one {n}: done");
            }
            Err(e) => println!("one {n}: refused {e:?} {:?}", c.prepare_failure()),
        }
        drop(c);
        let _ = std::fs::remove_dir_all(out.join("one-engine/caches"));
    }
}
