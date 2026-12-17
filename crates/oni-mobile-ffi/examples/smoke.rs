//! The phone's flow on a folder of RAWs, on the host: open, Prepare, open a photo, its panel, a render, an export.

use oni_mobile_ffi::*;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (folder, out) = (&args[1], std::path::Path::new(&args[2]));
    let t = Instant::now();
    let core = Core::new(
        out.join("support").to_string_lossy().into(),
        out.join("caches").to_string_lossy().into(),
        "fr".into(),
    )
    .unwrap();
    let roll = core.open_roll(folder.clone()).unwrap();
    println!(
        "roll {} {:?} {:?} ({:?})",
        roll.name,
        roll.photos,
        roll.prepared,
        t.elapsed()
    );
    let brands = core.stocks(Film::Colour);
    println!(
        "{} brands, first {} {:?}",
        brands.len(),
        brands[0].name,
        brands[0].stocks.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    let flat = roll
        .photos
        .iter()
        .position(|p| p.starts_with("flat"))
        .map(|i| i as u32);
    core.set_flat(flat).unwrap();
    let p = core.prepare_picture(0, Film::Colour, 800).unwrap();
    println!(
        "prepare picture {}x{} ({:?})",
        p.width,
        p.height,
        t.elapsed()
    );
    let stock = core.default_stock(Film::Colour).unwrap();
    let n = core
        .prepare(
            Film::Colour,
            stock,
            Window {
                x: 0.08,
                y: 0.08,
                width: 0.84,
                height: 0.84,
            },
        )
        .unwrap();
    println!("prepared {n} ({:?})", t.elapsed());
    let photo = core.open_photo(0).unwrap();
    println!(
        "open {} awaiting base {} ({:?})",
        photo.name,
        photo.awaiting_base,
        t.elapsed()
    );
    let write = |name: &str, p: &Picture| {
        let mut ppm = format!("P6 {} {} 255\n", p.width, p.height).into_bytes();
        ppm.extend(p.rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]));
        std::fs::write(out.join(name), ppm).unwrap();
    };
    write("opened.ppm", &core.render(1600, false).unwrap());
    let photo = core.skip_base().unwrap();
    println!("skipped: awaiting {}", photo.awaiting_base);
    for b in core.panel().unwrap() {
        println!("[{}] {}", b.tab, b.name);
        for c in b.controls {
            match c {
                Control::Slider {
                    id,
                    label,
                    position,
                    readout,
                    keys,
                    ..
                } => println!(
                    "  slider {id} {label} {position:.3} {readout} {:?}",
                    keys.iter().map(|k| (&k.id, k.pressed)).collect::<Vec<_>>()
                ),
                Control::Choice {
                    id,
                    label,
                    options,
                    chosen,
                    ..
                } => println!(
                    "  choice {id} {label} {} options, {chosen:?}",
                    options.len()
                ),
                Control::Switch { id, label, on, .. } => println!("  switch {id} {label} {on}"),
                Control::Keys { id, label, keys } => println!(
                    "  keys {id} {label} {:?}",
                    keys.iter().map(|k| (&k.id, k.pressed)).collect::<Vec<_>>()
                ),
            }
        }
    }
    let r = core.render(1600, false).unwrap();
    write("render.ppm", &r);
    println!("render {}x{} ({:?})", r.width, r.height, t.elapsed());
    core.press("balance.original".into()).unwrap();
    core.begin_gesture();
    core.set_slider("lighting.exposure".into(), 0.6).unwrap();
    core.end_gesture();
    write("edited.ppm", &core.render(1600, false).unwrap());
    write("compare.ppm", &core.render(1600, true).unwrap());
    let ph = core.photo().unwrap();
    println!(
        "undo {} redo {} ({:?})",
        ph.can_undo,
        ph.can_redo,
        t.elapsed()
    );
    core.open_photo(2).unwrap();
    write("second.ppm", &core.render(1600, false).unwrap());
    core.press("balance.soft".into()).unwrap();
    core.press("balance.original".into()).unwrap();
    write("second_original.ppm", &core.render(1600, false).unwrap());
    write("thumb.ppm", &core.thumbnail(1, 300).unwrap());
    let to = core.export(vec![0], true).unwrap();
    println!("exported to {to} ({:?})", t.elapsed());
}
