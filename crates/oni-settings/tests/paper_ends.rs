//! The print's Black lift and White lift in the sidecar: written only when moved, an older document's retired switches
//! and Brightness dropped, carried by a settings paste, and a document that carries them stamped past every build that
//! cannot read them.
//! Each verdict has a twin.

use oni_settings::document::VERSION;
use oni_settings::migrate::{self, chain};
use oni_settings::settings::look_settings;
use oni_settings::tone::Print;
use oni_settings::{ConversionMode, Document, PaperStock, PipelineSettings};
use serde_json::{Value, json};

fn stored(settings: &PipelineSettings) -> Value {
    migrate::reshape::as_stored(&Document::of(settings.clone()), VERSION)
}

fn lit() -> PipelineSettings {
    let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
    s.print_paper = Some(PaperStock::of("kodak-endura-premier"));
    (s.print.black_lift, s.print.white_lift) = (0.02, 0.1);
    s
}

fn read(document: &Value) -> PipelineSettings {
    migrate::document(&serde_json::to_vec(document).unwrap()).unwrap().document.settings
}

#[test]
fn the_lifts_are_written_only_when_moved_and_read_back() {
    let print = &stored(&lit())["settings"]["print"];
    assert_eq!((print["blackLift"].clone(), print["whiteLift"].clone()), (json!(0.02f32), json!(0.1f32)));
    let retired = ["trueBlacks", "paperBlacks", "brightness"];
    assert!(retired.iter().all(|k| print.get(k).is_none()), "the retired keys are never written");
    assert_eq!(read(&stored(&lit())), lit());
    // Twin: at rest both keys are left out, so a document at rest is written as before.
    let rest = PipelineSettings::rest(ConversionMode::Negative, true);
    let print = &stored(&rest)["settings"]["print"];
    assert!(print.get("blackLift").is_none() && print.get("whiteLift").is_none());
}

#[test]
fn a_new_photo_prints_on_oni_default_its_blacks_lifted_on_a_digital_one_alone() {
    let digital = PipelineSettings::rest(ConversionMode::Digital, true);
    assert!(digital.paper() == Some(PaperStock::ONI_DEFAULT) && digital.lifts() == (Print::DIGITAL_BLACK_LIFT, 0.0), "a new digital photo on ONI Default, its blacks lifted");
    assert_eq!(PipelineSettings::rest(ConversionMode::Negative, true).lifts(), (0.0, 0.0), "a scan's ends are pure");
    // Pure black laid by a hand is kept, stored as none.
    let pure = PipelineSettings { print: Print { black_lift: 0.0, ..digital.print }, ..digital.clone() };
    assert_eq!(read(&stored(&pure)).lifts(), (0.0, 0.0));
    // Twin: a photo stored on no paper, ONI Flat, reads so.
    assert_eq!(read(&stored(&PipelineSettings { print_paper: None, ..digital.clone() })).print_paper, None);
    // Twin: a lift, once moved, is what a sidecar keeps.
    let on = PipelineSettings { print: Print { black_lift: 0.01, ..digital.print }, ..digital.clone() };
    assert_eq!(read(&stored(&on)).print.black_lift, 0.01);
}

#[test]
fn an_older_document_opens_its_retired_switches_dropped_and_its_paper_kept_only_where_chosen() {
    for version in [chain::PAPER_ENDS_VERSION, chain::PAPER_BLACKS_VERSION, chain::PRINT_LIFT_VERSION - 1] {
        let mut older = stored(&PipelineSettings { print_paper: Some(PaperStock::of("kodak-endura-premier")), ..PipelineSettings::rest(ConversionMode::Digital, true) });
        older["version"] = json!(version);
        (older["settings"]["print"]["trueBlacks"], older["settings"]["print"]["paperBlacks"]) = (json!(true), json!(true));
        older["settings"]["print"]["brightness"] = json!(-0.5);
        let s = read(&older);
        assert!(s.lifts() == (Print::DIGITAL_BLACK_LIFT, 0.0) && s.print_paper.is_none(), "format {version}: a default paper then");
    }
    // Twin: from format 73 a paper is a choice, and it stays, its ends pure as Print lift off laid them.
    let mut chosen = stored(&lit());
    chosen["version"] = json!(chain::OPTIONAL_PAPER_VERSION);
    let held = Print { black_lift: 0.0, white_lift: 0.0, ..lit().print };
    assert_eq!(read(&chosen), PipelineSettings { print: held, ..lit() });
}

#[test]
fn a_paste_carries_them_with_lighting() {
    let target = PipelineSettings::rest(ConversionMode::Negative, true);
    let pasted = look_settings::copied(&lit(), &target);
    assert!(pasted.print.black_lift == 0.02 && pasted.print_paper.is_some());
    // Twin: the target's own Lighting before the paste.
    assert!(target.print.black_lift == 0.0);
}

#[test]
fn a_document_that_carries_them_is_newer_than_any_build_that_cannot_read_them() {
    let written = stored(&lit());
    assert!(written["version"].as_i64().unwrap() >= chain::FINISH_VERSION && chain::FINISH_VERSION > chain::PRINT_LIFT_VERSION);
    assert!(chain::PRINT_LIFT_VERSION > chain::UNMIXED_VERSION && chain::PAPER_BLACKS_VERSION > chain::ONE_FACE_VERSION);
    // A reader refuses any version past its own, as a build of 46 refuses this one.
    let mut ahead = written.clone();
    ahead["version"] = json!(VERSION + 1);
    assert_eq!(migrate::document(&serde_json::to_vec(&ahead).unwrap()), Err(migrate::Refusal::Newer(VERSION + 1)));
    // Twin: today's reader reads its own version.
    assert_eq!(read(&written), lit());
}

#[test]
fn a_photo_of_format_87_takes_the_balance_choice_then_its_print_lift_in_that_order() {
    let mut s = PipelineSettings { print_paper: Some(PaperStock::of("kodak-endura-premier")), ..PipelineSettings::rest(ConversionMode::Negative, true) };
    s.balance_filters = Some([0.3, -0.1, -0.2]);
    s.print.set_filters([0.3, -0.1, -0.2]);
    let keyed = s;
    let own = PaperStock::of("kodak-endura-premier").rests().unwrap().lifts();
    let at = |version: i64| {
        let mut older = stored(&PipelineSettings { balance_mode: None, ..keyed.clone() });
        older["version"] = json!(version);
        older["settings"]["print"]["printLift"] = json!(true);
        older["settings"]["balanceStrength"] = json!(1.0);
        read(&older)
    };
    // Format 87 crosses both: its filters Auto Neutral's, then Print lift laid on the paper's own black and white.
    let crossed = at(chain::AUTO_MODE_VERSION - 1);
    assert_eq!((crossed.balance_mode, crossed.lifts()), (Some(oni_settings::blocks::filter_balance::Auto::Neutral), own));
    // Format 88 crosses the finish alone, its balance choice as it stored it.
    let finished = at(chain::AUTO_MODE_VERSION);
    assert_eq!((finished.balance_mode, finished.lifts()), (None, own));
    assert!(chain::FINISH_VERSION == chain::AUTO_MODE_VERSION + 1 && VERSION >= chain::FINISH_VERSION);
    // Twin: this format reads no Print lift, its lifts as stored.
    assert_eq!(at(chain::FINISH_VERSION).lifts(), (0.0, 0.0));
}

#[test]
fn a_sidecar_carrying_brightness_opens_and_writes_it_no_more() {
    // Brightness was written by no published build: its key, at any value, is read past and never written back.
    let mut carried = stored(&lit());
    carried["settings"]["print"]["brightness"] = json!(-0.5);
    let opened = migrate::document(&serde_json::to_vec(&carried).unwrap()).expect("it opens").document.settings;
    assert_eq!(opened, lit());
    assert!(stored(&opened)["settings"]["print"].get("brightness").is_none(), "written back without it");
    // Twin: a key the reader knows, carried at a value it cannot read, is no longer read past.
    let mut wrong = stored(&lit());
    wrong["settings"]["print"]["blackLift"] = json!("bright");
    assert!(migrate::document(&serde_json::to_vec(&wrong).unwrap()).map(|o| o.document.settings) != Ok(lit()), "a known key is read");
}
