//! The Colour and Tone tabs' choices: a balance segment laying its share of the reading, a hand's move taking the
//! choice away, and a paper chosen and taken back, each kept in the photo's sidecar and in what it exports.

use crate::common::{self, Root};

/// A digital photo with a warm cast, a ramp so its white balance has something to read.
fn warm(root: &Root) -> std::path::PathBuf {
    let photo = root.scans().join("A.tif");
    oni_fixtures::tiff::pixels_tiff(&photo, 120, 80, |x, _| {
        let v = 0.1 + 0.7 * x as f32 / 120.0;
        [v, 0.75 * v, 0.45 * v]
    });
    photo
}

#[test]
fn a_balance_segment_lays_its_share_and_a_hand_takes_it_away() {
    let root = Root::new("balance");
    let photo = warm(&root);
    let steps = [
        "wait 1500",
        "prepare digital",
        "wait 300",
        "prepare digital",
        "until prepared 20000",
        "edit",
        "until shown 20000",
        "wait 2500",
        "state soft",
        "balance neutral",
        "wait 2500",
        "state neutral",
        "balance warm",
        "wait 2500",
        "state warm",
        "balance original",
        "wait 2500",
        "state original",
        "set colour.temperature 0.3",
        "wait 600",
        "state hand",
        "value colour.temperature −.12",
        "wait 600",
        "state typed",
        "value colour.temperature warm",
        "wait 600",
        "state worded",
        "back",
        "wait 600",
    ];
    common::run(&root, &steps, &[]);

    let read = |n: &str| {
        let v = &root.state(n)["values"];
        (common::number(&v["colour.temperature"]), common::number(&v["colour.tint"]))
    };
    let (soft, neutral, warm, original) = (read("soft"), read("neutral"), read("warm"), read("original"));
    assert!(neutral.0 < -0.2, "twin: a warm photo's Neutral cools it: {neutral:?}");
    assert!((soft.0 - neutral.0 / 2.0).abs() < 0.03 && (soft.1 - neutral.1 / 2.0).abs() < 0.03, "Soft lays half of Neutral: {soft:?} {neutral:?}");
    assert!((warm.0 - neutral.0 - 0.5).abs() < 0.03 && (warm.1 - neutral.1).abs() < 0.03, "Warm moves Temperature half a stop: {warm:?}");
    assert!(original.0.abs() < 1e-6 && original.1.abs() < 1e-6, "Original lays none: {original:?}");
    let kept = common::sidecar(&photo);
    assert!(kept.balance_mode.is_none(), "a hand on Temperature takes the choice away: {:?}", kept.balance_mode);
    assert!((read("hand").0 - 0.3).abs() < 1e-6, "and keeps the hand's value: {:?}", read("hand"));
    assert!((read("typed").0 + 0.12).abs() < 1e-4, "a number typed over the value lays it: {:?}", read("typed"));
    assert_eq!(read("worded"), read("typed"), "twin: a word typed moves nothing");
}

#[test]
fn settings_default_balance_is_what_a_new_photo_opens_on() {
    let root = Root::new("balance-default");
    let photo = warm(&root);
    let steps = [
        "wait 1500",
        "settings",
        "setting balance 2",
        "settings",
        "prepare digital",
        "wait 300",
        "prepare digital",
        "until prepared 20000",
        "edit",
        "until shown 20000",
        "wait 2500",
        "state open",
        "click default-balance 0.5 0.5",
        "wait 400",
        "state keyed",
        "settings",
        "back",
        "wait 600",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("open")["sheets"]["settings"], false, "twin: Settings closed while editing");
    let keyed = root.state("keyed");
    assert!(keyed["sheets"]["settings"] == true && keyed["settings_page"] == 2, "Change default balance opens Settings on Automatic Modes: {keyed}");
    let temperature = common::number(&root.state("open")["values"]["colour.temperature"]);
    assert!(temperature < -1.2, "Neutral laid whole, not Soft's half (−0.75 on this photo): {temperature}");
    assert_eq!(common::sidecar(&photo).balance_mode, Some(oni_settings::blocks::filter_balance::Auto::Neutral), "the photo keeps Settings' choice");
}

#[test]
fn a_paper_chosen_moves_the_export_and_oni_flat_takes_it_back() {
    let root = Root::new("paper");
    let frames = common::roll(&root, &["A.tif"]);
    // One photo exports to the file named, as the save panel names it.
    let out = |n: &str| root.scans().parent().unwrap().join(format!("{n}.jpg"));
    let steps = [
        "wait 1500".to_string(),
        "edit".into(),
        "until shown 20000".into(),
        "pick tone.paper none".into(),
        "wait 600".into(),
        format!("export {}", out("Flat").display()),
        "wait 300".into(),
        "until exported 30000".into(),
        "state flat".into(),
        format!("pick tone.paper {}", oni_settings::PaperStock::ONI_DEFAULT.key()),
        "wait 600".into(),
        format!("export {}", out("Default").display()),
        "wait 300".into(),
        "until exported 30000".into(),
        "state default".into(),
        "pick tone.paper none".into(),
        "wait 600".into(),
        format!("export {}", out("Back").display()),
        "wait 300".into(),
        "until exported 30000".into(),
    ];
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let mean = |n: &str| {
        let image = image::open(out(n)).unwrap_or_else(|e| panic!("{n} not exported: {e}\n{}", root.said())).to_rgb32f();
        image.pixels().map(|p| f64::from(p.0[0] + p.0[1] + p.0[2])).sum::<f64>() / (3 * image.pixels().len()) as f64
    };
    let (flat, default, back) = (mean("Flat"), mean("Default"), mean("Back"));
    assert!((flat - default).abs() > 0.01, "the paper moves the print: {flat} vs {default}");
    assert!((flat - back).abs() < 0.002, "ONI Flat taken back prints as before: {flat} vs {back}");
    assert!(common::sidecar(&frames[0]).print_paper.is_none(), "the sidecar keeps ONI Flat");
}

#[test]
fn a_photo_keeps_the_balance_it_took_when_settings_change() {
    use oni_settings::blocks::filter_balance::Auto;
    let root = Root::new("balance-kept");
    let first = warm(&root);
    let second = root.scans().join("B.tif");
    std::fs::copy(&first, &second).unwrap();
    let opened = ["prepare digital", "wait 300", "prepare digital", "until prepared 20000", "select 0", "edit", "until shown 20000", "wait 2500", "back"];
    common::run(&root, &[&["wait 1500"][..], &opened, &["wait 600"]].concat(), &[]);
    assert_eq!(common::sidecar(&first).balance_mode, Some(Auto::Soft), "the photo opens on Settings' Auto Soft");
    let before = std::fs::read(first.with_extension("tif.json")).unwrap();

    let steps = ["wait 1500", "settings", "setting balance 5", "settings", "select 0", "edit", "until shown 20000", "wait 2000", "walk 1", "wait 3000", "back", "wait 600"];
    common::run(&root, &steps, &[]);
    assert_eq!(std::fs::read(first.with_extension("tif.json")).unwrap(), before, "the photo keeps the balance it took, to the byte");
    assert_eq!(common::sidecar(&second).balance_mode, Some(Auto::Cold), "twin: a photo opened since takes Settings' new Auto Cold");
}

#[test]
fn a_photo_never_balanced_opened_with_others_rests_on_settings_balance_as_alone() {
    use oni_settings::blocks::filter_balance::Auto;
    let opened = |name: &str, picked: &str| {
        let root = Root::new(name);
        let first = warm(&root);
        for copy in ["B.tif", "C.tif"] {
            std::fs::copy(&first, root.scans().join(copy)).unwrap();
        }
        common::run(&root, &["wait 1500", "prepare digital", "wait 300", "prepare digital", "until prepared 20000", "wait 600"], &[]);
        assert_eq!(common::sidecar(&root.scans().join("B.tif")).balance_mode, None, "twin: B prepared, never opened, holds no choice");
        // C holds a choice of its own.
        let c = root.scans().join("C.tif");
        let mut own = common::sidecar(&c);
        own.balance_mode = Some(Auto::Warm);
        oni_settings::sidecar::write(&own, &c, oni_settings::sidecar::WriteOptions::default()).unwrap();
        common::run(&root, &["wait 1500", picked, "edit", "until shown 20000", "wait 3000", "back", "wait 600"], &[]);
        ["A.tif", "B.tif", "C.tif"].map(|n| common::sidecar(&root.scans().join(n)).balance_mode)
    };
    let together = opened("balance-opened-together", "select 0 1 2");
    assert_eq!(together[1], Some(Auto::Soft), "B, never balanced, opened beside A rests on Settings' Auto Soft");
    assert_eq!(together[2], Some(Auto::Warm), "twin: C keeps the choice it holds");
    let alone = opened("balance-opened-alone", "select 1");
    assert_eq!((alone[1], alone[2]), (Some(Auto::Soft), Some(Auto::Warm)), "twin: B opened alone rests on it too");
}

#[test]
fn a_levels_handle_moves_its_channel_alone_and_rests_on_a_double_click() {
    use oni_settings::levels::{LevelsChannel, LevelsSet};
    let root = Root::new("levels");
    let photo = warm(&root);
    let steps = [
        "wait 1500",
        "prepare digital",
        "wait 300",
        "prepare digital",
        "until prepared 20000",
        "edit",
        "until shown 20000",
        "tab roll",
        "fold Per-Channel Levels",
        "wait 1500",
        "levels 0 black 0.3",
        "wait 300",
        "levels 1 white 0.7",
        "wait 300",
        "levels 0 black rest",
        "wait 600",
        "back",
        "wait 600",
    ];
    common::run(&root, &steps, &[]);
    let kept = common::sidecar(&photo);
    let bare = |c: LevelsChannel| LevelsSet::resting(c, kept.mode, kept.density_ceiling);
    let (red, green) = (kept.levels.get(LevelsChannel::Red), kept.levels.get(LevelsChannel::Green));
    assert!((red.black - bare(LevelsChannel::Red).black).abs() < 1e-6, "a handle rested lies on its rest: {red:?}");
    let white = LevelsChannel::Green.value_at_position(0.7, kept.mode);
    assert!((green.white - white).abs() < 1e-4, "the green white lies where it was laid: {} {white}", green.white);
    // Twin: the blue window, never touched, is not where the green white was laid.
    assert!((kept.levels.get(LevelsChannel::Blue).white - white).abs() > 1e-3, "blue keeps its own window");
}

#[test]
fn details_shows_the_full_resolution_at_its_ratio_and_the_badge_switches_it() {
    let root = Root::new("loupe");
    warm(&root);
    let steps = [
        "wait 1500",
        "prepare digital",
        "wait 300",
        "prepare digital",
        "until prepared 20000",
        "edit",
        "until shown 20000",
        "state colour",
        "tab details",
        "wait 3000",
        "state rest",
        "click loupe-ratio 0.5 0.5",
        "wait 2000",
        "state close",
        "back",
        "wait 600",
    ];
    common::run(&root, &steps, &[]);
    let loupe = |n: &str| root.state(n)["loupe"].clone();
    assert!(loupe("colour")["shown"].is_null(), "twin: the Colour tab asks no loupe: {}", loupe("colour"));
    assert_eq!(common::number(&loupe("rest")["shown"]["ratio"]), 1.5, "Details lays the loupe at 150 %: {}", loupe("rest"));
    assert_eq!(common::number(&loupe("close")["shown"]["ratio"]), 2.0, "the badge switches it to 200 %: {}", loupe("close"));
}

#[test]
fn a_kept_balance_lands_without_a_reading_and_a_tool_is_read_once_left() {
    let root = Root::new("balance-ahead");
    std::fs::create_dir_all(root.scans()).unwrap();
    let frames: Vec<_> = ["A.tif", "B.tif", "C.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 150, 100, 0.3 + 0.1 * i as f32);
    }
    common::prepared(&frames);
    let steps = [
        "wait 2000", "edit", "until shown 6000", "wait 4000", "state ahead", "auto balance.neutral", "wait 300", "state pressed",
        // Twin: an input that moves what the balance reads, pressed before its rest.
        "set filtration.red 0.1", "auto balance.warm", "wait 3000", "state moved",
        "set filtration.red 0.2", "wait 4000", "state rested", "auto balance.cold", "wait 300", "state rested-pressed",
        "tab crop", "set crop.angle 1", "wait 3000", "state on-tool", "tab colour", "wait 4000", "state left",
        "tab crop", "tab colour", "wait 2000", "state left-again", "back", "wait 1000",
    ];
    common::run(&root, &steps, &[]);

    let readings = |n: &str| root.state(n)["readings"].as_u64().unwrap();
    let names = ["ahead", "pressed", "moved", "rested", "rested-pressed", "on-tool", "left", "left-again"];
    println!("readings: {:?}", names.map(readings));
    assert!(readings("ahead") >= 3, "the open photo and its neighbours read ahead: {}", readings("ahead"));
    assert_eq!(readings("pressed"), readings("ahead"), "a kept balance lays with no reading");
    assert!(readings("moved") > readings("pressed"), "twin: an input moved, the press reads the photo again");
    assert!(readings("rested") > readings("moved"), "the hand at rest reads the photo ahead");
    assert_eq!(readings("rested-pressed"), readings("rested"), "so the press after a rest reads nothing");
    assert_eq!(readings("on-tool"), readings("rested-pressed"), "on a tool the photo is not read at each rest");
    assert_eq!(readings("left"), readings("on-tool") + 1, "the tool left reads it once");
    assert_eq!(readings("left-again"), readings("left"), "twin: in and out with no input reads nothing");
    assert!(common::sidecar(&frames[0]).balance_filters.is_some(), "the presses laid a balance");
}

#[test]
fn the_curves_the_mixer_and_the_saturation_take_the_hand_and_write_their_points() {
    use oni_settings::spectrogram::Band;
    let root = Root::new("editors");
    let photo = warm(&root);
    let steps = [
        "wait 1500",
        "prepare digital",
        "wait 300",
        "prepare digital",
        "until prepared 20000",
        "edit",
        "until shown 20000",
        "tab colour",
        "fold Film",
        "fold Colour",
        "fold Lighting",
        "fold Tone",
        "fold Effects",
        "fold ICC Profile Correction",
        "fold Curves",
        "wait 1500",
        "drag-on plot:curves 0.5 0.5 0.6 0.3",
        "wait 300",
        "curve 2 0.25 0.6",
        "wait 300",
        "fold Curves",
        "fold Colour Mixer",
        "wait 1500",
        "drag-on plot:wheel 0.6255 0.2828 0.6757 0.1959",
        "wait 300",
        "mixer 6 2 0.75",
        "wait 600",
        "fold Colour Mixer",
        "fold Saturation Curve",
        "wait 1500",
        "saturation 2 0.8",
        "wait 600",
        "state laid",
        "reset-block Curves",
        "wait 600",
        "back",
        "wait 600",
    ];
    common::run(&root, &steps, &[]);
    let kept = common::sidecar(&photo);
    let curves: oni_settings::curves::CurveSet = serde_json::from_value(root.state("laid")["editors"]["curves"].clone()).unwrap();
    let linked = &curves.linked.points;
    assert_eq!(linked.len(), 3, "the hand's press added a point: {linked:?}");
    assert!((linked[1].x - 0.6).abs() < 0.01 && (linked[1].y - 0.7).abs() < 0.01, "and dragged it where it let go: {linked:?}");
    let red = &curves.red.points;
    assert!(red.len() == 3 && (red[1].x - 0.25).abs() < 1e-6 && (red[1].y - 0.6).abs() < 1e-6, "{red:?}");
    let (hue, saturation, _) = kept.spectrogram.band(Band::Yellow);
    assert!(saturation > 0.2 && hue.abs() < 1.0, "the wheel's drag strengthens yellow along its spoke: {hue} {saturation}");
    assert!((kept.spectrogram.band(Band::Purple).2 - 0.5).abs() < 1e-5, "purple's luminance lies where its slider was laid");
    assert!((kept.saturation.points[2].y - 0.8).abs() < 1e-6, "{:?}", kept.saturation.points);
    // Twins: what no hand touched stays at rest.
    assert!(curves.green.is_neutral() && kept.spectrogram.band(Band::Red) == (0.0, 0.0, 0.0));
    assert_eq!(kept.saturation.points[0].y, 0.5);
    // Curves' Reset, laid by the registry as any block's, rests its curves alone: the mixer and saturation above hold.
    assert!(kept.manual_curves.is_neutral(), "{:?}", kept.manual_curves);
}
