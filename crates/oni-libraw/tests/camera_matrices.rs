//! The cameras added to LibRaw's colour table read their own matrix, a file's model name normalised as a decode does,
//! and every camera the table named before reads the entry it read then: the first whose model prefixes the camera's.

use std::ffi::CString;
use std::os::raw::{c_char, c_float, c_int};

// Links LibRaw's archive; that crate holds no Rust to name.
use oni_libraw as _;

unsafe extern "C" {
    fn oni_table_matrix(maker: *const c_char, model: *const c_char, xyz: *mut c_float) -> c_int;
    fn oni_file_matrix(maker: *const c_char, model: *const c_char, xyz: *mut c_float) -> c_int;
}

const TABLE: &str = include_str!("../libraw/src/tables/colordata.cpp");

/// LibRaw 0.22.2's 811 entries, three of them built for Raspberry Pi alone, and the 23 added; an entry
/// commented out is none.
const ENTRIES: usize = 834;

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

/// The entries added from upstream's table for cameras that read a neighbour's matrix without them, each with
/// the neighbour's model: their own colours, renders made on the neighbour's moving (owner's call).
const OWN: [(&str, &str, [i32; 9], &str); 13] = [
    ("Canon", "EOS R50 V", [9089, -1810, -1209, -4294, 12116, 2454, -498, 1862, 4923], "EOS R50"),
    ("Canon", "EOS R6 Mark III", [8309, -1786, -1095, -4851, 12736, 2353, -956, 1911, 5534], "EOS R6 Mark II"),
    ("Fujifilm", "GFX 100RF", [12806, -5779, -1110, -3546, 11507, 2318, -177, 996, 5715], "GFX 100"),
    ("Fujifilm", "X-T30 III", [12836, -5909, -1032, -3087, 11132, 2236, -35, 872, 5330], "X-T3"),
    ("Olympus", "OM-1 Mark II", [9090, -3591, -756, -3252, 11396, 2109, -318, 1059, 5606], "OM-1"),
    ("Olympus", "OM-5 Mark II", [12008, -5230, -1123, -2265, 10496, 2046, 69, 734, 4938], "OM-5"),
    ("Panasonic", "DC-S1RM2", [9941, -4056, -871, -3745, 11604, 2433, -254, 1132, 5526], "DC-S1R"),
    ("Panasonic", "DC-S1M2ES", [11333, -4794, -1062, -3912, 12027, 2115, 42, 784, 5904], "DC-S1"),
    ("Panasonic", "DC-S1M2", [10730, -4442, -922, -4478, 12504, 2199, -380, 1198, 6039], "DC-S1"),
    ("Sony", "DSC-RX1RM3", [9034, -3490, -777, -4004, 11841, 2448, -484, 1352, 5552], "DSC-RX1R"),
    ("Sony", "ILCE-1M2", [10058, -4074, -932, -4777, 12731, 2274, -544, 1282, 6102], "ILCE-1"),
    ("Sony", "ILCE-7RM6", [11765, -5595, -1192, -3689, 11507, 2485, 51, 681, 5731], "ILCE-7R"),
    ("Sony", "ILCE-7M5", [9089, -3577, -787, -3563, 11326, 2557, -114, 928, 5904], "ILCE-7"),
];

/// The matrix the built LibRaw gives `model` of `maker`, in ten-thousandths; `None` where no entry matches.
fn matrix(maker: &str, model: &str) -> Option<[i32; 9]> {
    looked(oni_table_matrix, maker, model)
}

/// `matrix` for `model` as a file names it, normalised as a decode does before its lookup.
fn file_matrix(maker: &str, model: &str) -> Option<[i32; 9]> {
    looked(oni_file_matrix, maker, model)
}

fn looked(lookup: unsafe extern "C" fn(*const c_char, *const c_char, *mut c_float) -> c_int, maker: &str, model: &str) -> Option<[i32; 9]> {
    let (maker, model) = (CString::new(maker).unwrap(), CString::new(model).unwrap());
    let mut xyz = [0.0f32; 9];
    let found = unsafe { lookup(maker.as_ptr(), model.as_ptr(), xyz.as_mut_ptr()) };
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

/// Each model the table names that reads another entry than without `added`; an added one that reads another entry
/// than its own, or before them another than `neighbour` gives it, none where it names none.
fn moved(table: &[(&str, &str)], added: &[(&str, &str)], neighbour: impl Fn(&str, &str) -> Option<&'static str>) -> Vec<String> {
    let before: Vec<_> = table.iter().copied().filter(|e| !added.contains(e)).collect();
    let moves = |&(maker, model): &(&str, &str)| {
        let (now, then) = (first(table, maker, model), first(&before, maker, model));
        if !added.contains(&(maker, model)) {
            return now != then;
        }
        now != Some((maker, model)) || then.map(|(_, read)| read) != neighbour(maker, model)
    };
    table.iter().filter(|&e| moves(e)).map(|(maker, model)| format!("{maker} {model}")).collect()
}

/// `table` with `lower`'s entry moved right above `upper`'s.
fn swapped<'a>(table: &[(&'a str, &'a str)], lower: (&str, &str), upper: (&str, &str)) -> Vec<(&'a str, &'a str)> {
    let mut out = table.to_vec();
    let moving = out.remove(out.iter().position(|&e| e == lower).unwrap());
    out.insert(out.iter().position(|&e| e == upper).unwrap(), moving);
    out
}

/// The neighbour an added camera read before its own entry, from `OWN`.
fn neighbour(maker: &str, model: &str) -> Option<&'static str> {
    OWN.iter().find(|o| o.0 == maker && o.1 == model).map(|o| o.3)
}

#[test]
fn each_added_camera_reads_its_own_matrix() {
    let added = ADDED.iter().map(|&(maker, model, own)| (maker, model, own)).chain(OWN.iter().map(|&(maker, model, own, _)| (maker, model, own)));
    for (maker, model, own) in added {
        assert_eq!(matrix(maker, model), Some(own), "{maker} {model}");
    }
    // The C50's model prefixes the C500's, so its entry lies after the C500's: the C500 keeps its own.
    assert_eq!(matrix("Canon", "EOS C500"), Some([17851, -10604, 922, -7425, 16662, 763, -3660, 3636, 22278]));
    // Twins: a camera no entry names reads none, which a decode reports as no colour matrix; a neighbour keeps its
    // own, apart from the camera added beside it.
    assert_eq!(matrix("Fujifilm", "X-E0"), None);
    assert_ne!(matrix("Fujifilm", "X-T3"), matrix("Fujifilm", "X-T30 III"));
    assert_eq!(matrix("Fujifilm", "X-T3"), Some([13426, -6334, -1177, -4244, 12136, 2371, -580, 1303, 5980]));
}

#[test]
fn a_file_naming_its_camera_otherwise_reads_its_own_entry() {
    // Fujifilm writes GFX100RF and OM System OM-5MarkII: their names normalised, each reads its own entry.
    let own = |model: &str| OWN.iter().find(|o| o.1 == model).unwrap().2;
    assert_eq!(file_matrix("Fujifilm", "GFX100RF"), Some(own("GFX 100RF")));
    assert_eq!(file_matrix("Olympus", "OM-5MarkII"), Some(own("OM-5 Mark II")));
    assert_eq!(file_matrix("Olympus", "OM-1MarkII"), Some(own("OM-1 Mark II")));
    assert_eq!(file_matrix("Fujifilm", "X-E5"), matrix("Fujifilm", "X-E5"));
    // Twins: a name no alias spells keeps it, read by prefix on the OM-5's entry; one no entry starts reads none.
    assert_eq!(file_matrix("Olympus", "OM-5MarkIII"), matrix("Olympus", "OM-5"));
    assert_eq!(file_matrix("Fujifilm", "GFX100XX"), None);
}

#[test]
fn no_camera_the_table_named_moves() {
    let code = uncommented(TABLE);
    let table = entries(&code);
    let added: Vec<_> = ADDED.iter().map(|&(maker, model, _)| (maker, model)).chain(OWN.iter().map(|&(maker, model, _, _)| (maker, model))).collect();
    assert_eq!(table.len(), ENTRIES);
    assert!(added.iter().all(|e| table.contains(e)));
    assert_eq!(moved(&table, &added, neighbour), Vec::<String>::new());
    // Twins: the C50's entry above the C500's takes the C500; the S1 II's above the S1 IIE's takes the IIE; the
    // X-T30 III said to read nothing before its own entry is caught, as it read the X-T3's.
    assert_eq!(moved(&swapped(&table, ("Canon", "EOS C50"), ("Canon", "EOS C500")), &added, neighbour), ["Canon EOS C500"]);
    assert_eq!(moved(&swapped(&table, ("Panasonic", "DC-S1M2"), ("Panasonic", "DC-S1M2ES")), &added, neighbour), ["Panasonic DC-S1M2ES"]);
    let unread = |maker: &str, model: &str| if model == "X-T30 III" { None } else { neighbour(maker, model) };
    assert_eq!(moved(&table, &added, unread), ["Fujifilm X-T30 III"]);
}
