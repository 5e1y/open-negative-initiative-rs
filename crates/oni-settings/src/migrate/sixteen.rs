//! A negative or black and white photo of ONI 1.6 (format 22 and under) on the 2.0 chain (owner's call, 2026-12-01): its
//! window, levels and every other value kept, no legacy print, printed on the paper fitted on 1.6.0's renders of its face.

use super::chain::NAMED_VERSION;
use super::one_face::{Face, Machine, Scanner};
use crate::blocks::filter_balance::Auto;
use crate::tone::Print;
use crate::{ConversionMode, PaperStock, PipelineSettings};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

/// The paper each face of 1.6 prints on (`scripts/oni-16-papers.py`): the Frontier's own rest, D+0.5 M+2 Y-2, is its.
pub const PRO: PaperStock = PaperStock::of("oni-16");
pub const SCANNER_ONI: PaperStock = PaperStock::of("oni-16-scanner");
pub const SCANNER_FRONTIER: PaperStock = PaperStock::of("frontier-16");

/// D, C, M and Y's density at each click of the Frontier's keypad, as its table measured them; a click is four steps.
static CLICKS: LazyLock<HashMap<String, HashMap<i64, [f32; 3]>>> = LazyLock::new(|| {
    let table: HashMap<String, HashMap<String, [f32; 3]>> = serde_json::from_slice(include_bytes!("frontier_clicks.json")).expect("frontier_clicks.json");
    table.into_iter().map(|(k, v)| (k, v.into_iter().filter_map(|(n, d)| Some((n.parse().ok()?, d))).collect())).collect()
});
const PER_CLICK: i64 = 4;

/// The keys' steps as a density offset, each step a quarter of its click, read between the clicks either side.
pub fn keys_density(keys: [i64; 4]) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    for (key, steps) in ["D", "C", "M", "Y"].into_iter().zip(keys) {
        let measured = |n: i64| CLICKS.get(key).and_then(|k| k.get(&n)).copied();
        let (low, part) = (steps.div_euclid(PER_CLICK), steps.rem_euclid(PER_CLICK));
        if let (Some(a), Some(b)) = (measured(low), measured(low + i64::from(part > 0))) {
            let share = part as f32 / PER_CLICK as f32;
            for c in 0..3 {
                sum[c] += a[c] + share * (b[c] - a[c]);
            }
        }
    }
    sum
}

/// `settings` of `version` as the 2.0 chain renders a 1.6 photo, `raw` the settings its file stored.
pub fn caught_up(version: i64, settings: PipelineSettings, scanner: &Scanner, raw: Option<&Value>) -> PipelineSettings {
    if version > NAMED_VERSION || !matches!(settings.mode, ConversionMode::Negative | ConversionMode::Monochrome) {
        return settings;
    }
    let mut s = settings;
    let stored = raw.and_then(|r| r.get("print")).and_then(|p| serde_json::from_value::<Print>(p.clone()).ok());
    let mut print = stored.unwrap_or(s.print);
    print.colour_compensation = s.print.colour_compensation;
    let paper = if scanner.face == Face::Scanner {
        // The Scanner face printed its own contrast on the machine's look; its keys move the gains, more density less light.
        let k = scanner.clicks;
        let offset = keys_density([k.d, k.c, k.m, k.y]);
        s.gains.stops = std::array::from_fn(|c| s.gains.stops[c] - offset[c] / std::f32::consts::LOG10_2);
        print = Print { exposure: print.exposure, contrast: scanner.finish.contrast, colour_compensation: print.colour_compensation, ..Print::default() };
        s.density = 0.0;
        if scanner.machine == Machine::Frontier { SCANNER_FRONTIER } else { SCANNER_ONI }
    } else {
        s.density = raw.and_then(|r| r.get("density")).and_then(Value::as_f64).map_or(s.density, |d| d as f32);
        print.set_filters(s.print.filters());
        PRO
    };
    s.print = print;
    s.legacy_print = None;
    // Its filters stay as 1.6 laid them: none a choice the opening would read again, Original where none is laid.
    s.balance_mode = (s.print.filters() == [0.0; 3]).then_some(Auto::Original);
    s.print_paper = s.takes_paper().then_some(paper);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::legacy_print::{LegacyMachine, LegacyPrint};
    use serde_json::json;

    fn scanner(face: &str, machine: &str, d: i64) -> Scanner {
        let stored = json!({"face": face, "scanner": {"d": d}, "scannerMachine": machine, "scannerFinish": {"contrast": 0.2}});
        Scanner::read(Some(&stored)).unwrap()
    }

    fn released() -> (PipelineSettings, Value) {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        s.print.set_filters([0.2, 0.0, -0.1]);
        s.legacy_print = Some(LegacyPrint { machine: LegacyMachine::Frontier, d: 4, c: 0, m: 0, y: 0, w: 0, laid: true });
        let raw = json!({"density": 0.3, "print": {"exposure": 1.5, "contrast": 0.25, "red": {"exposure": 0.2}, "blue": {"exposure": -0.1}}});
        (s, raw)
    }

    #[test]
    fn a_pro_photo_of_1_6_prints_its_own_values_on_oni_1_6_and_keeps_its_filters_as_laid() {
        let (s, raw) = released();
        let out = caught_up(NAMED_VERSION, s, &scanner("pro", "oni", 0), Some(&raw));
        assert_eq!((out.print_paper, out.legacy_print, out.density), (Some(PRO), None, 0.3));
        assert_eq!((out.print.exposure, out.print.contrast, out.print.filters()), (1.5, 0.25, [0.2, 0.0, -0.1]));
        assert_eq!(out.balance_mode, None, "its filters are its own: no choice the opening reads again");
        let (mut bare, _) = released();
        bare.print.set_filters([0.0; 3]);
        let bare = caught_up(NAMED_VERSION, bare, &scanner("pro", "oni", 0), Some(&json!({})));
        assert_eq!(bare.balance_mode, Some(Auto::Original), "none laid opens on none");
    }

    #[test]
    fn a_scanner_photo_moves_its_gains_by_its_keys_alone_and_prints_on_its_machines_paper() {
        let (s, raw) = released();
        let gains = s.gains.stops;
        let frontier = caught_up(NAMED_VERSION, s.clone(), &scanner("scanner", "frontier", 4), Some(&raw));
        assert_eq!((frontier.print_paper, frontier.legacy_print, frontier.density), (Some(SCANNER_FRONTIER), None, 0.0));
        assert_eq!((frontier.print.contrast, frontier.print.exposure, frontier.print.filters()), (0.2, 1.5, [0.0; 3]));
        // One click of D, four steps: its measured density, more density less light.
        let click = CLICKS["D"][&1];
        for c in 0..3 {
            assert!((frontier.gains.stops[c] - (gains[c] - click[c] / std::f32::consts::LOG10_2)).abs() < 1e-6);
        }
        let oni = caught_up(NAMED_VERSION, s.clone(), &scanner("scanner", "oni", 0), Some(&raw));
        assert_eq!((oni.print_paper, oni.gains.stops), (Some(SCANNER_ONI), gains), "keys at rest move nothing: the machine's rest is its paper's");
        // Twin: half a click lies halfway between its neighbours.
        let half = keys_density([2, 0, 0, 0]);
        assert!((half[1] - 0.5 * click[1]).abs() < 1e-6 && half[1] != click[1]);
    }

    #[test]
    fn a_photo_past_1_6_a_slide_and_a_digital_photo_stay_as_they_are() {
        let (s, raw) = released();
        let face = scanner("scanner", "frontier", 4);
        assert_eq!(caught_up(NAMED_VERSION + 1, s.clone(), &face, Some(&raw)), s);
        for mode in [ConversionMode::Positive, ConversionMode::Digital] {
            let other = PipelineSettings { mode, ..s.clone() };
            assert_eq!(caught_up(NAMED_VERSION, other.clone(), &face, Some(&raw)), other, "{mode:?}");
        }
        // Twin: the same photo stored by 1.6 moves.
        assert_ne!(caught_up(NAMED_VERSION, s.clone(), &face, Some(&raw)), s);
    }
}
