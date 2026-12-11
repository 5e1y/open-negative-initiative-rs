//! Auto De-dust's veil: the reading's map thresholded at the slider's notch.

/// One texel of the mask: the veil's colour straight, clear once `notch` reaches the texel.
fn dust_texel(t: u8, notch: u32, veil: [f32; 4]) -> [u8; 4] {
    let alpha = if u32::from(t) <= notch { 0.0 } else { veil[3] };
    let byte = |v: f32| (v * 255.0).round() as u8;
    [byte(veil[0]), byte(veil[1]), byte(veil[2]), byte(alpha)]
}

/// The veil over a whole map, RGBA8 straight.
pub fn dust_mask(map: &[u8], notch: u32, veil: [f32; 4]) -> Vec<u8> {
    map.iter().flat_map(|&t| dust_texel(t, notch, veil)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texel_clears_from_its_own_notch_and_is_veiled_before() {
        let veil = [0.0, 0.0, 0.0, 0.55];
        let alpha = |t: u8, notch: u32| dust_texel(t, notch, veil)[3];
        assert_eq!(alpha(10, 9), 140, "twin: before its notch, veiled");
        assert_eq!(alpha(10, 10), 0, "clear from its notch");
        assert_eq!(alpha(255, 254), 140, "never clear at the slider's last notch");
        assert_eq!(dust_texel(255, 0, [1.0, 0.5, 0.0, 1.0])[..3], [255, 128, 0], "its colour is the design system's, straight");
    }
}
