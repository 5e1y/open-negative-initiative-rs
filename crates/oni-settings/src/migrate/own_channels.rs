//! Format 99 reads every negative laid on its film in its camera's own channels: the base and the lights a colour matrix
//! was read through are carried back to what the sensor saw of them, the hand's moves kept.

use super::chain::OWN_CHANNELS_VERSION;
use super::matrices::{apply, inverse};
use super::whites::{spans, widened};
use super::{M3, Refusal};
use crate::axis::{density_axis, graduation};
use crate::frame::{Lights, RollReference};
use crate::span::placed;
use crate::{ConversionMode, PipelineSettings};

/// `settings` of `version` off the matrix; `decode` is asked last, as asking reads the file, and a file that cannot answer
/// is refused, its photo left as stored.
pub fn caught_up(version: i64, mut settings: PipelineSettings, decode: &dyn Fn() -> Result<Option<M3>, Refusal>) -> Result<PipelineSettings, Refusal> {
    let negative = matches!(settings.mode, ConversionMode::Negative | ConversionMode::Monochrome);
    if version >= OWN_CHANNELS_VERSION || !negative {
        return Ok(settings);
    }
    let Some(mut stood) = settings.roll_reference.take() else { return Ok(settings) };
    let other = stood.kept.take();
    let mosaic = settings.decoded_from_mosaic;
    if stood.camera_channels || !stood.generic {
        settings.camera_channels |= stood.camera_channels && mosaic;
        settings.roll_reference = Some(stood);
        return Ok(settings);
    }
    let on = match other.filter(|k| k.camera_channels && k.base.is_some()) {
        // Picked there by hand once: that pick is truer than one carried.
        Some(k) => placed(RollReference { whites: stood.whites, ..*k }),
        None => {
            let read = stood.base.is_some() || stood.lights.is_some();
            match if mosaic && read { decode()? } else { None } {
                Some(matrix) => carried(&stood, &settings, &matrix),
                None => stood.clone(),
            }
        }
    };
    let on = RollReference { camera_channels: true, ..on };
    for (c, window) in [&mut settings.levels.red, &mut settings.levels.green, &mut settings.levels.blue].into_iter().enumerate() {
        let by = (on.black[c] - stood.black[c]) * graduation::span();
        (window.black, window.white) = (window.black + by, window.white + by);
    }
    widened(&mut settings, spans(&stood), spans(&on));
    settings.camera_channels = mosaic;
    settings.roll_reference = Some(on);
    Ok(settings)
}

/// `r` with each colour read through `matrix` as the sensor saw it; a photo of three passes had each colour alone through it.
fn carried(r: &RollReference, s: &PipelineSettings, matrix: &M3) -> RollReference {
    let through = if s.rgb_passes.is_some() { std::array::from_fn(|i| std::array::from_fn(|j| if i == j { matrix[i][i] } else { 0.0 })) } else { *matrix };
    let Some(back) = inverse(&through) else { return r.clone() };
    let pedestal = f64::from(density_axis::pedestal(s.density_ceiling));
    let gain = r.stops.map(|g| libm::exp2(f64::from(g)));
    let seen = |read: [f32; 3]| {
        let light = [0, 1, 2].map(|c| libm::pow(10.0, -f64::from(graduation::value(read[c], s.mode))) / gain[c] - pedestal);
        let own = apply(&back, light);
        [0, 1, 2].map(|c| graduation::fraction(-libm::log10((own[c].max(0.0) + pedestal) * gain[c]) as f32, s.mode))
    };
    let black = seen(r.black).map(|b| b.clamp(0.0, 1.0 - crate::span::MINIMUM_SPAN));
    let lights = r.lights.map(|l| match l {
        Lights::At(at) => Lights::At(seen(at)),
        Lights::Over(spans) => {
            let at = seen([0, 1, 2].map(|c| r.black[c] + spans[c]));
            Lights::Over([0, 1, 2].map(|c| at[c] - black[c]))
        }
    });
    placed(RollReference { black, base: r.base.map(seen), median: r.median.map(seen), lights, ..r.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Whites;
    use crate::virtual_film::StockReference;

    /// A body's own, its rows summing to one: orange film reads otherwise through it than a grey does.
    const MATRIX: M3 = [[0.791, 0.272, -0.063], [-0.019, 1.09, -0.071], [0.013, -0.173, 1.16]];
    /// The light of bare film on the sensor, and of a white place under it, at the film's proportions.
    const FILM: [f64; 3] = [0.6, 0.22, 0.16];

    fn read(light: [f64; 3], s: &PipelineSettings) -> [f32; 3] {
        let pedestal = f64::from(density_axis::pedestal(s.density_ceiling));
        light.map(|l| graduation::fraction(-libm::log10(l + pedestal) as f32, s.mode))
    }

    fn white() -> [f64; 3] {
        let film = StockReference::laid_roll(None, false).unwrap().spans();
        [0, 1, 2].map(|c| FILM[c] * libm::pow(10.0, -0.9 * f64::from(film[c] / film[1])))
    }

    /// A photo laid through `through` with its base and its lights read there, each window `stretch` of its reference's.
    fn photo(through: Option<&M3>, whites: Whites, over: bool, stretch: [f32; 3]) -> PipelineSettings {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        let see = |light: [f64; 3]| read(through.map_or(light, |m| apply(m, light)), &s);
        let (black, at) = (see(FILM), see(white()));
        let lights = if over { Lights::Over([0, 1, 2].map(|c| at[c] - black[c])) } else { Lights::At(at) };
        let film = StockReference::laid_roll(None, false).map(|g| g.spans());
        let r = placed(RollReference { black, base: Some(black), film, whites, lights: Some(lights), generic: true, camera_channels: through.is_none(), ..Default::default() });
        for (c, l) in [&mut s.levels.red, &mut s.levels.green, &mut s.levels.blue].into_iter().enumerate() {
            l.black = graduation::value(r.black[c], s.mode);
            l.white = l.black + (r.white[c] - r.black[c]) * graduation::span() * stretch[c];
        }
        s.camera_channels = through.is_none();
        s.roll_reference = Some(r);
        s
    }

    fn near(a: &PipelineSettings, b: &PipelineSettings) -> bool {
        let ends = |s: &PipelineSettings| s.levels.windows().map(|w| [w.black, w.white]);
        ends(a).iter().flatten().zip(ends(b).iter().flatten()).all(|(x, y)| (x - y).abs() < 2e-3)
    }

    #[test]
    fn a_base_and_lights_read_through_the_matrix_land_where_the_sensor_reads_them() {
        for whites in [Whites::Film, Whites::Extremes] {
            for over in [false, true] {
                for stretch in [[1.0; 3], [1.0, 1.0, 1.2]] {
                    let was = photo(Some(&MATRIX), whites, over, stretch);
                    let now = caught_up(OWN_CHANNELS_VERSION - 1, was.clone(), &|| Ok(Some(MATRIX))).unwrap();
                    let own = photo(None, whites, over, stretch);
                    assert!(near(&now, &own), "{whites:?} {over} {stretch:?}: {:?} for {:?}", now.levels, own.levels);
                    let r = now.roll_reference.as_ref().unwrap();
                    assert!(now.camera_channels && r.camera_channels && r.kept.is_none() && r.id == was.roll_reference.as_ref().unwrap().id);
                    // Twins: read through the matrix the same places stand elsewhere, and this format is left as stored.
                    assert!(!near(&was, &own));
                    assert_eq!(caught_up(OWN_CHANNELS_VERSION, was.clone(), &|| unreachable!()).unwrap(), was);
                }
            }
        }
    }

    #[test]
    fn a_pick_made_in_the_own_channels_is_found_again_and_no_file_is_asked() {
        let mut was = photo(Some(&MATRIX), Whites::Film, false, [1.0; 3]);
        let own = photo(None, Whites::Film, false, [1.0; 3]);
        was.roll_reference.as_mut().unwrap().kept = own.roll_reference.clone().map(Box::new);
        assert!(near(&caught_up(OWN_CHANNELS_VERSION - 1, was.clone(), &|| unreachable!()).unwrap(), &own));
        // Twin: one never picked there is carried, which asks the camera.
        was.roll_reference.as_mut().unwrap().kept.as_mut().unwrap().base = None;
        assert_eq!(caught_up(OWN_CHANNELS_VERSION - 1, was, &|| Err(Refusal::Away)), Err(Refusal::Away));
    }

    #[test]
    fn a_scan_of_no_mosaic_and_a_base_still_awaited_move_nothing() {
        let mut scan = photo(Some(&MATRIX), Whites::Film, false, [1.0; 3]);
        scan.decoded_from_mosaic = false;
        let now = caught_up(OWN_CHANNELS_VERSION - 1, scan.clone(), &|| unreachable!()).unwrap();
        assert!(near(&now, &scan) && !now.camera_channels && now.roll_reference.unwrap().camera_channels);
        let mut waiting = photo(Some(&MATRIX), Whites::Film, false, [1.0; 3]);
        let r = waiting.roll_reference.as_mut().unwrap();
        (r.base, r.lights, r.awaiting_base) = (None, None, true);
        let now = caught_up(OWN_CHANNELS_VERSION - 1, waiting.clone(), &|| unreachable!()).unwrap();
        assert!(now.camera_channels && now.roll_reference.unwrap().awaiting_base);
        // Twin: a measured roll of an older format keeps its decode until it is measured again.
        waiting.roll_reference.as_mut().unwrap().generic = false;
        assert!(!caught_up(OWN_CHANNELS_VERSION - 1, waiting, &|| unreachable!()).unwrap().camera_channels);
    }
}
