//! `Pipette`: the disc under the pointer, aggregated on the axis the levels are graduated in.

use crate::plane::Plane;
use oni_settings::cg::{Point, Rect};

/// Resting radius in pixels of the measuring copy, so the reading follows neither zoom nor crop.
pub const DEFAULT_RADIUS: f64 = 4.0;

/// What the slider may dial; the track brackets what a photograph asks for.
pub const RADIUS_RANGE: (f64, f64) = (2.0, 24.0);

/// A stored preference held to the track; an unreadable one reads as the rest.
pub fn radius(stored: f64) -> f64 {
    if stored.is_finite() { stored.clamp(RADIUS_RANGE.0, RADIUS_RANGE.1) } else { DEFAULT_RADIUS }
}

/// The three fractions of the window the disc holds, how many pixels it held, and how unevenly: each channel's mean
/// absolute deviation over its mean, the largest of the three (`roll::BASE_UNEVEN` parts bare film from the rest).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub fractions: [f32; 3],
    pub pixels: usize,
    pub spread: f32,
}

/// The disc centred on `unit`, a point of the image with y downward; `None` outside the frame.
pub fn read(graduated: &Plane, unit: Point, radius: f64) -> Option<Reading> {
    let extent = graduated.extent();
    if extent.width < 1.0 || extent.height < 1.0 || radius < 0.5 || !(0.0..=1.0).contains(&unit.x) || !(0.0..=1.0).contains(&unit.y) {
        return None;
    }
    // Core Image counts from the bottom, a pointer from the top.
    let centre = Point::new(extent.x + unit.x * extent.width, extent.y + extent.height - unit.y * extent.height);
    let side = (2.0 * radius).ceil() + 1.0;
    let box_ = crate::window::intersection(&Rect::new((centre.x - radius).floor(), (centre.y - radius).floor(), side, side), &extent);
    if box_.width < 1.0 || box_.height < 1.0 {
        return None;
    }
    let (w, h, pixels) = graduated.bitmap(&box_);
    // Row 0 is the box's top, so the centre is measured from its top: off the bottom the disc slides on an even height.
    let cx = (centre.x - box_.x) as f32 - 0.5;
    let cy = (box_.y + box_.height - centre.y) as f32 - 0.5;
    let r2 = (radius * radius) as f32;
    let mut samples = Vec::with_capacity(w * h);
    for row in 0..h {
        let dy = row as f32 - cy;
        for column in 0..w {
            let dx = column as f32 - cx;
            if dx * dx + dy * dy <= r2 {
                let p = pixels[row * w + column];
                samples.push([p[0], p[1], p[2]]);
            }
        }
    }
    let fractions = mean(&samples)?;
    Some(Reading { fractions, pixels: samples.len(), spread: spread(&samples) })
}

/// The largest channel's mean absolute deviation over its mean: a median's would read even any disc less than half on
/// an edge or a speck; a channel whose mean is zero reads its deviation alone.
fn spread(samples: &[[f32; 3]]) -> f32 {
    let n = samples.len() as f32;
    if samples.is_empty() {
        return 0.0;
    }
    (0..3)
        .map(|c| {
            let m = samples.iter().map(|s| s[c]).sum::<f32>() / n;
            let deviation = samples.iter().map(|s| (s[c] - m).abs()).sum::<f32>() / n;
            if m.abs() > 0.0 { deviation / m.abs() } else { deviation }
        })
        .fold(0.0, f32::max)
}

/// The mean on the graduated axis, affine in density: log-normal grain's brightest grains drag no
/// density mean. Only the answer is bounded: bounding each sample would lift a channel under zero.
fn mean(samples: &[[f32; 3]]) -> Option<[f32; 3]> {
    if samples.is_empty() {
        return None;
    }
    let n = samples.len() as f32;
    Some([0, 1, 2].map(|c| (samples.iter().fold(0.0f32, |a, s| a + s[c]) / n).max(0.0).min(1.0)))
}

/// The integer offsets a disc of `radius` holds about a pixel centre.
pub fn disc_offsets(radius: f64) -> Vec<(i64, i64)> {
    let reach = radius.floor() as i64;
    let r2 = (radius * radius) as f32;
    let mut out = Vec::new();
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            if ((dx * dx + dy * dy) as f32) <= r2 {
                out.push((dx, dy));
            }
        }
    }
    out
}

/// The grid point of a graduated bitmap, rows from the top, whose disc reads nearest `target`, every `step` pixels, and
/// its gap: the largest channel's distance from `target`.
pub fn nearest(pixels: &[[f32; 4]], width: usize, height: usize, target: [f32; 3], radius: f64, step: usize) -> Option<(Point, f32)> {
    let (offsets, reach) = (disc_offsets(radius), radius.floor() as usize);
    let n = offsets.len() as f32;
    let mut best: Option<(Point, f32)> = None;
    for row in (reach..height.saturating_sub(reach)).step_by(step.max(1)) {
        for column in (reach..width.saturating_sub(reach)).step_by(step.max(1)) {
            let mut sum = [0.0f32; 3];
            for &(dx, dy) in &offsets {
                let p = pixels[(row as i64 + dy) as usize * width + (column as i64 + dx) as usize];
                (0..3).for_each(|c| sum[c] += p[c]);
            }
            let gap = (0..3).map(|c| ((sum[c] / n).clamp(0.0, 1.0) - target[c]).abs()).fold(0.0f32, f32::max);
            if best.is_none_or(|(_, g)| gap < g) {
                best = Some((Point::new((column as f64 + 0.5) / width as f64, (row as f64 + 0.5) / height as f64), gap));
            }
        }
    }
    best
}
