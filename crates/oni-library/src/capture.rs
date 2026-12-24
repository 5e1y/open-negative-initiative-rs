//! `CaptureExposure`: how a scan was exposed when it was digitised, read off its EXIF. A roll is
//! measured as one only if every frame was captured alike; an automatic camera captures each apart.

use crate::exif::Exposure;
use std::path::Path;

#[derive(Debug, Clone, Copy)]
pub struct CaptureExposure {
    pub shutter: f64,
    /// None through a lens that tells the camera nothing, an enlarger's or an adapted one.
    pub aperture: Option<f64>,
    pub iso: f64,
    /// Where the white level a decode is divided by lies in the counts' range, 1 where the file is not divided by one.
    pub reach: f64,
}

/// The settings alone: a body's black level drifts by a count between two frames shot alike, and `reach` with it.
impl PartialEq for CaptureExposure {
    fn eq(&self, other: &Self) -> bool {
        (self.shutter, self.aperture, self.iso) == (other.shutter, other.aperture, other.iso)
    }
}

impl CaptureExposure {
    /// How far this decode is brighter than `other`'s for the same light, in stops: twice the shutter or the ISO is one more,
    /// one stop of aperture one fewer. An aperture only one of them tells is taken as the other's.
    pub fn stops_past(&self, other: &CaptureExposure) -> f32 {
        if self == other {
            return 0.0;
        }
        let aperture = self.aperture.zip(other.aperture).map_or(0.0, |(own, its)| 2.0 * (own / its).log2());
        ((self.shutter / other.shutter).log2() + (self.iso / other.iso).log2() - (self.reach / other.reach).log2() - aperture) as f32
    }

    /// As a photographer writes it: `1/50 s, f/5.6, ISO 100`.
    pub fn label(&self) -> String {
        let speed = if self.shutter >= 1.0 { format!("{:.1} s", self.shutter) } else { format!("1/{} s", (1.0 / self.shutter).round() as i64) };
        let aperture = self.f_number().map(|f| format!("{f}, ")).unwrap_or_default();
        format!("{speed}, {aperture}ISO {}", self.iso.round() as i64)
    }

    /// The aperture as a photographer writes it: `f/5.6`, `f/11`.
    pub fn f_number(&self) -> Option<String> {
        self.aperture.map(|a| if a < 10.0 { format!("f/{a:.1}") } else { format!("f/{a:.0}") })
    }

    /// The settings a file tells, none where it tells no shutter or no ISO.
    pub fn told(told: Exposure, reach: f64) -> Option<CaptureExposure> {
        Some(CaptureExposure { shutter: told.shutter?, aperture: told.aperture, iso: told.iso?, reach })
    }

    /// The exposure of a file that is no camera RAW, off its EXIF; a RAW's is `oni_engine::prepare::captures::read`.
    pub fn read(path: &Path) -> Option<CaptureExposure> {
        CaptureExposure::told(crate::exif::exposure(path), 1.0)
    }

    /// The settings most of the roll shares; on a tie the first met, as `max(by:)` keeps it.
    pub fn common(captures: &[Option<CaptureExposure>]) -> Option<CaptureExposure> {
        let read: Vec<CaptureExposure> = captures.iter().flatten().copied().collect();
        let count = |c: &CaptureExposure| read.iter().filter(|o| *o == c).count();
        let mut best: Option<(CaptureExposure, usize)> = None;
        for c in &read {
            let n = count(c);
            if best.is_none_or(|(_, m)| m < n) {
                best = Some((*c, n));
            }
        }
        best.map(|(c, _)| c)
    }

    /// Each frame's stops past the roll's common settings; a frame whose EXIF reads nothing stays at zero.
    pub fn offsets(captures: &[Option<CaptureExposure>]) -> Vec<f32> {
        let Some(common) = Self::common(captures) else { return vec![0.0; captures.len()] };
        captures.iter().map(|c| c.map_or(0.0, |c| c.stops_past(&common))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `CaptureExposure.selfCheck`, its arithmetic part; the render part lives with the pipeline.
    #[test]
    fn a_capture_reads_in_stops_against_the_settings_most_of_its_roll_shares() {
        let base = CaptureExposure { shutter: 1.0 / 50.0, aperture: Some(5.6), iso: 100.0, reach: 1.0 };
        let longer = CaptureExposure { shutter: 1.0 / 25.0, ..base };
        let faster = CaptureExposure { iso: 200.0, ..base };
        let closed = CaptureExposure { aperture: Some(8.0), ..base };
        assert!((longer.stops_past(&base) - 1.0).abs() < 1e-6 && (faster.stops_past(&base) - 1.0).abs() < 1e-6);
        assert!((closed.stops_past(&base) + 1.029).abs() < 0.01);
        let found = CaptureExposure::offsets(&[Some(base), Some(longer), Some(base), None, Some(closed)]);
        let expected = [0.0, 1.0, 0.0, 0.0, closed.stops_past(&base)];
        assert!(found.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-6), "{found:?}");
        // Twin: a roll led by its odd frame still reads against the others.
        assert_eq!(CaptureExposure::offsets(&[Some(longer), Some(base), Some(base)]), vec![1.0, 0.0, 0.0]);
        assert_eq!(base.label(), "1/50 s, f/5.6, ISO 100");
        assert_eq!(CaptureExposure { shutter: 2.0, aperture: Some(11.0), iso: 400.0, reach: 1.0 }.label(), "2.0 s, f/11, ISO 400");
        // A tie keeps the first met.
        assert_eq!(CaptureExposure::common(&[Some(longer), Some(base)]), Some(longer));
    }

    /// A lens that tells no aperture leaves the shutter and the ISO to even the roll on.
    #[test]
    fn a_lens_that_tells_no_aperture_is_evened_on_what_the_camera_tells() {
        let told = Exposure { shutter: Some(1.0 / 50.0), aperture: None, iso: Some(100.0) };
        let base = CaptureExposure::told(told, 1.0).unwrap();
        let longer = CaptureExposure { shutter: 1.0 / 25.0, ..base };
        assert_eq!(base.label(), "1/50 s, ISO 100");
        assert!((CaptureExposure::offsets(&[Some(base), Some(base), Some(longer)])[2] - 1.0).abs() < 1e-6);
        // One frame alone telling its aperture is read as the others', not as fifty-six times their light.
        assert_eq!(CaptureExposure { aperture: Some(5.6), ..base }.stops_past(&base), 0.0);
        // Twins: a camera that tells no shutter or no ISO evens nothing.
        assert!(CaptureExposure::told(Exposure { shutter: None, ..told }, 1.0).is_none() && CaptureExposure::told(Exposure { iso: None, ..told }, 1.0).is_none());
    }

    /// The Lumix S1R writes ISO 50 as ISO 100 at half the counts under half the white level: one decode for one light.
    #[test]
    fn an_iso_under_a_body_s_lowest_counts_for_what_its_decode_gives() {
        let base = CaptureExposure { shutter: 1.0 / 100.0, aperture: Some(5.6), iso: 100.0, reach: 15810.0 / 16384.0 };
        let pulled = CaptureExposure { iso: 50.0, reach: 7936.0 / 16384.0, ..base };
        assert!(pulled.stops_past(&base).abs() < 0.01, "{}", pulled.stops_past(&base));
        // Twin: on the ISO alone the same light would read a stop apart.
        assert!((CaptureExposure { reach: base.reach, ..pulled }.stops_past(&base) + 1.0).abs() < 1e-6);
        // A black level a count away is no other capture.
        let drifted = CaptureExposure { reach: 15809.0 / 16384.0, ..base };
        assert_eq!((drifted == base, drifted.stops_past(&base)), (true, 0.0));
    }
}
