//! The cameras added to LibRaw's colour table read their own matrix, and every camera the table named
//! before reads the entry it read then: the table is read at the first entry whose model prefixes the camera's.

use std::ffi::CString;
use std::os::raw::{c_char, c_float, c_int};

// Links LibRaw's archive; that crate holds no Rust to name.
use oni_libraw as _;

unsafe extern "C" {
    fn oni_table_matrix(maker: *const c_char, model: *const c_char, xyz: *mut c_float) -> c_int;
}

const TABLE: &str = include_str!("../libraw/src/tables/colordata.cpp");

/// LibRaw 0.22.2's 811 entries, three of them built for Raspberry Pi alone, and the ten added; an entry
/// commented out is none.
const ENTRIES: usize = 821;

/// The entries added from upstream's table, each its maker as LibRaw and its table spell it, its model and
/// its matrix in ten-thousandths: without them a decode of these cameras finds no matrix.
const ADDED: [(&str, &str, [i32; 9]); 10] = [
    ("Canon", "EOS C50", [8309, -1786, -1095, -4851, 12736, 2353, -956, 1911, 5534]),
    ("Canon", "PowerShot V1", [12600, -4747, -2027, -6110, 15868, -29, 110, 479, 6011]),
    ("Fujifilm", "X-E5", [11809, -5358, -1141, -4248, 12164, 2343, -514, 1097, 5848]),
    ("Hasselblad", "100-22-Coated6", [6468, -1899, -545, -4526, 12267, 2542, -388, 1276, 6096]),
    ("Leica", "Q3 43", [11111, -3816, -1057, -3750, 12107, 1829, -947, 1868, 4645]),
    ("Leica", "Q3", [6903, -824, -903, -3786, 13084, 687, -714, 1430, 3055]),
    ("Nikon", "Z50_2", [11640, -4829, -1079, -5107, 13006, 2325, -972, 1711, 7380]),
    ("Nikon", "Z5_2", [13133, -5542, -1280, -4325, 12543, 1972, 34, 792, 7662]),
    ("Nikon", "ZR", [11206, -4286, -941, -4879, 12847, 2251, -745, 1654, 7374]),
    ("Olympus", "OM-3", [9090, -3591, -756, -3252, 11396, 2109, -318, 1059, 5606]),
];

/// The matrix the built LibRaw gives `model` of `maker`, in ten-thousandths; `None` where no entry matches.
fn matrix(maker: &str, model: &str) -> Option<[i32; 9]> {
    let (maker, model) = (CString::new(maker).unwrap(), CString::new(model).unwrap());
    let mut xyz = [0.0f32; 9];
    let found = unsafe { oni_table_matrix(maker.as_ptr(), model.as_ptr(), xyz.as_mut_ptr()) };
    assert!(found >= 0, "LibRaw names no maker {maker:?}");
    (found == 1).then(|| xyz.map(|v| (v * 10_000.0).round() as i32))
}

/// `source` without its comments, a string's text kept whole.
fn uncommented(source: &str) -> String {
    let (mut out, mut chars, mut quoted) = (String::new(), source.chars().peekable(), false);
    while let Some(c) = chars.next() {
        match (quoted, c, chars.peek().copied()) {
            (false, '/', Some('/')) => while chars.next_if(|&n| n != '\n').is_some() {},
            (false, '/', Some('*')) => {
                chars.next();
                let mut last = ' ';
                for n in chars.by_ref() {
                    if last == '*' && n == '/' {
                        break;
                    }
                    last = n;
                }
            }
            _ => {
                quoted ^= c == '"';
                out.push(c);
            }
        }
    }
    out
}

/// The table's entries in its order, each its maker as the table spells it and its model prefix.
fn entries(code: &str) -> Vec<(&str, &str)> {
    let start = code.find("table[] = {").expect("the table");
    let table = &code[start..start + code[start..].find("};").expect("its end")];
    table
        .split("LIBRAW_CAMERAMAKER_")
        .skip(1)
        .map(|e| (e[..e.find(',').unwrap()].trim(), e.split('"').nth(1).unwrap()))
        .collect()
}

/// The first entry of `table` whose prefix starts `model`, ignoring case, as LibRaw's `adobe_coeff` reads it.
fn first<'a>(table: &[(&'a str, &'a str)], maker: &str, model: &str) -> Option<(&'a str, &'a str)> {
    let starts = |p: &str| model.len() >= p.len() && model.as_bytes()[..p.len()].eq_ignore_ascii_case(p.as_bytes());
    table.iter().copied().find(|&(m, p)| m == maker && starts(p))
}

/// Each model the table names that reads another entry than without `added`; an added one that some
/// other entry matched before, or that reads another entry than its own.
fn moved(table: &[(&str, &str)], added: &[(&str, &str)]) -> Vec<String> {
    let before: Vec<_> = table.iter().copied().filter(|e| !added.contains(e)).collect();
    let moves = |&(maker, model): &(&str, &str)| {
        let (now, then) = (first(table, maker, model), first(&before, maker, model));
        if added.contains(&(maker, model)) { then.is_some() || now != Some((maker, model)) } else { now != then }
    };
    table.iter().filter(|&e| moves(e)).map(|(maker, model)| format!("{maker} {model}")).collect()
}

#[test]
fn each_added_camera_reads_its_own_matrix() {
    for (maker, model, own) in ADDED {
        assert_eq!(matrix(maker, model), Some(own), "{maker} {model}");
    }
    // The C50's model prefixes the C500's, so its entry lies after the C500's: the C500 keeps its own.
    assert_eq!(matrix("Canon", "EOS C500"), Some([17851, -10604, 922, -7425, 16662, 763, -3660, 3636, 22278]));
    // Twins: a camera no entry names reads none, which a decode reports as no colour matrix; the X-T30 III,
    // left on the X-T3's entry, reads that one, not the matrix upstream gives it.
    assert_eq!(matrix("Fujifilm", "X-E0"), None);
    assert_eq!(matrix("Fujifilm", "X-T30 III"), matrix("Fujifilm", "X-T3"));
    assert_ne!(matrix("Fujifilm", "X-T30 III"), Some([12836, -5909, -1032, -3087, 11132, 2236, -35, 872, 5330]));
}

#[test]
fn no_camera_the_table_named_moves() {
    let code = uncommented(TABLE);
    let table = entries(&code);
    let added: Vec<_> = ADDED.iter().map(|&(maker, model, _)| (maker, model)).collect();
    assert_eq!(table.len(), ENTRIES);
    assert!(added.iter().all(|e| table.contains(e)));
    assert_eq!(moved(&table, &added), Vec::<String>::new());
    // Twins: the C50's entry above the C500's takes the C500; an X-T30 III entry where upstream lays it,
    // above the X-T3's, takes that camera from the X-T3's matrix.
    let mut above = table.clone();
    let c50 = above.remove(above.iter().position(|&e| e == ("Canon", "EOS C50")).unwrap());
    above.insert(above.iter().position(|&e| e == ("Canon", "EOS C500")).unwrap(), c50);
    assert_eq!(moved(&above, &added), ["Canon EOS C500"]);
    let mut more = table.clone();
    more.insert(more.iter().position(|&e| e == ("Fujifilm", "X-T3")).unwrap(), ("Fujifilm", "X-T30 III"));
    let more_added: Vec<_> = added.iter().copied().chain([("Fujifilm", "X-T30 III")]).collect();
    assert_eq!(moved(&more, &more_added), ["Fujifilm X-T30 III"]);
}
