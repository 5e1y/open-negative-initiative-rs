//! The phone's screenshot fixtures: the canisters of a few stocks and both generics, 256 px, as `<key>.png` in the folder
//! given, in straight RGBA as a PNG holds it.

use oni_mobile_ffi::canister;

const KEYS: [&str; 11] = [
    "kodak-portra160",
    "kodak-portra400",
    "ilford-hp5",
    "kodak-ektar100",
    "kodak-gold200",
    "cinestill-800t",
    "kodak-400tx",
    "fujifilm-superia-xtra400",
    "fujifilm-pro400h",
    "generic-color-negative",
    "generic-black-and-white",
];

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder to write in"));
    std::fs::create_dir_all(&folder).expect("the folder");
    for key in KEYS {
        let p = canister(Some(key.to_owned()), None, 256).unwrap_or_else(|| panic!("{key} draws nothing"));
        let mut rgba = p.rgba;
        for px in rgba.chunks_exact_mut(4) {
            let a = u32::from(px[3]);
            if a > 0 {
                for c in &mut px[..3] {
                    *c = ((u32::from(*c) * 255 + a / 2) / a) as u8;
                }
            }
        }
        let path = folder.join(format!("{key}.png"));
        image::RgbaImage::from_raw(p.width, p.height, rgba).expect("a whole picture").save(&path).expect("written");
        println!("{}", path.display());
    }
}
