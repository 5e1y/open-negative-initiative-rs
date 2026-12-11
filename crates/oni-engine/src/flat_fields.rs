//! `CustomFlatFields`: the masks loaded by hand, kept as float TIFFs named by their content and laid
//! on every frame naming them; `remembered`, the three sliders a hand last left, per machine.

use crate::preferences::Preferences;
use oni_i18n::tr;
use oni_pipeline::flat_field::Mask;
use oni_settings::frame::{FlatField, RgbPasses};
use oni_settings::sidecar;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// One mask in `masks.json`: its content id, the name it shows, and whether it is made of passes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    #[serde(rename = "perChannel", default, skip_serializing_if = "Option::is_none")]
    pub per_channel: Option<bool>,
}

/// Why a flat field could not be made from the frames picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Undecodable,
    Unwritable,
}

impl Failure {
    pub fn message(self) -> &'static str {
        match self {
            Failure::Undecodable => tr("This file could not be decoded as a picture."),
            Failure::Unwritable => tr("The mask could not be saved in the app's folder."),
        }
    }
}

/// A decode at the preview's side: width, height and working-light pixels, row 0 at the top.
pub type Picture = (usize, usize, Vec<[f32; 4]>);

pub fn folder(support: &Path) -> PathBuf {
    support.join("FlatFields")
}

pub fn index(support: &Path) -> PathBuf {
    folder(support).join("masks.json")
}

pub fn file(support: &Path, id: &str) -> PathBuf {
    folder(support).join(format!("{id}.tiff"))
}

/// Where a photograph taken as a mask goes once it leaves the library.
pub fn presets(support: &Path) -> PathBuf {
    support.join("FlatField Presets")
}

/// The list as the support folder keeps it; empty when there is none or it does not read, one that does
/// not read set aside before the next write.
pub fn entries(support: &Path) -> Vec<Entry> {
    oni_library::read_json(&index(support)).unwrap_or_default()
}

/// Through a sibling and a rename, so a reader never meets half a list.
fn write_entries(support: &Path, list: &[Entry]) -> bool {
    serde_json::to_vec(list).is_ok_and(|data| oni_settings::atomic::write_atomically(&index(support), &data).is_ok())
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The first 8 bytes of the content's SHA-256 in hex; a triplet's pass names enter it, so its
/// mask is not its lead pass's.
pub(crate) fn id_of(source: &[u8], passes: Option<&RgbPasses>) -> String {
    let mut hash = Sha256::new();
    hash.update(source);
    if let Some(p) = passes {
        hash.update(format!("rgb:{}|{}|{}", p.red, p.green, p.blue).as_bytes());
    }
    hash.finalize()[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// The passes a lead's sidecar names; a sidecar naming none is not parsed.
pub(crate) fn passes_named_by(lead: &Path) -> Option<RgbPasses> {
    let data = sidecar::pending::encoded(lead).or_else(|| std::fs::read(sidecar::url_for(lead)).ok())?;
    let key = b"\"rgbPasses\"";
    if !data.windows(key.len()).any(|w| w == key) {
        return None;
    }
    sidecar::read(lead, oni_decode::decodes_via_mosaic(lead)).ok()?.settings.rgb_passes
}

/// Decoded once by `decode` at the preview's side and kept as a half-float
/// TIFF in working light under its content id; a file loaded before returns its entry. Disk and decode work.
pub fn load(support: &Path, source: &Path, decode: impl FnOnce(&Path) -> Option<Picture>) -> Result<Entry, Failure> {
    let bytes = std::fs::read(source).map_err(|_| Failure::Undecodable)?;
    let passes = passes_named_by(source);
    let id = id_of(&bytes, passes.as_ref());
    drop(bytes);
    let mut list = entries(support);
    if let Some(known) = list.iter().find(|e| e.id == id)
        && file(support, &id).exists()
    {
        return Ok(known.clone());
    }
    let (width, height, pixels) = decode(source).ok_or(Failure::Undecodable)?;
    std::fs::create_dir_all(folder(support)).map_err(|_| Failure::Unwritable)?;
    // No metadata: a RAW's EXIF, serial number included, has no business in a mask.
    let icc = oni_colour::working::working_profile().encode().unwrap_or_default();
    let tiff = oni_export::tiff::encoded_half(width, height, &pixels, &icc).ok_or(Failure::Unwritable)?;
    // Through a sibling and a rename: a mask cut short by a crash would be taken whole by the next load.
    oni_settings::atomic::write_atomically(&file(support, &id), &tiff).map_err(|_| Failure::Unwritable)?;
    let entry = Entry { id: id.clone(), name: stem(source), per_channel: passes.map(|_| true) };
    list.retain(|e| e.id != id);
    list.push(entry.clone());
    if !write_entries(support, &list) {
        return Err(Failure::Unwritable);
    }
    Ok(entry)
}

/// A mask's name changed in the list; its id, hence every frame naming it, stays as it was.
pub fn rename(support: &Path, id: &str, name: &str) {
    let mut list = entries(support);
    let Some(entry) = list.iter_mut().find(|e| e.id == id) else { return };
    entry.name = name.to_string();
    write_entries(support, &list);
}

/// The three sliders as a hand last left them, kept across sessions,
/// since a rig is dialled once and every frame scanned on it wants the same dose and colour.
pub(crate) const SLIDERS_KEY: &str = "flatFieldSliders";

pub fn remembered(preferences: &Preferences) -> Option<[f64; 3]> {
    let list = preferences.value(SLIDERS_KEY)?.as_array()?;
    if list.len() != 3 {
        return None;
    }
    Some([list[0].as_f64()?, list[1].as_f64()?, list[2].as_f64()?])
}

/// `withRemembered`: a frame whose three sliders were never moved takes the colour last dialled;
/// its Amount stays whole and its mask its own.
pub fn with_remembered(f: &FlatField, kept: Option<[f64; 3]>) -> FlatField {
    let untouched = f.amount == FlatField::default().amount && f.temperature == 0.0 && f.tint == 0.0;
    let Some(kept) = kept.filter(|_| untouched) else { return f.clone() };
    let (low, high) = FlatField::COLOUR_RANGE;
    FlatField { temperature: (kept[1] as f32).clamp(low, high), tint: (kept[2] as f32).clamp(low, high), ..f.clone() }
}

/// The mask read with no colour conversion, the stored values already
/// the working space's, and its peaks, `CIAreaMaximum` over the whole mask; `None` once the file is gone.
pub fn read(support: &Path, id: &str) -> Option<Mask> {
    let (width, height, pixels) = read_tiff(&file(support, id))?;
    let peaks = pixels.iter().fold([f32::MIN; 3], |m, p| [m[0].max(p[0]), m[1].max(p[1]), m[2].max(p[2])]);
    let per_channel = entries(support).iter().any(|e| e.id == id && e.per_channel == Some(true));
    Some(Mask { width, height, pixels, peaks, per_channel })
}

/// A mask's TIFF, in working light, half or single float, read as it stands, row 0 at the top.
pub fn read_tiff(path: &Path) -> Option<(u32, u32, Vec<[f32; 4]>)> {
    let mut decoder = tiff::decoder::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?)).ok()?;
    let (width, height) = decoder.dimensions().ok()?;
    let channels = match decoder.colortype().ok()? {
        tiff::ColorType::RGBA(_) => 4,
        tiff::ColorType::RGB(_) => 3,
        tiff::ColorType::Gray(_) => 1,
        _ => return None,
    };
    let samples: Vec<f32> = match decoder.read_image().ok()? {
        tiff::decoder::DecodingResult::F16(v) => v.into_iter().map(f32::from).collect(),
        tiff::decoder::DecodingResult::F32(v) => v,
        tiff::decoder::DecodingResult::U16(v) => v.into_iter().map(|s| f32::from(s) / 65535.0).collect(),
        tiff::decoder::DecodingResult::U8(v) => v.into_iter().map(|s| f32::from(s) / 255.0).collect(),
        _ => return None,
    };
    if samples.len() != (width * height) as usize * channels {
        return None;
    }
    let pixels: Vec<[f32; 4]> = samples
        .chunks_exact(channels)
        .map(|c| {
            let v = |i: usize| c[i.min(channels - 1)];
            [v(0), v(1), v(2), if channels == 4 { c[3] } else { 1.0 }]
        })
        .collect();
    Some((width, height, pixels))
}

#[cfg(test)]
mod tests;
