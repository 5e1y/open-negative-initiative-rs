//! The export spaces: four matrix spaces, or an ICC profile for a paper or a lab's printer.

use std::path::Path;
use std::sync::LazyLock;

use moxcms::{ColorProfile, LocalizableString, ProfileText, Xyzd};

use crate::curve::Curve;
use crate::pcs::{self, Mat3};
use crate::profile::OutputProfile;
use crate::working::WORKING_TO_PCS;

/// A matrix space's profile as its file embeds it, read back so the conversion uses the very
/// colorants the file states, rounded to the ICC's 16-bit fractions.
fn write(made: ColorProfile) -> Option<(Vec<u8>, ColorProfile)> {
    let data = made.encode().ok()?;
    let read = ColorProfile::new_from_slice(&data).ok()?;
    Some((data, read))
}

/// The working space, linear Rec. 2020 on D65, as a file embeds it: a scan written in it reads back as the light it holds.
pub fn linear_working_icc() -> Option<Vec<u8>> {
    let mut p = ColorProfile::new_bt2020();
    let linear = moxcms::ToneReprCurve::Lut(vec![]);
    (p.red_trc, p.green_trc, p.blue_trc) = (Some(linear.clone()), Some(linear.clone()), Some(linear));
    p.encode().ok()
}

static SRGB: LazyLock<Option<(Vec<u8>, ColorProfile)>> = LazyLock::new(|| write(ColorProfile::new_srgb()));
static DISPLAY_P3: LazyLock<Option<(Vec<u8>, ColorProfile)>> = LazyLock::new(|| write(ColorProfile::new_display_p3()));
static ADOBE_RGB: LazyLock<Option<(Vec<u8>, ColorProfile)>> = LazyLock::new(|| write(ColorProfile::new_adobe_rgb()));
static PRO_PHOTO: LazyLock<Option<(Vec<u8>, ColorProfile)>> = LazyLock::new(|| write(ColorProfile::new_pro_photo_rgb()));

/// The PCS white, which a version 4 profile states as its media's white: a grey has no colorant to adapt.
const D50: Xyzd = Xyzd { x: 0.9642, y: 1.0, z: 0.8249 };

/// A matrix space's grey profile: the curve its three channels share, read back from its file, on D50.
fn greyed(rgb: &LazyLock<Option<(Vec<u8>, ColorProfile)>>, name: &str) -> Option<(Vec<u8>, ColorProfile)> {
    let mut grey = ColorProfile::new_gray_with_gamma(1.0);
    grey.gray_trc = rgb.as_ref()?.1.green_trc.clone();
    (grey.white_point, grey.media_white_point, grey.chromatic_adaptation) = (D50, Some(D50), None);
    grey.description = Some(ProfileText::Localizable(vec![LocalizableString::new("en".into(), "US".into(), name.into())]));
    write(grey)
}

static SRGB_GREY: LazyLock<Option<(Vec<u8>, ColorProfile)>> = LazyLock::new(|| greyed(&SRGB, "sGray"));
static DISPLAY_P3_GREY: LazyLock<Option<(Vec<u8>, ColorProfile)>> = LazyLock::new(|| greyed(&DISPLAY_P3, "sGray"));
static ADOBE_RGB_GREY: LazyLock<Option<(Vec<u8>, ColorProfile)>> = LazyLock::new(|| greyed(&ADOBE_RGB, "Gray Gamma 2.2"));
static PRO_PHOTO_GREY: LazyLock<Option<(Vec<u8>, ColorProfile)>> = LazyLock::new(|| greyed(&PRO_PHOTO, "Gray Gamma 1.8"));

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Space {
    Srgb,
    DisplayP3,
    AdobeRgb,
    ProPhoto,
    Profile(OutputProfile),
}

impl Space {
    pub const BUILT_IN: [Space; 4] = [Space::Srgb, Space::DisplayP3, Space::AdobeRgb, Space::ProPhoto];

    /// So wide that one 8-bit step is a visible band: written in TIFF 16-bit only.
    pub fn needs_sixteen_bits(&self) -> bool {
        *self == Space::ProPhoto
    }

    pub fn id(&self) -> String {
        self.key()
    }

    pub fn paper(&self) -> Option<&OutputProfile> {
        match self {
            Space::Profile(p) if OutputProfile::is_printer_at(Path::new(&p.path)) => Some(p),
            _ => None,
        }
    }

    pub fn title(&self) -> String {
        match self {
            Space::Srgb => "sRGB".into(),
            Space::DisplayP3 => "Display P3".into(),
            Space::AdobeRgb => "Adobe RGB".into(),
            Space::ProPhoto => "ProPhoto".into(),
            Space::Profile(p) => p.name.clone(),
        }
    }

    pub fn key(&self) -> String {
        match self {
            Space::Srgb => "srgb".into(),
            Space::DisplayP3 => "p3".into(),
            Space::AdobeRgb => "adobergb".into(),
            Space::ProPhoto => "prophoto".into(),
            Space::Profile(p) => format!("icc:{}", p.path),
        }
    }

    /// The stored key read back; a profile keeps its path even once the file is gone, so the
    /// export reports it missing instead of quietly writing sRGB.
    pub fn from_key(key: &str) -> Option<Space> {
        if let Some(path) = key.strip_prefix("icc:") {
            // A profile on disk but no print target reads as the default: Custom takes printers only.
            if Path::new(path).exists() && !OutputProfile::is_printer_at(Path::new(path)) {
                return None;
            }
            return Some(Space::Profile(OutputProfile::new(path)));
        }
        Self::BUILT_IN.into_iter().find(|s| s.key() == key)
    }

    pub(crate) fn written(&self) -> Option<&'static (Vec<u8>, ColorProfile)> {
        let held = match self {
            Space::Srgb => &SRGB,
            Space::DisplayP3 => &DISPLAY_P3,
            Space::AdobeRgb => &ADOBE_RGB,
            Space::ProPhoto => &PRO_PHOTO,
            Space::Profile(_) => return None,
        };
        held.as_ref()
    }

    /// The grey profile of a one-channel file in this space; `None` for a printer's, whose channels are its inks'.
    fn grey_written(&self) -> Option<&'static (Vec<u8>, ColorProfile)> {
        let held = match self {
            Space::Srgb => &SRGB_GREY,
            Space::DisplayP3 => &DISPLAY_P3_GREY,
            Space::AdobeRgb => &ADOBE_RGB_GREY,
            Space::ProPhoto => &PRO_PHOTO_GREY,
            Space::Profile(_) => return None,
        };
        held.as_ref()
    }

    /// The space's ICC profile; `None` only for a profile whose file cannot be read.
    pub fn icc_profile(&self) -> Option<ColorProfile> {
        match self {
            Space::Profile(p) => p.loaded().map(|l| l.profile.clone()),
            matrix => matrix.written().map(|w| w.1.clone()),
        }
    }

    /// The bytes a file in this space embeds.
    pub fn icc_data(&self) -> Option<Vec<u8>> {
        match self {
            Space::Profile(p) => p.loaded().map(|l| l.data.clone()),
            matrix => matrix.written().map(|w| w.0.clone()),
        }
    }

    /// The bytes a one-channel file in this space embeds.
    pub fn grey_icc_data(&self) -> Option<Vec<u8>> {
        self.grey_written().map(|w| w.0.clone())
    }

    /// Working light to the space's own linear light; `None` for a profile.
    pub fn from_working(&self) -> Option<Mat3> {
        if let Space::Profile(_) = self {
            return None;
        }
        let colorants = self.icc_profile()?.rgb_to_xyz_matrix().v;
        Some(pcs::matmul(&pcs::inverse(&colorants)?, &WORKING_TO_PCS))
    }

    /// Working-space RGBA as a matrix space writes it: clipped, then on the space's own curve.
    pub fn encoded(&self, pixels: &[f32]) -> Option<Vec<f32>> {
        let m = self.from_working()?;
        let profile = self.icc_profile()?;
        let curves: Vec<Curve> = [&profile.red_trc, &profile.green_trc, &profile.blue_trc]
            .iter()
            .map(|t| Curve::new(t.as_ref()?))
            .collect::<Option<_>>()?;
        let mut out = pixels.to_vec();
        for p in out.chunks_exact_mut(4) {
            let linear = pcs::mul_f32(&m, [p[0], p[1], p[2]]);
            for c in 0..3 {
                p[c] = (curves[c].inverse(linear[c].clamp(0.0, 1.0) as f64) as f32).clamp(0.0, 1.0);
            }
        }
        Some(out)
    }

    /// Working-space RGBA as a one-channel file writes it: the luminance of what `encoded` writes, each channel
    /// clipped, weighed by the space's own Y as a CMM reads the colour file into its grey.
    pub fn grey_encoded(&self, pixels: &[f32]) -> Option<Vec<f32>> {
        let m = self.from_working()?;
        let weights = self.icc_profile()?.rgb_to_xyz_matrix().v[1];
        let curve = Curve::new(self.grey_written()?.1.gray_trc.as_ref()?)?;
        let grey = |p: &[f32]| {
            let linear = pcs::mul_f32(&m, [p[0], p[1], p[2]]);
            let light: f64 = (0..3).map(|c| weights[c] * f64::from(linear[c].clamp(0.0, 1.0))).sum();
            (curve.inverse(light) as f32).clamp(0.0, 1.0)
        };
        Some(pixels.chunks_exact(4).map(grey).collect())
    }
}
