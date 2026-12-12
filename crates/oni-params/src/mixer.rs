//! The Colour Mixer: one point per band on a wheel, its angle the hue and its radius the saturation, a second point on
//! its spoke its luminance, grabbed where it is, never jumped to; the band chosen also on three sliders.

use crate::readout::{Readout, Unit, number};
use oni_settings::PipelineSettings;
use oni_settings::spectrogram::{Band, Spectrogram};

/// Where the luminance point rests along its spoke, and how far a full offset moves it.
pub(crate) const LUMA_REST: f64 = 0.5;
pub(crate) const LUMA_REACH: f64 = 0.25;
/// The radius share under which saturation never sinks, so eight greyed bands never pile up.
pub const FLOOR: f64 = 0.12;
/// The wheel's ring inside its square, in points from the edge.
pub(crate) const INSET: f64 = 16.0;
/// Each band's swatch: its centre at saturation 0.85 and full brightness.
pub const SWATCHES: [u32; 8] = [0xff2626ff, 0xff9326ff, 0xffff26ff, 0x26ff26ff, 0x26ffffff, 0x2626ffff, 0x9326ffff, 0xff26ffff];
/// The bands' names, in their order, English; the screen translates them.
pub const BANDS: [&str; 8] = [
    oni_i18n::marked("Red"),
    oni_i18n::marked("Orange"),
    oni_i18n::marked("Yellow"),
    oni_i18n::marked("Green"),
    oni_i18n::marked("Aqua"),
    oni_i18n::marked("Blue"),
    oni_i18n::marked("Purple"),
    oni_i18n::marked("Magenta"),
];
/// The three sliders' names, English; the screen translates them.
pub const FIELDS: [&str; 3] = [oni_i18n::marked("Hue"), oni_i18n::marked("Saturation"), oni_i18n::marked("Luminance")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Tip,
    Luma,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grip {
    pub band: Band,
    pub part: Part,
}

/// The wheel's square side; every reading follows from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub side: f64,
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Wheel {
    pub fn centre(self) -> (f64, f64) {
        (self.side / 2.0, self.side / 2.0)
    }

    pub fn outer(self) -> f64 {
        self.side / 2.0 - INSET
    }

    pub fn fraction_of_saturation(s: f32) -> f64 {
        let (low, high) = Spectrogram::SATURATION_RANGE;
        FLOOR + (1.0 - FLOOR) * f64::from((s - low) / (high - low))
    }

    fn saturation_at(f: f64) -> f32 {
        let (low, high) = Spectrogram::SATURATION_RANGE;
        low + ((f - FLOOR) / (1.0 - FLOOR)) as f32 * (high - low)
    }

    fn luma_fraction(l: f32) -> f64 {
        LUMA_REST + LUMA_REACH * f64::from(l) / f64::from(Spectrogram::LUMA_RANGE.1.max(1e-6))
    }

    /// Hue runs anticlockwise from red at the right.
    pub fn tip(self, band: Band, s: &Spectrogram) -> (f64, f64) {
        let (hue, saturation, _) = s.band(band);
        let r = self.outer() * Self::fraction_of_saturation(saturation);
        let angle = f64::from(band.centre() + hue).to_radians();
        let c = self.centre();
        (c.0 + r * angle.cos(), c.1 - r * angle.sin())
    }

    pub fn position(self, grip: Grip, s: &Spectrogram) -> (f64, f64) {
        let tip = self.tip(grip.band, s);
        if grip.part == Part::Tip {
            return tip;
        }
        let (f, c) = (Self::luma_fraction(s.band(grip.band).2), self.centre());
        (c.0 + (tip.0 - c.0) * f, c.1 + (tip.1 - c.1) * f)
    }

    /// The closest of the sixteen points, at any distance: a press always takes one.
    pub fn nearest(self, at: (f64, f64), s: &Spectrogram) -> Grip {
        let grips = Band::ALL.into_iter().flat_map(|band| [Part::Tip, Part::Luma].map(|part| Grip { band, part }));
        let first = Grip { band: Band::Red, part: Part::Tip };
        grips.fold((first, f64::MAX), |best, g| {
            let d = distance(at, self.position(g, s));
            if d < best.1 { (g, d) } else { best }
        })
        .0
    }

    /// The hue and saturation a point at `at` stands for, held to the band's room.
    fn reading(self, at: (f64, f64), band: Band) -> (f32, f32) {
        let c = self.centre();
        let degrees = (c.1 - at.1).atan2(at.0 - c.0).to_degrees() as f32;
        let offset = (degrees - band.centre() + 540.0).rem_euclid(360.0) - 180.0;
        let (low, high) = band.hue_range();
        let reach = (distance(at, c) / self.outer()).clamp(0.0, 1.0);
        (offset.clamp(low, high), Self::saturation_at(reach))
    }

    /// The luminance a point at `at` stands for, projected on its spoke.
    fn luma_reading(self, at: (f64, f64), band: Band, s: &Spectrogram) -> f32 {
        let (tip, c) = (self.tip(band, s), self.centre());
        let axis = (tip.0 - c.0, tip.1 - c.1);
        let reach = axis.0 * axis.0 + axis.1 * axis.1;
        if reach <= 0.0 {
            return s.band(band).2;
        }
        let along = ((at.0 - c.0) * axis.0 + (at.1 - c.1) * axis.1) / reach;
        ((along - LUMA_REST) / LUMA_REACH) as f32 * Spectrogram::LUMA_RANGE.1
    }
}

/// A grabbed point and where it was: the drag moves it by the pointer's travel from there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grab {
    pub grip: Grip,
    pub origin: (f64, f64),
}

pub fn grab(wheel: Wheel, at: (f64, f64), s: &PipelineSettings) -> Grab {
    let grip = wheel.nearest(at, &s.spectrogram);
    Grab { grip, origin: wheel.position(grip, &s.spectrogram) }
}

fn with_band(s: &PipelineSettings, band: Band, hue: f32, saturation: f32, luma: f32) -> PipelineSettings {
    let mut next = s.clone();
    next.spectrogram.set(band, hue, saturation, luma);
    next
}

/// The settings with the grabbed point moved by `travel`; no travel moves nothing.
pub fn dragged(wheel: Wheel, grab: Grab, travel: (f64, f64), s: &PipelineSettings) -> PipelineSettings {
    if travel == (0.0, 0.0) {
        return s.clone();
    }
    let wanted = (grab.origin.0 + travel.0, grab.origin.1 + travel.1);
    let (mut hue, mut saturation, mut luma) = s.spectrogram.band(grab.grip.band);
    match grab.grip.part {
        Part::Tip => (hue, saturation) = wheel.reading(wanted, grab.grip.band),
        Part::Luma => luma = wheel.luma_reading(wanted, grab.grip.band, &s.spectrogram),
    }
    with_band(s, grab.grip.band, hue, saturation, luma)
}

/// A double click puts back the point's own axes and no other.
pub fn reset(grip: Grip, s: &PipelineSettings) -> PipelineSettings {
    let (hue, saturation, luma) = s.spectrogram.band(grip.band);
    match grip.part {
        Part::Tip => with_band(s, grip.band, 0.0, 0.0, luma),
        Part::Luma => with_band(s, grip.band, hue, saturation, 0.0),
    }
}

/// The bands a hand moved, lit in the tab row.
pub fn marked(s: &PipelineSettings) -> [bool; 8] {
    Band::ALL.map(|b| s.spectrogram.band(b) != (0.0, 0.0, 0.0))
}

/// A slider's range: the band's hue room, then saturation's and luminance's.
pub fn range(field: usize, band: Band) -> (f32, f32) {
    match field {
        0 => band.hue_range(),
        1 => Spectrogram::SATURATION_RANGE,
        _ => Spectrogram::LUMA_RANGE,
    }
}

pub fn value(s: &PipelineSettings, band: Band, field: usize) -> f32 {
    let (h, sat, l) = s.spectrogram.band(band);
    [h, sat, l][field.min(2)]
}

/// The slider's knob on its track, from 0 to 1.
pub fn place(s: &PipelineSettings, band: Band, field: usize) -> f32 {
    let (low, high) = range(field, band);
    ((value(s, band, field) - low) / (high - low)).clamp(0.0, 1.0)
}

/// The band's `field` at `at` of its track.
pub fn slid(s: &PipelineSettings, band: Band, field: usize, at: f32) -> PipelineSettings {
    let (low, high) = range(field, band);
    with_value(s, band, field, low + at.clamp(0.0, 1.0) * (high - low))
}

pub fn with_value(s: &PipelineSettings, band: Band, field: usize, v: f32) -> PipelineSettings {
    let (mut h, mut sat, mut l) = s.spectrogram.band(band);
    match field {
        0 => h = v,
        1 => sat = v,
        _ => l = v,
    }
    with_band(s, band, h, sat, l)
}

/// The band's `field` moved `by` units of its readout's last digit, a degree of hue or a percent, from where it shows.
pub fn stepped(s: &PipelineSettings, band: Band, field: usize, by: i32) -> PipelineSettings {
    let ((low, high), unit) = (range(field, band), if field == 0 { 1.0 } else { 0.01 });
    with_value(s, band, field, (((value(s, band, field) / unit).round() + by as f32) * unit).clamp(low, high))
}

/// The hue in degrees, the others in percent, signed.
pub fn readout(field: usize, v: f32) -> String {
    if field == 0 { number(f64::from(v), 0, true, Unit::Degrees) } else { Readout::SignedPercent.format(v) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHEEL: Wheel = Wheel { side: 308.0 };

    #[test]
    fn the_wheel_is_grabbed_never_jumped_to() {
        let s = PipelineSettings::default();
        let tip = WHEEL.tip(Band::Blue, &s.spectrogram);
        let g = grab(WHEEL, (tip.0 + 6.0, tip.1 + 2.0), &s);
        assert_eq!(g.grip, Grip { band: Band::Blue, part: Part::Tip });
        assert_eq!(dragged(WHEEL, g, (0.0, 0.0), &s), s, "a press with no travel moves nothing");
        // Away from the centre along the spoke: blue grows stronger, its hue kept.
        let out = dragged(WHEEL, g, ((tip.0 - WHEEL.centre().0) * 0.4, (tip.1 - WHEEL.centre().1) * 0.4), &s);
        let (hue, saturation, luma) = out.spectrogram.band(Band::Blue);
        assert!(saturation > 0.2 && hue.abs() < 0.5 && luma == 0.0, "{hue} {saturation} {luma}");
        assert_eq!(marked(&out), [false, false, false, false, false, true, false, false]);
        // Twin: the same travel inward greys it.
        let inward = dragged(WHEEL, g, ((WHEEL.centre().0 - tip.0) * 0.4, (WHEEL.centre().1 - tip.1) * 0.4), &s);
        assert!(inward.spectrogram.band(Band::Blue).1 < -0.2);
    }

    #[test]
    fn a_luminance_point_moves_along_its_spoke_and_a_double_click_rests_its_axis_alone() {
        let s = slid(&PipelineSettings::default(), Band::Green, 0, 0.8);
        let luma = WHEEL.position(Grip { band: Band::Green, part: Part::Luma }, &s.spectrogram);
        let g = grab(WHEEL, luma, &s);
        assert_eq!(g.grip.part, Part::Luma);
        let (tip, c) = (WHEEL.tip(Band::Green, &s.spectrogram), WHEEL.centre());
        let out = dragged(WHEEL, g, ((tip.0 - c.0) * 0.1, (tip.1 - c.1) * 0.1), &s);
        let (hue, _, l) = out.spectrogram.band(Band::Green);
        assert!(l > 0.3 && hue == s.spectrogram.band(Band::Green).0, "{l}");
        let rested = reset(g.grip, &out);
        assert_eq!(rested.spectrogram.band(Band::Green), (hue, 0.0, 0.0));
        // Twin: the tip's double click rests hue and saturation, keeping the luminance.
        assert_eq!(reset(Grip { band: Band::Green, part: Part::Tip }, &out).spectrogram.band(Band::Green), (0.0, 0.0, l));
    }

    #[test]
    fn a_slider_lays_its_axis_on_its_range_and_reads_it_back() {
        let s = slid(&PipelineSettings::default(), Band::Purple, 1, 0.75);
        assert!((value(&s, Band::Purple, 1) - 0.5).abs() < 1e-6 && (place(&s, Band::Purple, 1) - 0.75).abs() < 1e-6);
        assert_eq!(readout(1, 0.5), "+50%");
        let up = stepped(&s, Band::Purple, 2, 3);
        assert!((value(&up, Band::Purple, 2) - 0.03).abs() < 1e-6, "three units of a percent");
        let half = slid(&s, Band::Purple, 0, 0.5);
        let turned = stepped(&half, Band::Purple, 0, -3);
        assert_eq!(value(&turned, Band::Purple, 0), value(&half, Band::Purple, 0).round() - 3.0, "three degrees of hue");
        // Twins: a step down from the floor stays on it, and a step is no share of the travel.
        let floor = slid(&s, Band::Purple, 2, 0.0);
        assert_eq!(value(&stepped(&floor, Band::Purple, 2, -3), Band::Purple, 2), -1.0);
        assert!((value(&up, Band::Purple, 2) - 0.12).abs() > 1e-3);
    }
}
