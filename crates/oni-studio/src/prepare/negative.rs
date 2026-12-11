//! The negative's screen: the measure's tile reduced and encoded on the measure's thread, its lights blooming into the
//! glass as a tube's phosphor spills its brightest.

use oni_engine::display::{Params, Screen};
use oni_engine::render::{Linear, encoded};

/// The negative's long side on its screen, in pixels: twice the widest the bank lays it.
const SIDE: usize = 480;
/// What is lit past `BLOOM_FROM` spreads `BLOOM_SIGMA` pixels at `BLOOM` strength.
const BLOOM_FROM: f32 = 0.6;
const BLOOM_SIGMA: f32 = 3.0;
const BLOOM: f32 = 0.6;

/// A picture's RGBA bytes and size.
pub struct Bitmap {
    pub rgba: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

/// The tile as the negative's screen shows it: reduced, encoded for the screen, its lights blooming into the glass.
pub fn of(tile: &oni_measure::tiles::Picture) -> Option<Bitmap> {
    let (w, h) = (tile.width, tile.height);
    if w == 0 || h == 0 || tile.pixels.len() < w * h {
        return None;
    }
    let step = w.max(h).div_ceil(SIDE).max(1);
    let (nw, nh) = (w.div_ceil(step), h.div_ceil(step));
    let mut pixels = vec![[0.0f32; 4]; nw * nh];
    for (i, p) in pixels.iter_mut().enumerate() {
        let (x0, y0) = ((i % nw) * step, (i / nw) * step);
        let mut n = 0.0;
        for y in y0..(y0 + step).min(h) {
            for x in x0..(x0 + step).min(w) {
                let s = tile.pixels[y * w + x];
                (0..4).for_each(|c| p[c] += s[c]);
                n += 1.0;
            }
        }
        p.iter_mut().for_each(|v| *v /= n);
    }
    let mut rgba = encoded(&Linear { width: nw, height: nh, pixels }, &Params::new(Screen::DisplayP3, nw as u32, nh as u32, 0), 1);
    bloomed(&mut rgba, nw, nh);
    Some(Bitmap { rgba, width: nw, height: nh })
}

/// What is lit past `BLOOM_FROM`, blurred and added back.
fn bloomed(rgba: &mut [u8], w: usize, h: usize) {
    let mut lit: Vec<f32> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).map(|v| ((f32::from(v) / 255.0 - BLOOM_FROM) / (1.0 - BLOOM_FROM)).max(0.0)).collect();
    blurred(&mut lit, w, h);
    for (p, l) in rgba.chunks_exact_mut(4).zip(lit.chunks_exact(3)) {
        (0..3).for_each(|c| p[c] = (f32::from(p[c]) + BLOOM * l[c] * 255.0).round().min(255.0) as u8);
    }
}

/// Three interleaved planes blurred by a Gaussian of `BLOOM_SIGMA`, across then down, the edges held.
fn blurred(planes: &mut [f32], w: usize, h: usize) {
    let r = (BLOOM_SIGMA * 3.0).ceil() as isize;
    let weights: Vec<f32> = (-r..=r).map(|i| (-(i * i) as f32 / (2.0 * BLOOM_SIGMA * BLOOM_SIGMA)).exp()).collect();
    let total: f32 = weights.iter().sum();
    let mut pass = |along: (usize, usize), across: usize, at: &dyn Fn(usize, usize) -> usize| {
        let source = planes.to_vec();
        for j in 0..across {
            for i in 0..along.0 {
                for c in 0..3 {
                    let sum: f32 = (-r..=r).map(|d| weights[(d + r) as usize] * source[at((i as isize + d).clamp(0, along.1 as isize - 1) as usize, j) * 3 + c]).sum();
                    planes[at(i, j) * 3 + c] = sum / total;
                }
            }
        }
    };
    pass((w, w), h, &|x, y| y * w + x);
    pass((h, h), w, &|y, x| y * w + x);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tile is reduced under the screen's side and stays black where it is; a lit spot spreads past itself. Twin: a
    /// grey under the threshold keeps its own value.
    #[test]
    fn the_negative_is_reduced_onto_its_screen_and_only_its_lights_bloom() {
        let mut tile = oni_measure::tiles::Picture { width: 1200, height: 800, pixels: vec![[0.0, 0.0, 0.0, 1.0]; 960_000] };
        let b = of(&tile).unwrap();
        assert_eq!((b.width, b.height), (400, 267));
        assert!(b.rgba.chunks_exact(4).all(|p| p[0] < 4), "black stays black");
        let mut spot = vec![0u8; 21 * 21 * 4];
        spot[(10 * 21 + 10) * 4] = 255;
        bloomed(&mut spot, 21, 21);
        assert!(spot[(10 * 21 + 12) * 4] > 0, "the light spreads");
        assert!(spot[(12 * 21 + 10) * 4] > 0, "down as across");
        let mut grey = vec![120u8; 9 * 9 * 4];
        bloomed(&mut grey, 9, 9);
        assert!(grey.iter().all(|v| *v == 120));
        tile.width = 0;
        assert!(of(&tile).is_none());
    }
}
