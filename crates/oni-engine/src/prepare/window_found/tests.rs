//! The picture found on scans drawn of every kind of film, kept once read, and put right by its roll.

use super::picture::Scan;
use super::*;

const HOLDER: [f32; 3] = [0.02; 3];

/// What a scan is of: the film's bare border, and how light and shade of the scene lie on it.
#[derive(Clone, Copy)]
enum Film {
    Colour,
    Grey,
    Slide,
}

impl Film {
    fn bare(self) -> [f32; 3] {
        match self {
            Film::Colour => [0.86, 0.62, 0.47],
            Film::Grey => [0.8; 3],
            Film::Slide => [0.05, 0.045, 0.05],
        }
    }

    /// A scene of uneven patches and grain, at `x` and `y`.
    fn scene(self, x: usize, y: usize) -> [f32; 3] {
        let wave = |a: f32, b: f32, c: f32| 0.5 + 0.3 * (x as f32 / a + c).sin() * (y as f32 / b + c).cos() + 0.15 * ((x * y) as f32 / 900.0 + c).sin();
        let grain = ((x * 7919 + y * 104_729) % 97) as f32 / 97.0 * 0.03;
        let light = [wave(37.0, 29.0, 0.3), wave(41.0, 23.0, 0.9), wave(31.0, 43.0, 1.7)];
        [0, 1, 2].map(|c| match self {
            Film::Slide => 0.15 + 0.8 * light[c] + grain,
            _ => self.bare()[c] * (0.85 - 0.6 * light[if matches!(self, Film::Grey) { 0 } else { c }]) + grain,
        })
    }
}

/// A scan `w` by `h` of `film`: the `frames` it shows, left, top, right and bottom in pixels, on the bare film that
/// `opening`, the holder's, leaves in view, perforated along the top and the bottom where `perforated`.
fn drawn(film: Film, (w, h): (usize, usize), opening: [usize; 4], frames: &[[usize; 4]], perforated: bool) -> Scan {
    let within = |[l, t, r, b]: [usize; 4], x: usize, y: usize| (l..r).contains(&x) && (t..b).contains(&y);
    let pixel = |i: usize| {
        let (x, y) = (i % w, i / w);
        let hole = |from: usize| (from..from + 28).contains(&y) && x % 50 < 20;
        match () {
            () if !within(opening, x, y) => HOLDER,
            () if frames.iter().any(|f| within(*f, x, y)) => film.scene(x, y),
            () if perforated && (hole(opening[1] + 12) || hole(opening[3] - 40)) => [1.0; 3],
            () => film.bare(),
        }
    };
    Scan { pixels: (0..w * h).map(pixel).collect(), w, h }
}

/// The farthest a side of `found` lies from `frame`'s, a share of the picture.
fn off(found: [f64; 4], frame: [usize; 4], scan: &Scan) -> f64 {
    let size = [frame[2] - frame[0], frame[3] - frame[1]].map(|v| v as f64);
    let all = [scan.w, scan.h].map(|v| v as f64);
    (0..4).map(|s| (found[s] * all[s % 2] - frame[s] as f64).abs() / size[s % 2]).fold(0.0, f64::max)
}

#[test]
fn a_picture_is_found_on_its_edges_whatever_the_film_and_what_stands_round_it() {
    let whole = [0, 0, 640, 430];
    let frame = [44, 60, 596, 370];
    let cases = [
        ("colour in a holder", drawn(Film::Colour, (640, 430), [20, 40, 620, 390], &[frame], false), frame),
        ("grey in a holder", drawn(Film::Grey, (640, 430), [20, 40, 620, 390], &[frame], false), frame),
        ("a slide in its black border", drawn(Film::Slide, (640, 430), whole, &[frame], false), frame),
        ("perforations in view", drawn(Film::Colour, (640, 520), [0, 20, 640, 500], &[[56, 86, 584, 434]], true), [56, 86, 584, 434]),
        ("a neighbour on each side", drawn(Film::Colour, (640, 300), [0, 20, 640, 280], &[[0, 34, 126, 266], [146, 34, 494, 266], [514, 34, 640, 266]], false), [146, 34, 494, 266]),
        ("cropped to its picture", drawn(Film::Colour, (640, 430), whole, &[whole], false), whole),
        ("upright", drawn(Film::Colour, (430, 640), [40, 20, 390, 620], &[[60, 44, 370, 596]], false), [60, 44, 370, 596]),
    ];
    for (what, scan, frame) in &cases {
        let found = picture::found(scan, None);
        assert!(off(found, *frame, scan) < 0.015, "{what}: {found:?}, {:.3} off", off(found, *frame, scan));
    }
    // Twin: the opening of the holder, bare film in it, is not the picture.
    let (_, scan, _) = &cases[0];
    assert!(off(picture::found(scan, None), [20, 40, 620, 390], scan) > 0.03);
}

/// Two half frames that all but touch read as one picture by their outline, and as one frame of their format once it is told.
#[test]
fn a_format_told_parts_two_frames_read_as_one() {
    let two = [[40, 40, 318, 410], [322, 40, 600, 410]];
    let scan = drawn(Film::Colour, (640, 450), [10, 20, 630, 430], &two, false);
    let told = picture::found(&scan, Some(4.0 / 3.0));
    assert!(two.iter().any(|f| off(told, *f, &scan) < 0.02), "{told:?}");
    // Twin: told they are one frame of 3:2, neither half is found.
    let wrong = picture::found(&scan, Some(1.5));
    assert!(two.iter().all(|f| off(wrong, *f, &scan) > 0.02), "{wrong:?}");
}

fn read_as(sides: [f64; 4]) -> Read {
    Read { sides, shape: 1.5 }
}

#[test]
fn a_roll_puts_right_the_photo_it_disagrees_with() {
    let right = |by: f64| [0.05 + by, 0.06, 0.95 + by, 0.94];
    // The last reads its left side deep in a dark scene, the one before is upright, its top where the others have a side.
    let upright = Read { sides: [0.06, 0.05, 0.94, 0.95], shape: 1.0 / 1.5 };
    let mut reads: Vec<Read> = [0.0, 0.002, -0.003, 0.001].map(|by| read_as(right(by))).to_vec();
    reads.extend([upright, read_as([0.3, 0.06, 0.952, 0.94])]);
    let agreed = agree::agreed(&reads);
    let near = |a: [f64; 4], b: [f64; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.004);
    assert!(near(agreed[5], [0.052, 0.06, 0.952, 0.94]), "{:?}", agreed[5]);
    assert!((0..5).all(|i| near(agreed[i], reads[i].sides)), "those read right stay: {agreed:?}");
    // Twin: two photos say nothing of each other.
    let two = [reads[0], reads[5]];
    assert_eq!(agree::agreed(&two), two.map(|r| r.sides));
}

/// The holder's opening, taken for the picture on as many dark photos as read it right, makes no camera's frame: it loses.
#[test]
fn a_roll_keeps_the_length_that_makes_a_frame() {
    let (right, opening) = ([0.05, 0.05, 0.95, 0.95], [0.01, 0.05, 0.99, 0.95]);
    let reads = |right| [read_as(right), read_as(opening), read_as(right), read_as(opening)];
    let near = |a: [f64; 4], b: [f64; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.004);
    let agreed = agree::agreed(&reads(right));
    assert!(agreed.iter().all(|r| near(*r, right)), "{agreed:?}");
    // Twin: where neither length makes a frame, the longer one stands.
    let cut = [0.08, 0.05, 0.92, 0.95];
    assert!(!near(agree::agreed(&reads(cut))[1], cut));
}

/// A photo is found once for a format, kept without its networks run again; a photo misread is put right by the readings its
/// roll keeps, the photos not read yet left unread.
#[test]
fn a_reading_is_kept_and_the_roll_s_put_right_a_photo_misread() {
    let dir = std::env::temp_dir().join(format!("oni-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let photos: Vec<String> = (0..5).map(|i| dir.join(format!("P{i}.png")).to_string_lossy().into_owned()).collect();
    photos.iter().for_each(|p| image::RgbImage::from_pixel(60, 40, image::Rgb([90, 60, 40])).save(p).unwrap());
    let kept_in = dir.join("kept");
    let at = Some(kept_in.as_path());
    let lay = |i: usize, sides: [f64; 4]| {
        let print = print(&photos[i], &Geometry::default(), None);
        kept_beside(at, &FOUND, &photos[i], print, || Some((sides, 1.5))).expect("kept");
    };
    let g = Geometry::default();
    let scanned = Scanned { photos: Arc::new(photos.clone()), format: None };
    lay(0, [0.3, 0.1, 0.9, 0.9]);
    let alone = scanned.window_in(at, &photos[0], &g);
    assert!((alone.x - 0.3).abs() < 1e-9, "read off what was kept: {alone:?}");
    (1..4).for_each(|i| lay(i, [0.1, 0.1, 0.9, 0.9]));
    let together = scanned.window_in(at, &photos[0], &g);
    assert!((together.x - 0.1).abs() < 1e-9 && (together.width - 0.8).abs() < 1e-9, "{together:?}");
    assert!(kept(at, &photos[4], None).is_none(), "a photo not read yet is left unread");
    // Twins: a format told is another reading, and so is a photo rewritten.
    assert!(kept(at, &photos[1], Some(1.5)).is_none());
    image::RgbImage::from_pixel(66, 40, image::Rgb([90, 60, 40])).save(&photos[1]).unwrap();
    assert!(kept(at, &photos[1], None).is_none() && kept(at, &photos[2], None).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A window found on the scan stands on its picture however the photo is turned and mirrored.
#[test]
fn a_window_turns_with_its_photo() {
    let dir = std::env::temp_dir().join(format!("oni-window-turned-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("scan.png");
    let within = |x: u32, y: u32| (6..36).contains(&x) && (4..14).contains(&y);
    image::RgbImage::from_fn(60, 40, |x, y| image::Rgb(if within(x, y) { [250; 3] } else { [5; 3] })).save(&file).unwrap();
    let sides = [0.1, 0.1, 0.6, 0.35];
    for case in 0..16 {
        let g = Geometry { quarter_turns: case % 4, mirrored: case & 4 > 0, mirrored_vertically: case & 8 > 0, ..Geometry::default() };
        let (rgba, w, h) = crate::preview::preview(&file, 60, Screen::Srgb, &g).expect("a preview");
        let light: Vec<(usize, usize)> = (0..w * h).filter(|i| rgba[i * 4] > 128).map(|i| (i % w, i / w)).collect();
        let ends = |of: fn(&(usize, usize)) -> usize| (light.iter().map(of).min().unwrap(), light.iter().map(of).max().unwrap() + 1);
        let ((l, r), (t, b)) = (ends(|p| p.0), ends(|p| p.1));
        let shown = Rect { x: l as f64 / w as f64, y: 1.0 - b as f64 / h as f64, width: (r - l) as f64 / w as f64, height: (b - t) as f64 / h as f64 };
        let near = |a: Rect| [a.x - shown.x, a.y - shown.y, a.width - shown.width, a.height - shown.height].iter().all(|d| d.abs() < 0.02);
        assert!(near(laid(sides, &g)), "{g:?}: {:?} for {shown:?}", laid(sides, &g));
        // Twin: turned the other way it stands off its picture.
        assert!(case % 2 == 0 || !near(laid(sides, &Geometry { quarter_turns: (case + 2) % 4, ..g })));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A picture cut from a scan is measured on its own part, and read again once its cut is moved.
#[test]
fn a_picture_cut_from_a_strip_is_found_on_its_own_part() {
    use oni_settings::cut::{Frame, lay};
    let dir = std::env::temp_dir().join(format!("oni-window-cut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (file, kept_in) = (dir.join("strip.png"), dir.join("kept"));
    let two = [[60, 60, 612, 370], [668, 60, 1220, 370]];
    let strip = drawn(Film::Colour, (1280, 430), [0, 20, 1280, 410], &two, false);
    let rows: Vec<u8> = strip.pixels.iter().flat_map(|p| p.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)).collect();
    image::RgbImage::from_raw(1280, 430, rows).unwrap().save(&file).unwrap();
    let scanned = Scanned::default();
    // The picture on the whole strip, from the part of it `cut` shows, its rows from the top.
    let on_strip = |path: &Path, cut: Frame| {
        let r = scanned.window_in(Some(&kept_in), path.to_str().unwrap(), &Geometry::default());
        let wide = cut.right - cut.left;
        [cut.left + r.x * wide, 1.0 - r.y - r.height, cut.left + (r.x + r.width) * wide, 1.0 - r.y]
    };
    let part = |left, right| Frame { left, top: 0.0, right, bottom: 1.0 };
    let halves = [part(0.0, 0.5), part(0.5, 1.0)];
    let cuts = lay(&file, &dir, &halves).unwrap();
    for ((path, cut), frame) in cuts.iter().zip(halves).zip(two) {
        let found = on_strip(path, cut);
        assert!(off(found, frame, &strip) < 0.015, "{found:?}");
        // Twin: the scan's whole width taken for the part's lands on neither picture.
        assert!(two.iter().all(|f| off(on_strip(path, part(0.0, 1.0)), *f, &strip) > 0.03));
    }
    let moved = [part(0.02, 0.5), halves[1]];
    assert_eq!(lay(&file, &dir, &moved).unwrap(), cuts, "a cut moved keeps its file");
    let found = on_strip(&cuts[0], moved[0]);
    assert!(off(found, two[0], &strip) < 0.015, "{found:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
