use super::*;

/// Where a drawn negative lies on its scan: perforated bare film round a picture, a lamp past its long sides.
struct Drawn {
    width: usize,
    height: usize,
    pixels: Vec<[f32; 4]>,
}

impl Drawn {
    fn scan(&self, stops: f32) -> Scan<'_> {
        Scan { width: self.width, height: self.height, pixels: &self.pixels, stops }
    }

    /// The scan cut `by` pixels in on every side.
    fn cut(&self, by: usize) -> Drawn {
        let (width, height) = (self.width - 2 * by, self.height - 2 * by);
        let pixels = (0..width * height).map(|i| self.pixels[(i / width + by) * self.width + i % width + by]).collect();
        Drawn { width, height, pixels }
    }
}

const COLOUR: Tone = [-0.5, -0.8, -1.1];
const SILVER: Tone = [-0.4; 3];
/// The lamp's share of the scan's height past the film, then the rebate's.
const LAMP: usize = 40;
const REBATE: usize = 60;

/// A film of bare tone `base` lit at `gain`, its picture `scene`'s own: waves of density, its shadows down to the base's.
fn drawn(base: Tone, scene: usize, gain: f32) -> Drawn {
    let (width, height) = (900, 640);
    let grain = |i: usize| ((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f32 / (1 << 24) as f32 - 0.5;
    let pixels = (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            let past = y.min(height - 1 - y);
            let across = x.min(width - 1 - x);
            let d = if past < LAMP {
                [0.0; 3]
            } else if past < LAMP + REBATE || across < REBATE {
                base
            } else {
                let (u, v) = (x as f32 / 90.0 + scene as f32, y as f32 / 70.0 + 2.0 * scene as f32);
                let dense = 0.12 + 0.5 * (1.0 + u.sin() * v.cos()) + 0.1 * (3.1 * u).sin() * (2.3 * v).sin();
                let dyed = [1.0, 1.1 + 0.1 * v.sin(), 1.2 + 0.1 * u.cos()];
                [0, 1, 2].map(|c| base[c] - dense.max(0.06) * if base[0] == base[2] { 1.0 } else { dyed[c] })
            };
            let [r, g, b] = d.map(|v| gain * 10f32.powf(v + 0.03 * grain(i)).min(1.0));
            [r, g, b, 1.0]
        })
        .collect();
    Drawn { width, height, pixels }
}

fn read_at(photo: &Drawn, spot: &Spot) -> Tone {
    disc(&photo.scan(0.0), spot.at).expect("a disc on the scan").0
}

/// A photo alone says its base where its rebate shows, on a colour film as on silver, and only guesses once cut to its picture.
#[test]
fn a_photo_alone_is_sure_of_the_rebate_it_shows() {
    for (film, base) in [(Film::Colour, COLOUR), (Film::Silver, SILVER)] {
        let photo = drawn(base, 1, 1.0);
        let spot = find(&[photo.scan(0.0)], film).expect("a film");
        assert!(spot.sure && distance(read_at(&photo, &spot), base) < AGREED, "{film:?} {spot:?} {:?}", read_at(&photo, &spot));
        // Twin: the same photo with no rebate left.
        let cut = photo.cut(LAMP + REBATE + 20);
        assert!(find(&[cut.scan(0.0)], film).is_none_or(|s| !s.sure), "{film:?} is a guess without its rebate");
    }
}

/// A roll says one base, each photo's light evened out by how far its own exposure stood off.
#[test]
fn a_roll_shares_one_base_whatever_each_photo_s_exposure() {
    let photos: Vec<Drawn> = (0..4).map(|i| drawn(COLOUR, i, if i == 2 { 0.5 } else { 1.0 })).collect();
    let told = |stops: [f32; 4]| tones::shared(&photos.iter().zip(stops).map(|(p, s)| Look::of(&p.scan(s), Film::Colour)).collect::<Vec<_>>());
    let found = told([0.0, 0.0, -1.0, 0.0]).expect("a tone shared");
    let own = COLOUR.map(|v| if found.scan == 2 { v - std::f32::consts::LOG10_2 } else { v });
    assert!(found.sure && distance(found.tone, own) < AGREED, "{found:?}");
    let all: Vec<Scan> = photos.iter().zip([0.0, 0.0, -1.0, 0.0]).map(|(p, s)| p.scan(s)).collect();
    assert!(find(&all, Film::Colour).is_some_and(|s| s.sure));
    // Twin: two photos of another exposure told as the others' leave no tone the roll shares.
    let uneven: Vec<Drawn> = (0..4).map(|i| drawn(COLOUR, i, [1.0, 0.7, 0.5, 0.35][i])).collect();
    let uneven: Vec<Scan> = uneven.iter().map(|p| p.scan(0.0)).collect();
    assert!(find(&uneven, Film::Colour).is_some_and(|s| !s.sure));
}

/// A roll's point lies where its photos all show their base, never in a shadow one of them alone holds as light.
#[test]
fn a_roll_s_point_lies_on_the_rebate_its_photos_share() {
    let mut photos: Vec<Drawn> = (0..4).map(|i| drawn(COLOUR, i, 1.0)).collect();
    // A shadow as light as the film and stiller, in every photo at a place of its own.
    for (i, p) in photos.iter_mut().enumerate() {
        for y in 200..320 {
            p.pixels[y * p.width + 150 * (i + 1)..][..120].fill([10f32.powf(COLOUR[0]), 10f32.powf(COLOUR[1]), 10f32.powf(COLOUR[2]), 1.0]);
        }
    }
    let within = |at: [f64; 2]| at[0].min(1.0 - at[0]) * 900.0 < REBATE as f64 || at[1].min(1.0 - at[1]) * 640.0 < (LAMP + REBATE) as f64;
    let spot = |photos: &[Drawn]| find(&photos.iter().map(|p| p.scan(0.0)).collect::<Vec<_>>(), Film::Colour).expect("a film");
    let shared = spot(&photos);
    assert!(shared.sure && within(shared.at), "{shared:?}");
    // Twin: that shadow reads as the film on its own photo, and on that one alone.
    let shadow = [210.0 / 900.0, 260.0 / 640.0];
    let held: Vec<bool> = photos.iter().map(|p| Look::of(&p.scan(0.0), Film::Colour).holds(COLOUR, shadow)).collect();
    assert_eq!(held, [true, false, false, false]);
}

/// Nothing is made up where nothing reads as film: a blank scan at the sensor's ceiling, one of no light, one too small.
#[test]
fn a_scan_holding_no_film_gives_no_base() {
    let blank = |v: f32, side: usize| Drawn { width: side, height: side, pixels: vec![[v; 4]; side * side] };
    for scan in [blank(1.0, 600), blank(0.0, 600), blank(0.4, 5)] {
        for film in [Film::Colour, Film::Silver] {
            assert!(find(&[scan.scan(0.0)], film).is_none_or(|s| !s.sure), "{film:?} {}", scan.pixels[0][0]);
        }
    }
    // Twin: the same light framed by a picture is one.
    let photo = drawn(SILVER, 0, 1.0);
    assert!(find(&[photo.scan(0.0)], Film::Silver).is_some_and(|s| s.sure));
}

/// A share of values falls between its two neighbours; twin: the nearest one alone is off.
#[test]
fn a_quantile_lies_between_its_neighbours() {
    let of = |p| grid::quantile(&mut [4.0, 1.0, 3.0, 2.0], p);
    assert_eq!([of(0.0), of(0.5), of(1.0)], [Some(1.0), Some(2.5), Some(4.0)]);
    assert_ne!(of(0.5), Some(2.0));
    assert_eq!(grid::quantile(&mut [], 0.5), None);
}
