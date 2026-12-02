//! The light clear film gives in a frame's decode, which a scratch's silver is measured under: the roll's film base, or
//! the clear film picked for its scratches alone.

use crate::dust::Limits;
use oni_settings::PipelineSettings;
use oni_settings::axis::graduation;

/// The roll's film base, else the clear film picked for its scratches, as this frame's decode holds it. None on a frame
/// that is no scanned negative, or with neither. A flat-field is left out: it moves a scratch and the film beside it alike.
pub fn light(s: &PipelineSettings) -> Option<[f32; 3]> {
    scanned(s).then(|| of_roll(s).or(s.clear_film)).flatten().filter(lit)
}

/// Whether a frame's scratches ask for a clear film of their own, its roll having no film base to measure them against.
pub fn apart(s: &PipelineSettings) -> bool {
    scanned(s) && of_roll(s).is_none()
}

/// What `Measurer::base` `read` on the settings `start`, as that frame's decode holds it; none when it is no light.
pub fn picked(start: &PipelineSettings, read: [f32; 3]) -> Option<[f32; 3]> {
    Some(decoded(start, read, [0.0; 3])).filter(lit)
}

fn scanned(s: &PipelineSettings) -> bool {
    !s.mode.is_digital() && s.mode.invert_flag() > 0.5
}

/// The roll's picked base, read back through its gains and this frame's capture.
fn of_roll(s: &PipelineSettings) -> Option<[f32; 3]> {
    let reference = s.roll_reference.as_ref()?;
    let base = reference.base.filter(|_| !reference.awaiting_base)?;
    Some(decoded(s, base, reference.stops))
}

/// The light stage 4 reads as `fractions` of the graduation at the gains `stops`, the capture's exposure put back.
fn decoded(s: &PipelineSettings, fractions: [f32; 3], stops: [f32; 3]) -> [f32; 3] {
    let limits = Limits { gain: stops.map(f32::exp2), ..Limits::of(s) };
    [0, 1, 2].map(|c| limits.light(graduation::value(fractions[c], s.mode), c) * s.capture_stops.exp2())
}

fn lit(light: &[f32; 3]) -> bool {
    light.iter().all(|l| l.is_finite() && *l > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;
    use oni_settings::frame::RollReference;
    use oni_settings::id::Id;

    fn frame() -> PipelineSettings {
        let roll = RollReference { id: Id::new(), stops: [0.4, 0.0, -0.3], black: [0.19, 0.23, 0.31], white: [0.53, 0.58, 0.67], base: Some([0.19, 0.23, 0.31]), median: None, awaiting_base: false };
        PipelineSettings { roll_reference: Some(roll), capture_stops: 0.6, ..PipelineSettings::rest(ConversionMode::Negative, true) }
    }

    #[test]
    fn the_bases_light_reads_as_the_base_through_the_stages_own_density() {
        let s = frame();
        let light = light(&s).unwrap();
        let reference = s.roll_reference.as_ref().unwrap();
        let limits = Limits { gain: reference.stops.map(f32::exp2), ..Limits::of(&s) };
        let off = |light: [f32; 3]| (0..3).map(|c| (limits.density(&[light[0], light[1], light[2], 1.0], c) - graduation::value(reference.base.unwrap()[c], s.mode)).abs()).fold(0.0, f32::max);
        // What stage 4 is given is the decode with the capture's exposure taken off.
        assert!(off(light.map(|l| l / s.capture_stops.exp2())) < 1e-4, "{}", off(light.map(|l| l / s.capture_stops.exp2())));
        // Twins: the capture's exposure or the roll's gains left out read another base.
        assert!(off(light) > 0.1);
        let ungained = Limits { gain: [1.0; 3], ..limits };
        assert!((ungained.density(&[light[0] / s.capture_stops.exp2(); 4], 0) - graduation::value(0.19, s.mode)).abs() > 0.05);
    }

    #[test]
    fn a_frame_with_no_base_picked_or_that_is_no_scanned_negative_has_none() {
        let with = |change: &dyn Fn(&mut PipelineSettings)| {
            let mut s = frame();
            change(&mut s);
            light(&s)
        };
        assert!(with(&|s| s.roll_reference = None).is_none());
        assert!(with(&|s| s.roll_reference.as_mut().unwrap().base = None).is_none(), "its base skipped");
        assert!(with(&|s| s.roll_reference.as_mut().unwrap().awaiting_base = true).is_none());
        assert!(with(&|s| s.mode = ConversionMode::Positive).is_none() && with(&|s| s.mode = ConversionMode::Digital).is_none());
        // Twin: the same frame as it stands has one.
        assert!(with(&|_| ()).is_some());
    }

    #[test]
    fn a_clear_film_serves_a_roll_with_no_base_alone_and_never_ends_its_wait() {
        let film = Some([0.5, 0.4, 0.3]);
        let with = |change: &dyn Fn(&mut RollReference)| {
            let mut s = PipelineSettings { clear_film: film, mode: ConversionMode::Monochrome, ..frame() };
            change(s.roll_reference.as_mut().unwrap());
            s
        };
        let (skipped, awaiting) = (with(&|r| r.base = None), with(&|r| (r.base, r.awaiting_base) = (None, true)));
        assert!([&skipped, &awaiting].iter().all(|s| apart(s) && light(s) == film));
        assert!(awaiting.roll_reference.as_ref().unwrap().awaiting_base);
        // Twins: a roll with its base asks for none and reads its own, and no slide or digital photo asks.
        let based = with(&|_| ());
        assert!(!apart(&based) && light(&based).is_some() && light(&based) != film);
        for mode in [ConversionMode::Positive, ConversionMode::Digital] {
            let other = PipelineSettings { mode, ..skipped.clone() };
            assert!(!apart(&other) && light(&other).is_none(), "{mode:?}");
        }
        // Twin: a light of nothing measures no silver.
        assert!(light(&PipelineSettings { clear_film: Some([0.5, 0.0, 0.3]), ..skipped }).is_none());
    }

    #[test]
    fn a_pick_reads_the_light_the_decode_holds_whatever_the_frames_gains_and_capture() {
        let held = [0.43, 0.36, 0.29];
        let start = PipelineSettings { capture_stops: 0.6, ..PipelineSettings::rest(ConversionMode::Negative, true) };
        let limits = Limits { gain: [1.0; 3], ..Limits::of(&start) };
        // What the pick reads: the decode with the capture's exposure taken off, on the graduation, at no gain.
        let evened = held.map(|l: f32| l / start.capture_stops.exp2());
        let span = graduation::value(1.0, start.mode) - graduation::value(0.0, start.mode);
        let read = [0, 1, 2].map(|c| (limits.density(&[evened[0], evened[1], evened[2], 1.0], c) - graduation::value(0.0, start.mode)) / span);
        let off = |light: [f32; 3]| light.iter().zip(held).map(|(l, h)| (l - h).abs()).fold(0.0, f32::max);
        assert!(off(picked(&start, read).unwrap()) < 1e-4, "{:?}", picked(&start, read));
        // Twin: the capture's exposure left out reads another light.
        assert!(off(picked(&PipelineSettings { capture_stops: 0.0, ..start }, read).unwrap()) > 0.1);
    }
}
