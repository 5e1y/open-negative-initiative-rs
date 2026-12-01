//! A negative or black and white photo of ONI 1.6 (format 22 and under) on the 2.0 chain (owner's call, 2026-12-01): every
//! value as the chain reads it, no legacy print, printed on the paper fitted on 1.6.0's renders of its face.

use super::chain::NAMED_VERSION;
use super::one_face::{Face, Machine, Scanner};
use crate::blocks::filter_balance::Auto;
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

/// `settings` of `version` as the 2.0 chain renders a 1.6 photo, `raw` the settings its file stored: every value as the
/// chain read it, printed on its face's paper, its filters kept as 1.6 laid them.
pub fn caught_up(version: i64, settings: PipelineSettings, scanner: &Scanner, raw: Option<&Value>) -> PipelineSettings {
    let released = version <= NAMED_VERSION && raw.is_some() && matches!(settings.mode, ConversionMode::Negative | ConversionMode::Monochrome);
    if !released {
        return settings;
    }
    let mut s = settings;
    let paper = if scanner.face == Face::Scanner {
        // The machine's look is its paper; its keys move the gains, more density less light.
        let k = scanner.clicks;
        let offset = keys_density([k.d, k.c, k.m, k.y]);
        s.gains.stops = std::array::from_fn(|c| s.gains.stops[c] - offset[c] / std::f32::consts::LOG10_2);
        if scanner.machine == Machine::Frontier { SCANNER_FRONTIER } else { SCANNER_ONI }
    } else {
        PRO
    };
    s.legacy_print = None;
    printed_on(s, paper)
}

/// A Pro photo of 1.6 as this step lays it: on ONI 1.6, its filters as 1.6 laid them.
pub fn on_pro(settings: PipelineSettings) -> PipelineSettings {
    printed_on(settings, PRO)
}

/// `settings` on `paper` where it takes one, its filters no choice the opening would read again, Original where none is laid.
fn printed_on(settings: PipelineSettings, paper: PaperStock) -> PipelineSettings {
    let balance_mode = (settings.print.filters() == [0.0; 3]).then_some(Auto::Original);
    let print_paper = settings.takes_paper().then_some(paper);
    PipelineSettings { balance_mode, print_paper, ..settings }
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
        (s, json!({"print": {"exposure": 1.5}}))
    }

    #[test]
    fn a_pro_photo_of_1_6_prints_on_oni_1_6_its_values_as_the_chain_read_them_and_keeps_its_filters_as_laid() {
        let (s, raw) = released();
        let out = caught_up(NAMED_VERSION, s.clone(), &scanner("pro", "oni", 0), Some(&raw));
        assert_eq!(out, PipelineSettings { print_paper: Some(PRO), balance_mode: None, legacy_print: None, ..s.clone() });
        let mut bare = s.clone();
        bare.print.set_filters([0.0; 3]);
        assert_eq!(caught_up(NAMED_VERSION, bare, &scanner("pro", "oni", 0), Some(&raw)).balance_mode, Some(Auto::Original), "none laid opens on none");
        // Twin: a document of no stored settings is no photo of 1.6.
        assert_eq!(caught_up(NAMED_VERSION, s.clone(), &scanner("pro", "oni", 0), None), s);
    }

    #[test]
    fn a_scanner_photo_prints_on_its_machines_paper_and_its_keys_move_its_gains_alone() {
        let (s, raw) = released();
        let gains = s.gains.stops;
        let frontier = caught_up(NAMED_VERSION, s.clone(), &scanner("scanner", "frontier", 4), Some(&raw));
        assert_eq!((frontier.print_paper, frontier.legacy_print, frontier.print), (Some(SCANNER_FRONTIER), None, s.print));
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
