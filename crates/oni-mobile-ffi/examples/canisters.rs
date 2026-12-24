//! The phone's screenshot fixtures: the canisters of a few stocks and generics, 256 px, as `<key>.png` in the folder
//! given, in straight RGBA as a PNG holds it.

use oni_mobile_ffi::canister;

const KEYS: [&str; 20] = [
    "cinestill-800t",
    "foma-cine-ortho400",
    "foma-fomapan100",
    "fujifilm-c200",
    "fujifilm-pro400h",
    "fujifilm-superia-xtra400",
    "generic-black-and-white",
    "generic-color-negative",
    "generic-digital",
    "generic-neutral",
    "ilford-hp5",
    "kodak-400tx",
    "kodak-ektar100",
    "kodak-gold200",
    "kodak-portra160",
    "kodak-portra160vc",
    "kodak-portra400",
    "kodak-portra400nc",
    "kodak-portra400vc",
    "kodak-portra800",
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
