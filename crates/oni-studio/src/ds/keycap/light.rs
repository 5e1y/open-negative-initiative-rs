//! A keycap's light: one Lambert light over the appearance's ambient, each shade divided by the flat face's, on four
//! walls leaning out over the cap's rise and a dished face whose slope tells against its height.

use crate::ds::theme::{self, px};
use gpui::{Background, Div, Hsla, ParentElement, Rgba, Styled, div, linear_color_stop, linear_gradient};

/// The light's direction, a unit vector, y growing downwards as the screen's.
fn direction() -> (f32, f32, f32) {
    let (azimuth, elevation) = (theme::KEY_LIGHT.0.to_radians(), theme::KEY_LIGHT.1.to_radians());
    (elevation.cos() * azimuth.cos(), -elevation.cos() * azimuth.sin(), elevation.sin())
}

/// The shade of a surface facing `n`, the flat face's 1; past 1 a highlight, clipped per channel by `lit`.
fn shade((x, y, z): (f32, f32, f32)) -> f32 {
    let (l, ambient) = (direction(), theme::pick(theme::KEY_AMBIENT));
    (ambient + (x * l.0 + y * l.1 + z * l.2).max(0.0)) / (ambient + l.2)
}

/// A wall leaning out `run` over the cap's rise, toward `(x, y)` on the screen.
fn wall((x, y): (f32, f32), run: f32) -> f32 {
    let length = run.hypot(theme::KEY_RISE);
    let lean = theme::KEY_RISE / length;
    shade((x * lean, y * lean, run / length))
}

/// The walls' shades, top, foot, left and right: the foot lit part of the way to the face, as steep as the top on a
/// level knob.
pub fn shades(level: bool) -> [f32; 4] {
    let (top, foot, side) = theme::KEY_RUNS;
    let sole = wall((0.0, 1.0), if level { top } else { foot });
    [wall((0.0, -1.0), top), sole + (1.0 - sole) * theme::KEY_FOOT_LIFT, wall((-1.0, 0.0), side), wall((1.0, 0.0), side)]
}

/// The dished face's shade `t` of the way down its `height`, from its top to its foot: a shorter face dishes steeper.
pub fn dish(t: f32, height: f32) -> f32 {
    let slope = 4.0 * theme::KEY_DISH * (2.0 * t - 1.0) / height.max(1.0);
    let length = slope.hypot(1.0);
    shade((0.0, -slope / length, 1.0 / length))
}

/// `albedo` shaded by `s`, each channel clipped at white, laid at `alpha` of its own opacity.
fn lit(albedo: Rgba, s: f32, alpha: f32) -> Hsla {
    Rgba { r: (albedo.r * s).min(1.0), g: (albedo.g * s).min(1.0), b: (albedo.b * s).min(1.0), a: albedo.a * alpha }.into()
}

/// The walls on `albedo` laid on `base`, a box `height` tall rounded at `radius`: its sides from left to right, under its
/// top `wall` and its foot lit as their own and fading into the sides round the corners.
pub fn walls(base: Div, albedo: Rgba, height: f32, (wall, foot): (f32, f32), radius: f32, level: bool) -> Div {
    let [top, sole, left, right] = shades(level);
    let share = |v: f32| (v / height.max(1.0)).clamp(0.0, 1.0);
    let band = |s: f32, (clear, whole): (f32, f32)| linear_gradient(180.0, linear_color_stop(lit(albedo, s, 0.0), clear), linear_color_stop(lit(albedo, s, 1.0), whole));
    let layer = |ground: Background| div().absolute().inset_0().rounded(px(radius)).bg(ground);
    let sides = linear_gradient(90.0, linear_color_stop(lit(albedo, left, 1.0), 0.0), linear_color_stop(lit(albedo, right, 1.0), 1.0));
    let lid = linear_gradient(180.0, linear_color_stop(lit(albedo, top, 1.0), share(wall)), linear_color_stop(lit(albedo, top, 0.0), share(wall + radius)));
    base.bg(sides).child(layer(lid)).child(layer(band(sole, (1.0 - share(foot + radius), 1.0 - share(foot)))))
}

/// A dished face `height` tall on `albedo`, from its top's shade to its foot's, held once its brightest channel reaches
/// white as a face shaded line by line is.
pub fn face(albedo: Rgba, height: f32) -> Background {
    let held = held(albedo, height);
    linear_gradient(180.0, linear_color_stop(lit(albedo, dish(0.0, height), 1.0), 0.0), linear_color_stop(lit(albedo, dish(held, height), 1.0), held))
}

/// The share down a face `height` tall where `albedo`'s brightest channel reaches white, its foot when none does.
fn held(albedo: Rgba, height: f32) -> f32 {
    let ceiling = 1.0 / albedo.r.max(albedo.g).max(albedo.b).max(1e-6);
    let (mut low, mut high) = (0.0, 1.0);
    if dish(1.0, height) > ceiling && dish(0.0, height) < ceiling {
        for _ in 0..16 {
            let mid = (low + high) / 2.0;
            if dish(mid, height) < ceiling { low = mid } else { high = mid }
        }
    }
    high
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Slint's shade of the 40 pt keycap's face and of the 26 pt step key's, top and foot, on the dark ground and the
    /// light one, beside the face each lays here.
    const SLINT_DISH: [(f32, (f32, f32), (f32, f32)); 2] = [(31.0, (0.806, 1.164), (0.854, 1.124)), (19.0, (0.645, 1.263), (0.733, 1.198))];

    fn near((a, b): (f32, f32), (x, y): (f32, f32), within: f32) -> bool {
        (a - x).abs() <= within && (b - y).abs() <= within
    }

    #[test]
    fn a_keycaps_face_dishes_as_slints_for_its_height_in_either_appearance() {
        let ends = |h: f32| (dish(0.0, h), dish(1.0, h));
        for (h, dark, light) in SLINT_DISH {
            assert!(theme::on_black(|| near(ends(h), dark, 0.03)), "{h} pt on the dark ground: {:?} for {dark:?}", theme::on_black(|| ends(h)));
            assert!(theme::on_white(|| near(ends(h), light, 0.03)), "{h} pt on the light ground: {:?} for {light:?}", theme::on_white(|| ends(h)));
        }
        assert!(dish(0.0, 19.0) < dish(0.0, 31.0), "a shorter face dishes steeper");
        // Twin: the large cap's dish laid on the step key misses Slint's by far.
        assert!(!theme::on_white(|| near(ends(31.0), SLINT_DISH[1].2, 0.03)));
    }

    /// The most a set of wall shades strays from Slint's.
    fn off(laid: [f32; 4], slint: [f32; 4]) -> f32 {
        laid.iter().zip(slint).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn the_walls_shade_as_slints_lit_from_the_top_left() {
        let (dark, light) = ([1.394, 0.754, 0.941, 0.747], [1.297, 0.815, 0.955, 0.809]);
        assert!(off(theme::on_black(|| shades(false)), dark) < 0.01, "{:?}", theme::on_black(|| shades(false)));
        assert!(off(theme::on_white(|| shades(false)), light) < 0.01, "{:?}", theme::on_white(|| shades(false)));
        assert!(theme::on_white(|| shades(true)[1] < shades(false)[1]), "a level knob's foot is as steep as its top, so darker");
        // Twin: the dark ground's ambient laid on the light one strays from Slint's.
        assert!(off(theme::on_black(|| shades(false)), light) >= 0.01);
    }

    #[test]
    fn a_white_face_holds_white_from_half_way_down_and_a_grey_one_runs_to_its_foot() {
        let (white, grey) = (Rgba { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, theme::hex(theme::KEYCAP.dark));
        let shown = theme::on_white(|| held(white, 31.0));
        assert!((shown - 0.5).abs() < 0.01, "the flat face's shade is white's own, half way down: {shown}");
        // Twin: a dark grey never reaches white, so its face shades to its foot.
        assert_eq!(theme::on_white(|| held(grey, 31.0)), 1.0);
    }
}
