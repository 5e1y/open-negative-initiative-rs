//! sRGB bytes carried to the window's primaries and back, a table read in place of every power.

use crate::display::Screen;

fn linear(v: u8) -> f32 {
    let v = f32::from(v) / 255.0;
    if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn encoded(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let e = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (e * 255.0).round() as u8
}

/// Linear sRGB to linear Display P3, both on D65.
const TO_P3: [[f32; 3]; 3] = [[0.822_462, 0.177_538, 0.0], [0.033_194, 0.966_806, 0.0], [0.017_083, 0.072_397, 0.910_520]];

/// `to_screen` a pixel at a time, its tables read once: none on an sRGB screen.
pub(crate) struct ToScreen(Option<(Vec<f32>, &'static Codes)>);

impl ToScreen {
    pub fn new(screen: Screen) -> ToScreen {
        ToScreen((screen != Screen::Srgb).then(|| ((0..=255u8).map(linear).collect(), codes())))
    }

    pub fn pixel(&self, p: [u8; 3]) -> [u8; 3] {
        let Some((table, codes)) = &self.0 else { return p };
        let l = p.map(|v| table[usize::from(v)]);
        TO_P3.map(|row| coded(codes, row[0] * l[0] + row[1] * l[1] + row[2] * l[2]))
    }
}

/// sRGB bytes on the screen's primaries; Display P3 shares sRGB's transfer and white.
pub(crate) fn to_screen(mut rgba: Vec<u8>, screen: Screen) -> Vec<u8> {
    if screen == Screen::Srgb {
        return rgba;
    }
    let carry = ToScreen::new(screen);
    for p in rgba.chunks_exact_mut(4) {
        let shown = carry.pixel([p[0], p[1], p[2]]);
        p[..3].copy_from_slice(&shown);
    }
    rgba
}

/// Linear Display P3 to linear sRGB, both on D65: `TO_P3` undone.
const FROM_P3: [[f32; 3]; 3] = [[1.224_940, -0.224_940, 0.0], [-0.042_057, 1.042_057, 0.0], [-0.019_638, -0.078_636, 1.098_274]];

/// Bytes the window drew on the screen's primaries brought back to sRGB, as a file carrying no profile is read; a
/// colour past sRGB's gamut is clipped.
pub fn from_screen(rgba: Vec<u8>, screen: Screen) -> Vec<u8> {
    if screen == Screen::Srgb { rgba } else { carried(rgba, &FROM_P3) }
}

/// Every pixel's linear light turned by `m`, its alpha kept.
fn carried(mut rgba: Vec<u8>, m: &[[f32; 3]; 3]) -> Vec<u8> {
    let (table, codes): (Vec<f32>, _) = ((0..=255u8).map(linear).collect(), codes());
    for p in rgba.chunks_exact_mut(4) {
        let l = [table[usize::from(p[0])], table[usize::from(p[1])], table[usize::from(p[2])]];
        let out = m.map(|row| coded(codes, row[0] * l[0] + row[1] * l[1] + row[2] * l[2]));
        p[..3].copy_from_slice(&out);
    }
    rgba
}

/// Steps across 0 to 1 at which `coded` reads its table: under a code's width each, near black included.
const STEPS: usize = 65_536;

/// The code `encoded` gives at each of `STEPS` lights, and the light each code turns at.
type Codes = (Vec<u8>, Vec<f32>);

fn codes() -> &'static Codes {
    static TABLES: std::sync::OnceLock<Codes> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| {
        let turns: Vec<f32> = (0..255u8).map(turn).collect();
        let codes = (0..STEPS).map(|i| turns.partition_point(|t| *t <= i as f32 / (STEPS - 1) as f32) as u8).collect();
        (codes, turns)
    })
}

/// `encoded` read off `codes`, no power taken, exact as a step holds one turn at most; the caller holds the tables, as
/// fetching them per light carried a 6 Mpx JPEG to the screen in 30 ms against 23.
fn coded((codes, turns): &Codes, v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let c = codes[(v * (STEPS - 1) as f32) as usize];
    if usize::from(c) < turns.len() && v >= turns[usize::from(c)] { c + 1 } else { c }
}

/// The least light `encoded` codes above `k`.
fn turn(k: u8) -> f32 {
    let (mut low, mut high) = (0.0f32, 1.0f32);
    while f32::from_bits(low.to_bits() + 1) < high {
        let mid = 0.5 * (low + high);
        if encoded(mid) > k { high = mid } else { low = mid }
    }
    high
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_white_stays_white_and_a_pure_red_moves_inside_display_p3() {
        let white = to_screen(vec![255, 255, 255, 255], Screen::DisplayP3);
        assert!(white[..3].iter().all(|&v| v >= 254), "{white:?}");
        let red = to_screen(vec![255, 0, 0, 255], Screen::DisplayP3);
        assert!(red[0] < 250 && red[1] > 40, "{red:?}");
        // Twin: on an sRGB screen the bytes are left as the file holds them.
        assert_eq!(to_screen(vec![255, 0, 0, 255], Screen::Srgb), vec![255, 0, 0, 255]);
    }

    /// Every colour a JPEG holds, carried a pixel at a time, lands on the bytes the loop over a whole buffer wrote.
    #[test]
    fn every_colour_is_carried_as_the_loop_over_a_buffer_carried_it() {
        let table: Vec<f32> = (0..=255u8).map(linear).collect();
        let looped = |m: &[[f32; 3]; 3], p: [u8; 3]| {
            let l = [table[usize::from(p[0])], table[usize::from(p[1])], table[usize::from(p[2])]];
            let mut out = [0u8; 3];
            for (c, row) in m.iter().enumerate() {
                out[c] = coded(codes(), row[0] * l[0] + row[1] * l[1] + row[2] * l[2]);
            }
            out
        };
        let colours = (0..1u32 << 24).map(|i| [(i >> 16) as u8, (i >> 8) as u8, i as u8]);
        let carry = ToScreen::new(Screen::DisplayP3);
        assert_eq!(colours.clone().filter(|&p| carry.pixel(p) != looped(&TO_P3, p)).count(), 0, "colours carried apart");
        // Twin: a matrix a ten-thousandth off on one coefficient lands some colour elsewhere.
        let mut off = TO_P3;
        off[0][0] += 1e-4;
        assert!(colours.into_iter().any(|p| carry.pixel(p) != looped(&off, p)));
    }

    /// The two matrices undo one another, and every sRGB colour carried to Display P3 and back lands within the light a
    /// code spans at white, the widest: the 8-bit screen codes between hold it apart by no more.
    #[test]
    fn a_colour_carried_to_the_screen_comes_back_to_srgb() {
        let undone = |a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]| {
            let at = |i: usize, j: usize| (0..3).map(|k| a[i][k] * b[k][j]).sum::<f32>() - if i == j { 1.0 } else { 0.0 };
            (0..9).map(|n| at(n / 3, n % 3).abs()).fold(0.0, f32::max)
        };
        let colours: Vec<u8> = (0..1u32 << 18).flat_map(|i| [(i >> 12) as u8 * 4, (i >> 6 & 63) as u8 * 4, (i & 63) as u8 * 4, 255]).collect();
        let apart = |back: &[u8]| {
            let channel = |(a, b): (&[u8], &[u8])| (0..3).map(|c| (linear(a[c]) - linear(b[c])).abs()).fold(0.0, f32::max);
            back.chunks_exact(4).zip(colours.chunks_exact(4)).map(channel).fold(0.0, f32::max)
        };
        let code = linear(255) - linear(254);
        assert!(undone(&FROM_P3, &TO_P3) < 1e-5, "the matrices undo one another");
        let worst = apart(&from_screen(to_screen(colours.clone(), Screen::DisplayP3), Screen::DisplayP3));
        assert!(worst <= code, "a colour came back {worst} of light away, a code at white being {code}");
        assert_eq!(from_screen(colours.clone(), Screen::Srgb), colours, "an sRGB screen's bytes are left as they are");
        // Twin: carried back on the forward matrix, the colours land elsewhere.
        assert!(undone(&TO_P3, &TO_P3) > 1e-2 && apart(&carried(to_screen(colours.clone(), Screen::DisplayP3), &TO_P3)) > code);
    }

    #[test]
    fn the_codes_read_off_their_turns_are_encoded_s_to_the_bit() {
        let sweep = (-200_000..=1_200_000).map(|i| i as f32 / 1_000_000.0);
        let apart = sweep.clone().filter(|v| coded(codes(), *v) != encoded(*v)).count();
        assert_eq!(apart, 0, "codes apart from encoded's");
        // Twin: a table of 4096 steps, the shortcut it replaces, codes some lights apart.
        let table: Vec<u8> = (0..4096).map(|i| encoded(i as f32 / 4095.0)).collect();
        let stepped = |v: f32| table[(v.clamp(0.0, 1.0) * 4095.0).round() as usize];
        assert!(sweep.filter(|v| stepped(*v) != encoded(*v)).count() > 0);
    }
}
