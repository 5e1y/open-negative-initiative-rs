//! A HEIF or HEIC still read by Heifer: its coded values at their own depth, turned, mirrored and cut
//! by its `irot`, `imir` and `clap`, its profile the ICC it embeds, else the one its `nclx` names.

use crate::Frame;
use crate::plain::Held;
use heifer_isobmff::HeifFile;
use heifer_isobmff::boxes::{ColorInfo, Property};
use moxcms::{CicpColorPrimaries, CicpProfile, ColorProfile, MatrixCoefficients, TransferCharacteristics};
use std::io::Read;
use std::path::Path;

/// Whether the file's `ftyp` names a HEIF still coded in HEVC: `heic` or `heix`, or the generic `mif1`
/// and `mif2` without AVIF's brands, whose decoder is left out.
pub fn claims(path: &Path) -> bool {
    let mut head = [0u8; 64];
    let Ok(n) = std::fs::File::open(path).and_then(|mut f| f.read(&mut head)) else { return false };
    let Some(brands) = brands(&head[..n]) else { return false };
    let has = |b: &[u8; 4]| brands.contains(b);
    has(b"heic") || has(b"heix") || ((has(b"mif1") || has(b"mif2")) && !has(b"avif") && !has(b"avis"))
}

/// The major brand and the compatible ones the `ftyp` box lists within `head`.
fn brands(head: &[u8]) -> Option<Vec<[u8; 4]>> {
    if head.len() < 12 || &head[4..8] != b"ftyp" {
        return None;
    }
    let size = (u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize).clamp(12, head.len());
    let four = |b: &[u8]| [b[0], b[1], b[2], b[3]];
    let compatible = head.get(16..size).unwrap_or_default().chunks_exact(4).map(four);
    Some(std::iter::once(four(&head[8..12])).chain(compatible).collect())
}

/// The upright picture's code values on [0, 1], held at their own depth; `None` for a file
/// Heifer refuses, a cut or damaged one included.
pub fn held(path: &Path) -> Option<Held> {
    let (bytes, _reading) = crate::share::whole(path).ok()?;
    let decoded = heifer::decode(&bytes).ok()?;
    let icc = heifer::read_metadata(&bytes).ok().and_then(|m| m.icc_profile).or_else(|| declared(&bytes));
    let gain_map = heifer::auxiliary_images(&bytes).is_ok_and(|a| a.iter().any(heifer::AuxiliaryImage::is_gain_map));
    let (width, height) = (decoded.width as usize, decoded.height as usize);
    if decoded.data.len() != width * height * 4 {
        return None;
    }
    let (most, alpha) = (decoded.max_value(), decoded.has_alpha);
    let codes = move |from: usize, out: &mut [[f32; 4]]| {
        crate::frame::shared(width, out, |first, rows| {
            for (out, p) in rows.iter_mut().zip(decoded.data[(from + first) * width * 4..].chunks_exact(4)) {
                *out = [p[0], p[1], p[2], if alpha { p[3] } else { most }].map(|v| f32::from(v) / f32::from(most));
            }
        });
    };
    Some(Held { frame: Frame::new(width, height, codes), icc, grey: false, gain_map })
}

/// The upright size, after its transforms, from the container alone.
pub fn size(path: &Path) -> Option<(usize, usize)> {
    let info = heifer::read_info(&std::fs::read(path).ok()?).ok()?;
    Some((info.width as usize, info.height as usize))
}

/// The bits each sample is coded on.
pub fn depth(path: &Path) -> Option<usize> {
    Some(usize::from(heifer::read_info(&std::fs::read(path).ok()?).ok()?.bit_depth))
}

/// The ICC profile an `nclx` names, on the primary item or its grid's first tile; `None` for a pair
/// with no curve or no primaries, such as PQ, which leaves the file undeclared.
fn declared(bytes: &[u8]) -> Option<Vec<u8>> {
    let file = HeifFile::parse(bytes).ok()?;
    let first = file.referenced_items(file.primary_id, b"dimg").first().copied();
    let (primaries, transfer) = [Some(file.primary_id), first].into_iter().flatten().find_map(|id| {
        file.item_properties(id).ok()?.find_map(|p| match p {
            Property::Color(ColorInfo::Nclx { primaries, transfer, .. }) => Some((*primaries, *transfer)),
            _ => None,
        })
    })?;
    let cicp = CicpProfile {
        color_primaries: CicpColorPrimaries::try_from(u8::try_from(primaries).ok()?).ok()?,
        transfer_characteristics: TransferCharacteristics::try_from(u8::try_from(transfer).ok()?).ok()?,
        matrix_coefficients: MatrixCoefficients::Bt709,
        full_range: true,
    };
    // moxcms 0.9.1 answers false even once a pair is laid: its curves, laid last, tell instead.
    let profile = ColorProfile::new_from_cicp(cicp);
    profile.red_trc.is_some().then(|| profile.encode().ok()).flatten()
}

#[cfg(test)]
mod tests;
