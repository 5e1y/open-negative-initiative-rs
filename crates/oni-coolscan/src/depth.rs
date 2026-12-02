//! The bits a scan is asked for: nkscan takes the most the scanner lists, with no setting to take fewer.

use crate::Error;
use nkscan::protocol::caps::Capabilities;
use nkscan::protocol::data::Rect;
use nkscan::scan::window::Recipe;

/// The fewest bits any channel of `frame`'s scan is asked for, read off the windows its pass is set by.
pub fn asked(recipe: &Recipe, caps: &Capabilities, frame: Rect) -> Result<Option<u8>, Error> {
    Ok(recipe.windows(caps, frame)?.iter().map(|w| w.bpp).min())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nkscan::protocol::caps::Page;
    use nkscan::protocol::caps::address::Address;
    use nkscan::protocol::caps::identity::Identity;
    use nkscan::protocol::caps::other::Features;
    use nkscan::protocol::caps::set_window::{BitDepth, ColorComponents, ColorInterleaving, SetWindowFunction};
    use nkscan::protocol::decode::Samples;

    /// A 35 mm scanner of 2900 dpi listing these depths, as its own pages tell them.
    fn scanner(depths: BitDepth) -> Capabilities {
        let page = |code: u8, length: usize, fill: &dyn Fn(&mut Vec<u8>)| {
            let mut p = vec![0u8; length];
            (p[1], p[3]) = (code, (length - 4) as u8);
            fill(&mut p);
            Page::new(code, p).unwrap()
        };
        let address = page(Address::PAGE_CODE, 91, &|p| {
            for (axis, reach) in [(18, 2870u32), (40, 4203)] {
                p[axis..axis + 2].copy_from_slice(&2900u16.to_be_bytes());
                p[axis + 2..axis + 4].copy_from_slice(&2900u16.to_be_bytes());
                p[axis + 4..axis + 6].copy_from_slice(&90u16.to_be_bytes());
                p[axis + 6..axis + 10].copy_from_slice(&reach.to_be_bytes());
                p[axis + 18..axis + 22].copy_from_slice(&reach.to_be_bytes());
            }
            p[83..85].copy_from_slice(&2870u16.to_be_bytes());
        });
        let window = page(SetWindowFunction::PAGE_CODE, 28, &|p| {
            p[6] = ColorInterleaving::LINE_WITHOUT_DISTANCE.bits();
            p[7] = ColorComponents::RGB.bits();
            p[10] = depths.bits();
        });
        let features = page(Features::PAGE_CODE, 39, &|_| {});
        let mut identity = vec![0u8; Identity::LENGTH];
        identity[4] = 31;
        Capabilities {
            identity: Identity::parse(&identity).unwrap(),
            address: Address::try_from(&address).unwrap(),
            features: Features::try_from(&features).unwrap(),
            set_window: SetWindowFunction::try_from(&window).unwrap(),
            ccd: None,
            frames: None,
            adapter: None,
            holder: None,
        }
    }

    #[test]
    fn every_channel_is_asked_for_the_most_bits_the_scanner_lists() {
        let frame = Rect { top: 0, left: 0, bottom: 4000, right: 2870 };
        for (listed, most) in [(BitDepth::BIT_12, 12), (BitDepth::BIT_14, 14), (BitDepth::BIT_16, 16), (BitDepth::BIT_12 | BitDepth::BIT_14, 14)] {
            let caps = scanner(BitDepth::BIT_8 | listed);
            for infrared in [false, true] {
                let recipe = Recipe::new(&caps, None, 1, false, infrared);
                let windows = recipe.windows(&caps, frame).unwrap();
                assert_eq!(windows.len(), 3 + usize::from(infrared));
                assert!(windows.iter().all(|w| w.bpp == most), "{listed:?}");
                assert_eq!(asked(&recipe, &caps, frame).unwrap(), Some(most));
            }
        }
        // Twin: a scanner that lists 8 bits alone is asked for 8, so the list is what is read.
        let caps = scanner(BitDepth::BIT_8);
        assert_eq!(asked(&Recipe::new(&caps, None, 1, false, true), &caps, frame).unwrap(), Some(8));
    }

    #[test]
    fn filling_sixteen_bits_keeps_every_level_the_scanner_tells_apart() {
        let levels = |bits: u8| {
            let plane: Vec<u16> = (0..1u32 << bits).map(|v| v as u16).collect();
            let mut samples = Samples { colors: vec![plane], ir: None };
            samples.to_full_scale(bits);
            samples.colors.remove(0)
        };
        for bits in [12, 14] {
            let filled = levels(bits);
            assert!(filled.windows(2).all(|w| w[0] < w[1]), "{bits} bits");
            assert_eq!((filled[0], filled[filled.len() - 1]), (0, u16::MAX));
        }
        // Twin: the same levels kept on 8 bits run together.
        assert!(!levels(12).windows(2).all(|w| w[0] >> 8 < w[1] >> 8));
    }
}
