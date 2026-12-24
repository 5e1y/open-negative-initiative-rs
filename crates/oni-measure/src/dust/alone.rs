//! The dust proposed for one tap to remove: what the reading finds, less what stands among edges like its own.

use super::{JUMP_AT, Limits, Speck, found, texel, notch};

/// The sensitivity proposed at, the slider's middle on the desktop.
const PROPOSED: f32 = 0.5;
/// The insets that sensitivity reads.
const PROPOSED_LEVELS: usize = 3;
/// How far around a speck its neighbours' edges are read, in pixels.
const AROUND: usize = 40;
/// The pixels off a speck's bounds its own soft edge reaches.
const OWN: usize = 5;
/// The least a speck's steepest edge makes of the steep ones around it: on five frames read at half size, dust made 2.2 to
/// 178 of them, and spokes, grass and chrome 0.7 to 2.9, four of them more, 4.1 at most.
const ALONE: f32 = 3.0;
/// The share of the edges around a speck its own is held against, so another speck near it hides neither.
const STEEP: f32 = 0.98;

/// The dust of a framed frame one tap may remove whole: a speck lies on the film with nothing like it around, where the
/// image's own fine lights come in numbers.
pub fn proposed(pixels: &[[f32; 4]], width: usize, limits: &Limits) -> Vec<Speck> {
    let n = notch(PROPOSED);
    let shown = found(pixels, width, limits, PROPOSED_LEVELS).into_iter();
    let shown = shown.filter(|c| u32::from(texel(c.from)) <= n && (c.until > 1.0 || u32::from(texel(c.until)) > n));
    shown.map(|c| c.speck).filter(|s| alone(s, pixels, width, limits)).collect()
}

/// Whether the steepest edge of `s` stands out of the edges around it by `ALONE`.
fn alone(s: &Speck, pixels: &[[f32; 4]], width: usize, limits: &Limits) -> bool {
    let height = pixels.len() / width.max(1);
    let [x0, y0, x1, y1] = s.bounds.map(|b| b as usize);
    let (left, top) = (x0.saturating_sub(AROUND), y0.saturating_sub(AROUND));
    let (w, h) = ((x1 + AROUND).min(width) - left, (y1 + AROUND).min(height) - top);
    let least = |i: usize| (0..3).map(|c| limits.density(&pixels[i], c)).fold(f32::INFINITY, f32::min);
    let density: Vec<f32> = (0..w * h).map(|i| least((top + i / w) * width + left + i % w)).collect();
    // Each pixel the mean of its nine: grain makes no edge.
    let calm = |x: usize, y: usize| (y - 1..=y + 1).flat_map(|r| (x - 1..=x + 1).map(move |c| (c, r))).map(|(c, r)| density[r * w + c]).sum::<f32>() / 9.0;
    let far = JUMP_AT as usize;
    let (mut own, mut others) = (0f32, Vec::with_capacity(w * h));
    for y in far + 1..h.saturating_sub(far + 1) {
        for x in far + 1..w.saturating_sub(far + 1) {
            let edge = (calm(x + far, y) - calm(x - far, y)).abs().max((calm(x, y + far) - calm(x, y - far)).abs());
            let (px, py) = (left + x, top + y);
            if px + OWN >= x0 && px < x1 + OWN && py + OWN >= y0 && py < y1 + OWN {
                own = own.max(edge);
            } else {
                others.push(edge);
            }
        }
    }
    if others.is_empty() {
        return true;
    }
    let at = ((others.len() - 1) as f32 * STEEP) as usize;
    own >= ALONE * *others.select_nth_unstable_by(at, f32::total_cmp).1
}
