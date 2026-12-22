//! The picture found on scans drawn of every format, and on real ones.

use super::*;

/// A scan `w` by `h`: the opaque holder `held` pixels in, the bare film `rebate` more, perforated along its length,
/// then `scene` of each pixel's place in the picture.
fn scan(w: usize, h: usize, held: usize, rebate: usize, scene: impl Fn(f32, f32) -> [f32; 3]) -> Vec<[f32; 3]> {
    const FILM: [f32; 3] = [0.6, 0.26, 0.18];
    let inside = |v: usize, all: usize, by: usize| v >= by && v < all - by;
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            if !(inside(x, w, held) && inside(y, h, held)) {
                return [0.001; 3];
            }
            if !(inside(x, w, held + rebate) && inside(y, h, held + rebate)) {
                let punched = !inside(y, h, held + rebate / 2) && x % 40 < 14;
                return if punched { [1.0; 3] } else { FILM };
            }
            let all = held + rebate;
            let d = scene((x - all) as f32 / (w - 2 * all) as f32, (y - all) as f32 / (h - 2 * all) as f32);
            [0, 1, 2].map(|c| FILM[c] * 10f32.powf(-d[c]))
        })
        .collect()
}

fn edges(r: Rect) -> [f64; 4] {
    [r.x, r.y, 1.0 - r.x - r.width, 1.0 - r.y - r.height]
}

#[test]
fn the_window_stands_just_inside_the_picture_clear_of_the_holder_and_the_film_s_edge() {
    let (w, h) = (640, 430);
    let bright = scan(w, h, 12, 16, |x, y| [0.3 + 0.8 * x, 0.3 + 0.8 * y, 0.5 + 0.5 * x * y]);
    let found = edges(picture(&bright, w, h).expect("a film's edges"));
    for (got, all) in found.into_iter().zip([w, h, w, h]) {
        let edge = 28.0 / all as f64;
        assert!(got > edge && got < edge + 0.025, "{found:?} for {edge}");
    }
    // Twin: the holder and the bare film alone out of the way, the window stands on them.
    let nothing = scan(w, h, 0, 0, |x, y| [0.3 + 0.8 * x, 0.3 + 0.8 * y, 0.5 + 0.5 * x * y]);
    assert!(picture(&nothing, w, h).is_none_or(|r| edges(r)[0] < 28.0 / w as f64), "a scan cropped to its picture has no edge to find");
}

/// A night photo's edges are as clear as the bare film: the window clears the holder and the perforations, and a lit
/// room inside the picture is no edge of it.
#[test]
fn a_night_photo_s_window_clears_the_holder_and_a_lit_room_in_it_is_no_edge() {
    let (w, h) = (640, 430);
    let lit = |from: f32| scan(w, h, 12, 16, move |x, y| if (from..1.0 - from).contains(&x) && (from..1.0 - from).contains(&y) { [1.0; 3] } else { [0.0; 3] });
    let found = edges(picture(&lit(0.25), w, h).expect("a film's edges"));
    assert!(found.iter().zip([w, h, w, h]).all(|(got, all)| *got > 13.0 / all as f64 && *got < 0.08), "{found:?}");
    // Twin: the same room up to the picture's edge is its edge.
    let edge = edges(picture(&lit(0.0), w, h).unwrap());
    assert!(edge.iter().zip(&found).all(|(a, b)| a >= b) && edge[0] > 28.0 / w as f64, "{edge:?}");
}

/// Real scans where `ONI_RAW_DIR` names a folder of negatives: no window holds a pixel of the holder.
#[test]
fn no_real_scan_s_window_holds_its_holder() {
    let Some(dir) = std::env::var_os("ONI_RAW_DIR") else { return eprintln!("SKIPPED: no ONI_RAW_DIR") };
    let paths: Vec<String> = std::fs::read_dir(dir).unwrap().filter_map(Result::ok).map(|e| e.path().to_string_lossy().into_owned()).filter(|p| !p.ends_with(".json")).collect();
    let dark = |p: &String, r: Rect| {
        let (rgba, w, h) = crate::preview::preview(Path::new(p), SIDE, Screen::Srgb, &Geometry::default())?;
        let inside = |v: usize, all: usize, from: f64, size: f64| (from..from + size).contains(&((v as f64 + 0.5) / all as f64));
        let seen: Vec<bool> = (0..w * h).filter(|i| inside(i % w, w, r.x, r.width) && inside(h - 1 - i / w, h, r.y, r.height)).map(|i| rgba[i * 4..i * 4 + 3].iter().all(|c| *c < 12)).collect();
        Some(seen.iter().filter(|d| **d).count() as f64 / seen.len() as f64)
    };
    let read: Vec<_> = each(&paths, |p| super::read(Path::new(p), &Geometry::default()).and_then(|r| Some((r, dark(p, r)?, dark(p, Rect::UNIT)?)))).into_iter().flatten().collect();
    assert!(read.len() * 10 >= paths.len() * 9, "{} of {} scans", read.len(), paths.len());
    assert!(read.iter().all(|(r, held, _)| *held < 0.01 && r.width > 0.75 && r.height > 0.75), "{read:?}");
    // Twin: the whole scan holds it.
    assert!(read.iter().filter(|(_, _, whole)| *whole > 0.02).count() * 2 > read.len());
    let photos: Vec<_> = paths.into_iter().map(|p| (p, Geometry::default())).collect();
    let roll = window_over(&photos).expect("the roll's window");
    assert!(roll.width > 0.75 && roll.height > 0.75, "{roll:?}");
}

/// A scan `w` by `h` of a frame `size` in its middle on a strip of film, `rebate` of bare film along it and between its
/// frames: a holder masks it, a bare lamp lights it all round, or its neighbours show on both sides.
fn strip((w, h): (usize, usize), size: (usize, usize), rebate: usize, round: Round) -> Vec<[f32; 3]> {
    const FILM: [f32; 3] = [0.6, 0.26, 0.18];
    let (left, top) = ((w - size.0) / 2, (h - size.1) / 2);
    let past = |v: usize, from: usize, size: usize| from.saturating_sub(v).max((v + 1).saturating_sub(from + size));
    (0..w * h)
        .map(|i| {
            let (x, y) = (past(i % w, left, size.0), past(i / w, top, size.1));
            let shown = y == 0 && (x == 0 || round == Round::Neighbours && x > rebate);
            let film = y <= rebate && (x <= rebate || round == Round::Neighbours);
            match (shown, film) {
                (true, _) => {
                    let d = [0.3 + (i % w) as f32 / w as f32, 0.4 + (i / w) as f32 / h as f32, 0.6];
                    [0, 1, 2].map(|c| FILM[c] * 10f32.powf(-d[c]))
                }
                (_, true) => FILM,
                _ if round == Round::Lamp => [1.0; 3],
                _ => [0.001; 3],
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Round {
    Mask,
    Lamp,
    Neighbours,
}

/// Every camera's frame on a 3:2 scan, whatever stands round it: the window lies in the one in the middle.
#[test]
fn every_format_s_picture_is_found_on_a_scan_of_another() {
    let scan = (640, 427);
    for (name, long, tall) in [("6x7", 1.24, 360), ("6x6", 1.0, 370), ("645", 1.35, 350), ("half", 0.74, 370), ("6x9", 1.5, 340), ("xpan", 2.7, 210), ("6x17", 3.0, 190)] {
        let size = ((long * tall as f64) as usize, tall);
        for round in [Round::Mask, Round::Lamp, Round::Neighbours] {
            let found = edges(picture(&strip(scan, size, 12, round), scan.0, scan.1).unwrap_or_else(|| panic!("{name}, {round:?}: none")));
            let frame = [(scan.0 - size.0) as f64 / 2.0 / scan.0 as f64, (scan.1 - size.1) as f64 / 2.0 / scan.1 as f64];
            let within = |k: usize| found[k] > frame[k % 2] - 0.002 && found[k] < frame[k % 2] + 0.05;
            assert!((0..4).all(within), "{name}, {round:?}: {found:?} for {frame:?}");
        }
    }
    // Twin: a window the scan's own edges place holds the holder beside a 6x7.
    let blind = edges(proposal(Rect::UNIT, false));
    assert!(blind[0] < (640.0 - 446.0) / 2.0 / 640.0, "{blind:?}");
}

/// A painting on a clear wall inside a photo: no picture lies past the wall, so it is no film between two frames.
#[test]
fn a_clear_wall_round_a_painting_parts_no_frames() {
    let (w, h) = (640, 430);
    let hung = |x: f32, y: f32| if (0.3..0.7).contains(&x) && (0.1..0.9).contains(&y) { [0.8, 0.7, 0.6] } else { [0.0; 3] };
    let found = picture(&scan(w, h, 12, 16, hung), w, h).expect("a film's edges");
    assert!(found.width > 0.8, "{found:?}");
    // Twin: the same clear band with a picture past it parts two.
    let parted = |x: f32, _: f32| if (0.24..0.27).contains(&x) || (0.73..0.76).contains(&x) { [0.0; 3] } else { [0.8, 0.7, 0.6] };
    let one = picture(&scan(w, h, 12, 16, parted), w, h).expect("a film's edges");
    assert!(one.width < 0.5, "{one:?}");
}
