//! LibRaw's loops run on every core give the pixels the untouched LibRaw gives on one: the prints below are its own.
use super::*;

/// One print of LibRaw's 16-bit image of `path` at `side`, its size with it.
fn print(path: &Path, side: usize) -> (usize, i32, u64) {
    let made = developed(path, 1.0, side, Neutral::Negative, Route::PLATFORM, &|| {}).expect("LibRaw");
    let hash = made.samples().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, v| (h ^ u64::from(*v)).wrapping_mul(0x0100_0000_01b3));
    (made.stride, made.session.0.height, hash)
}

#[test]
fn every_core_gives_the_pixels_one_gave() {
    let dir = std::env::temp_dir().join(format!("oni-cores-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (lumix, nikon, fuji) = (dir.join("a.RW2"), dir.join("a.dng"), dir.join("x.dng"));
    oni_fixtures::rw2::rw2_of(&lumix, 60, 320);
    oni_fixtures::dng::mosaic_dng_of(&nikon, 600, 400);
    oni_fixtures::dng::xtrans_dng_of(&fuji, 1200, 1200);
    let read = || [print(&lumix, HALF), print(&lumix, 0), print(&nikon, HALF), print(&nikon, 0), print(&fuji, HALF), print(&fuji, 0)];
    let own = [
        (330, 160, 7514436233747605945),
        (660, 320, 14357316230411575869),
        (300, 200, 14011175068641897251),
        (600, 400, 1123399111697794748),
        (600, 600, 15030172777459920497),
        (1200, 1200, 3759490280850910875),
    ];
    for _ in 0..4 {
        assert_eq!(read(), own);
    }
    // Twin: one bit of the file moved prints otherwise.
    let mut bytes = std::fs::read(&lumix).unwrap();
    let at = bytes.len() / 2;
    bytes[at] ^= 0x10;
    std::fs::write(&lumix, &bytes).unwrap();
    assert_ne!(print(&lumix, HALF), own[0]);
    // A file ending before its pixels do fails as a whole, whichever core meets its end.
    std::fs::write(&lumix, &bytes[..at]).unwrap();
    assert!(developed(&lumix, 1.0, HALF, Neutral::Negative, Route::PLATFORM, &|| {}).is_err_and(|e| e == DecodeError(source::IO_ERROR)));
    let _ = std::fs::remove_dir_all(&dir);
}
