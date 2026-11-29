use super::*;

#[test]
fn every_readout_writes_its_number_one_way() {
    assert_eq!(Field::Exposure.spec().readout.format(1.5), "+1.50 EV");
    assert_eq!(Field::ColorDensity.spec().readout.format(-0.25), "\u{2212}25%");
    assert_eq!(Field::Temperature.readout(1.0), "Warm +1.00 EV");
    assert_eq!(Field::Tint.readout(-1.5), "Green \u{2212}1.50 EV");
    assert_eq!((Field::Highlights.readout(0.25), Field::Shadows.readout(-0.5)), ("+25%".to_string(), "\u{2212}50%".to_string()));
    assert_eq!(Field::Contrast.readout(0.15), "+15%");
    assert_eq!(Field::Chrome.spec().readout.format(0.5), "50%");
    assert_eq!(Field::BalanceStrength.spec().readout.format(0.67), "67%");
    assert_eq!(Field::SharpenRadius.spec().readout.format(2.092), "2.1 px");
    assert_eq!(Field::Angle.spec().readout.format(-1.0), "\u{2212}1.00°");
    // Every slider names what its number counts, the ceiling's bare density, the compression's bare strength and a lens
    // correction's share of its slider aside.
    let bare = |text: &str| text.ends_with(|c: char| c.is_ascii_digit());
    let lens = [Field::Distortion, Field::FringeRed, Field::FringeBlue, Field::LensVignetting];
    for f in Field::ALL {
        let shown = f.readout(f.spec().range.1);
        assert_eq!(bare(&shown), f == Field::DensityCeiling || f == Field::ColourCompression || lens.contains(&f), "{f:?} reads {shown}");
    }
    assert_eq!((Field::Distortion.readout(-37.4), Field::LensVignetting.readout(0.3)), ("\u{2212}37".into(), "0".into()));
    // Twin: a number written without its unit is caught.
    assert!(bare(&number(0.25, 2, true, Unit::Bare)));
    // The black point reads in the sense its slider moves: stored negative, shown positive.
    assert!(Field::BlackPoint.readout(-0.1).starts_with('+'), "{}", Field::BlackPoint.readout(-0.1));
    // Twin: the stored value's own sign is what the slider never shows.
    assert!(Field::BlackPoint.spec().readout.format(-0.1).starts_with('\u{2212}'));
}

#[test]
fn a_colour_readout_names_the_end_it_leans_to_beside_its_true_unit() {
    assert_eq!((Field::Temperature.readout(-0.3), Field::Tint.readout(0.12)), ("Cool \u{2212}0.30 EV".into(), "Magenta +0.12 EV".into()));
    assert_eq!((Field::FlatTemperature.readout(0.2), Field::FlatTint.readout(-0.05)), ("Warm +20%".into(), "Green \u{2212}5%".into()));
    // At rest, or rounding to it, the readout leans nowhere and names no end.
    assert_eq!((Field::Temperature.readout(0.0), Field::Tint.readout(-0.004)), ("0.00 EV".into(), "0.00 EV".into()));
    // Only a colour axis names an end: Exposure's stops lean toward no hue.
    assert_eq!(Field::Exposure.readout(0.3), "+0.30 EV");
    // Twin: the stops alone, as the formatter writes them, leave the side to the reader.
    assert_eq!(Field::Temperature.spec().readout.format(-0.3), "\u{2212}0.30 EV");
}

#[test]
fn a_value_at_rest_reads_without_a_sign() {
    // The black point rests a hair off zero: it reads 0%, never a signed zero.
    assert_eq!(Field::BlackPoint.readout(Print::RESTING_BLACK_POINT), "0%");
    assert_eq!((Field::Exposure.readout(0.0), Field::Exposure.readout(-0.0)), ("0.00 EV".to_string(), "0.00 EV".to_string()));
    assert_eq!(number(-0.004, 2, true, Unit::Bare), "0.00");
    assert_eq!(number(-0.006, 2, true, Unit::Bare), "\u{2212}0.01");
    // Twin: shown, the rest is a negative zero, which Rust's own signed format writes with a hyphen.
    let shown = Field::BlackPoint.shown(Print::RESTING_BLACK_POINT) * 100.0;
    assert_eq!(format!("{shown:+.0}%"), "-0%");
}

#[test]
fn every_unit_sits_where_the_others_do() {
    assert_eq!(number(85.0, 0, false, Unit::Percent), "85%");
    assert_eq!(number(-4.0, 0, true, Unit::Degrees), "\u{2212}4°");
    assert_eq!(number(2.0, 2, false, Unit::Times), "2.00×");
    assert_eq!(number(12.0, 0, false, Unit::Pixels), "12 px");
    assert_eq!(number(0.3, 1, true, Unit::Stops), "+0.3 EV");
    // Twin: the percent spaced from its number is the old way, no longer written.
    assert_ne!(Readout::Percent.format(0.85), "85 %");
}

#[test]
fn every_field_has_its_place_in_the_slint_store() {
    let store = include_str!("../../../oni-ui/ui/store.slint");
    for f in Field::ALL {
        assert_eq!(Field::from_index(f.index()), Some(f));
        for suffix in ["fraction", "readout", "value"] {
            assert!(store.contains(&format!("{}-{suffix};", f.slint_name())), "{f:?} has no {suffix}");
        }
    }
    // The panel passes each slider's own index back.
    let panel = panel_source();
    for f in Field::ALL {
        // Source Balance names each row by the ends the mode gives it, so its label is the panel's.
        let named = |l: &str| l.contains(&format!("label: @tr(\"{}\");", f.spec().label)) || f.block() == Some(Block::SourceBalance);
        let wired = panel.lines().any(|l| {
            l.contains(&format!("field: {}; label: ", f.index())) && l.contains(&format!("fraction: Store.{}-fraction;", f.slint_name())) && named(l)
        });
        assert!(wired, "{f:?} is not wired by its index, label and fraction");
    }
    // Twin: a field the store never declared is caught.
    assert!(!store.contains("grain-fraction;"));
}

#[test]
fn each_slider_spans_its_knobs_range_on_a_mosaic_negative() {
    let s = oni_settings::PipelineSettings::rest(oni_settings::ConversionMode::Negative, true);
    for f in Field::ALL {
        assert_eq!(f.knob().range(&s), Some(f.spec().range), "{f:?}");
    }
    // The finish's rails are the same with a paper or none: compression rests on its paper's own, the lifts at none.
    let royal = oni_settings::PipelineSettings { print_paper: Some(oni_settings::PaperStock::of("kodak-royal-digital")), ..s.clone() };
    for f in [Field::ColourCompression, Field::BlackLift, Field::WhiteLift] {
        assert_eq!(f.knob().range(&royal), f.knob().range(&s), "{f:?}");
        assert!(f.base(&s) == 0.0 && f.mark(&s).is_none(), "{f:?}");
    }
    assert!(Field::ColourCompression.base(&royal) > 0.0 && Field::ColourCompression.mark(&royal).is_none());
    let own = oni_settings::PaperStock::of("kodak-royal-digital").rests().unwrap().lifts();
    assert_eq!((Field::BlackLift.base(&royal), Field::BlackLift.mark(&royal), Field::WhiteLift.mark(&royal)), (0.0, Some(own.0), Some(own.1)));
    // Twin: a drag onto the mark's place lands on the mark itself, one a hair off it does not.
    let track = crate::slider_track::track_on(Field::WhiteLift, &royal);
    let at = crate::slider_track::position_on(Field::WhiteLift, own.1, &track);
    assert_eq!(crate::slider_track::landed(Field::WhiteLift, at, &track, 0.0, Some(own.1)), own.1);
    assert_ne!(crate::slider_track::landed(Field::WhiteLift, at + 0.01, &track, 0.0, Some(own.1)), own.1);
    // Twin: on a plain file the ceiling's axis is another, which the spec does not claim to follow.
    let plain = oni_settings::PipelineSettings::rest(oni_settings::ConversionMode::Negative, false);
    assert_ne!(Field::DensityCeiling.knob().range(&plain), Some(Field::DensityCeiling.spec().range));
}

#[test]
fn a_value_rests_on_the_frames_own_import_state_and_measure() {
    use oni_settings::{ConversionMode, PipelineSettings};
    let slide = PipelineSettings::rest(ConversionMode::Positive, true);
    assert_eq!(Field::DensityCeiling.base(&slide), slide.density_ceiling);
    let negative = PipelineSettings::rest(ConversionMode::Negative, true);
    assert_eq!(Field::DensityCeiling.base(&negative), negative.density_ceiling);
    // Twin: the two rests differ, so a base read for the negative alone fails on the slide.
    assert_ne!(slide.density_ceiling, negative.density_ceiling);
    // Exposure rests at zero in every mode: the departure from its pipe's rest.
    assert_eq!((Field::Exposure.base(&negative), Field::Exposure.base(&slide)), (0.0, 0.0));
    let mut measured = negative.clone();
    let id = oni_settings::Id::new();
    measured.roll_reference = Some(oni_settings::frame::RollReference { id, stops: [0.3, 0.0, -0.2], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false });
    assert_eq!(Field::GainRed.base(&measured), 0.3, "a gain rests on the roll's stops");
    // Twin: the frame's own stops are not its rest.
    measured.gains.stops = [0.5, 0.0, 0.0];
    assert_eq!(Field::GainRed.base(&measured), 0.3);
    // A slide's temperature and tint rest on its measured gains'.
    let mut gained = slide.clone();
    gained.measured_gains = Some([0.4, 0.1, -0.2]);
    assert!((Field::GainTemperature.base(&gained) - 0.3).abs() < 1e-6 && (Field::GainTint.base(&gained) - 0.0).abs() < 1e-6);
    assert!(Field::GainTint.base(&PipelineSettings { measured_gains: Some([0.0, 0.3, 0.0]), ..slide }) > 0.29, "twin: green raised reads as tint");
}

/// The panel's Slint, its tabs' files after it.
pub(crate) fn panel_source() -> String {
    [
        include_str!("../../../oni-ui/ui/panel.slint"),
        include_str!("../../../oni-ui/ui/panel/state.slint"),
        include_str!("../../../oni-ui/ui/panel/parts.slint"),
        include_str!("../../../oni-ui/ui/panel/roll_tab.slint"),
        include_str!("../../../oni-ui/ui/panel/crop_tab.slint"),
        include_str!("../../../oni-ui/ui/panel/dedust_tab.slint"),
        include_str!("../../../oni-ui/ui/panel/color_tab.slint"),
        include_str!("../../../oni-ui/ui/panel/film_block.slint"),
        include_str!("../../../oni-ui/ui/panel/details_tab.slint"),
    ]
    .concat()
}

/// The `title:` of each block in one pane of the panel, in order.
fn pane_titles(panel: &str, pane: &str) -> Vec<String> {
    let body = &panel[panel.find(&format!("component {pane} ")).expect("the pane")..];
    let next = ["\ncomponent ", "\nexport component "].iter().filter_map(|m| body[1..].find(m)).min();
    let body = &body[..next.map_or(body.len(), |i| i + 1)];
    body.lines().filter_map(|l| l.trim().strip_prefix("title: @tr(\"")?.split('"').next().map(str::to_string)).collect()
}

/// Whether `shown` keeps `order`'s relative order, every one of its blocks found there.
fn follows(shown: &[String], order: &[String]) -> bool {
    let mut at = 0;
    shown.iter().all(|t| match order[at..].iter().position(|o| o == t) {
        Some(i) => {
            at += i + 1;
            true
        }
        None => false,
    })
}

#[test]
fn the_roll_tab_lays_its_blocks_in_its_order() {
    let order: Vec<String> =
        ["Prepared Roll", "Film Type", "Film Stock", "Flat-Field", "Scan Profile", "Camera Matrix", "Lens Corrections", "Filtration", "Highlight Detail", "Per-Channel Levels", "Balance Strength"]
        .map(String::from)
        .to_vec();
    let shown = pane_titles(&panel_source(), "RollPane");
    assert!(shown.len() >= 6, "{shown:?}");
    assert!(follows(&shown, &order), "the Roll tab shows {shown:?}, laid as {order:?}");
    // Twin: Per-Channel Levels and Balance Strength ahead of the ceiling break the order.
    let early: Vec<String> = ["Prepared Roll", "Film Type", "Flat-Field", "Per-Channel Levels", "Balance Strength", "Highlight Detail"].map(String::from).to_vec();
    assert!(!follows(&early, &order));
}

#[test]
fn the_black_point_runs_the_other_way() {
    let f = Field::BlackPoint;
    assert_eq!(f.track(), (-Print::POINT_RANGE.1, -Print::POINT_RANGE.0));
    assert_eq!(f.shown(0.1), -0.1);
    assert_eq!(Field::WhitePoint.shown(0.1), 0.1);
}

#[test]
fn frames_together_read_as_their_span_in_the_slider_s_sense() {
    assert_eq!(Field::Temperature.span_readout(0.37, 1.21), "Warm +0.37 \u{2026} +1.21 EV");
    assert_eq!(Field::Tint.span_readout(-0.4, -0.1), "Green \u{2212}0.40 \u{2026} \u{2212}0.10 EV");
    // Across rest the signs tell the ends apart, and no end is named.
    assert_eq!(Field::Temperature.span_readout(-0.2, 0.4), "\u{2212}0.20 \u{2026} +0.40 EV");
    // Frames reading the same show one value.
    assert_eq!(Field::Exposure.span_readout(0.5, 0.501), "+0.50 EV");
    // The black point runs the other way: its lowest shown is its highest stored.
    assert_eq!(Field::BlackPoint.span_readout(-0.1, 0.2), "\u{2212}20 \u{2026} +10%");
    // Twin: read in the stored sense, the black point's span would run the wrong way.
    assert_ne!(Field::BlackPoint.span_readout(-0.1, 0.2), Field::WhitePoint.span_readout(-0.1, 0.2));
}

/// The Store block titled `title`, up to the next block's title.
fn block_body<'a>(panel: &'a str, title: &str) -> &'a str {
    let body = &panel[panel.find(&format!(" Block {{\n        title: @tr(\"{title}\");")).expect("the block") + 1..];
    let next = body.find("title: @tr(\"").and_then(|t| body[t + 1..].find("title: @tr(\"").map(|i| t + 1 + i));
    &body[..next.unwrap_or(body.len())]
}

/// The `field:` index a line of Slint wires, if any.
fn field_of(line: &str) -> Option<i32> {
    line.split("field: ").nth(1)?.split(';').next()?.parse().ok()
}

/// The `field:` indices wired in the Store block titled `title`.
fn wired_in(panel: &str, title: &str) -> Vec<i32> {
    block_body(panel, title).lines().filter_map(field_of).collect()
}

/// The `field:` indices the block titled `title` lays only while its settings key is open.
fn behind_the_settings_key(panel: &str, title: &str) -> Vec<i32> {
    let body = block_body(panel, title);
    let Some(open) = body.split("open <=> root.").nth(1).and_then(|t| t.split(';').next()) else { return Vec::new() };
    let mut guarded = false;
    let mut out = Vec::new();
    for line in body.lines().map(str::trim) {
        if line.contains("Slider {") {
            guarded = line.starts_with(&format!("if root.{open}"));
        }
        out.extend(field_of(line).filter(|_| guarded));
    }
    out
}

/// Whether the Colour tab lays the colour with each channel's own points inside it, then the projector a slide shows on,
/// the light, the paper it prints on with its finish, the proofing paper's correction and the effects.
fn colour_first(titles: &[String]) -> bool {
    titles.windows(7).any(|w| w == ["Colour", "More Color Settings", "Projector", "Lighting", "Paper", "ICC Profile Correction", "Effects"])
}

#[test]
fn the_colour_tab_lays_the_colour_first_contrast_with_the_light() {
    let panel = panel_source();
    let titles = pane_titles(&panel, "ColorPane");
    assert!(colour_first(&titles), "{titles:?}");
    // Contrast is drawn, and reset, with the light; the effects keep the rest.
    let indices = |b: Block| b.fields().iter().map(|f| f.index()).collect::<Vec<_>>();
    assert_eq!(wired_in(&panel, "Lighting"), indices(Block::Lighting));
    assert_eq!(wired_in(&panel, "Effects"), indices(Block::Effects));
    assert_eq!(Field::Contrast.block(), Some(Block::Lighting));
    // Twin: the light ahead of the colour, the paper ahead of the light, and Contrast among the effects, are each caught.
    let swapped = ["Lighting", "Colour", "More Color Settings", "Paper", "Projector", "ICC Profile Correction", "Effects"].map(String::from);
    assert!(!colour_first(&swapped));
    let paper_first = ["Colour", "More Color Settings", "Paper", "Projector", "Lighting", "ICC Profile Correction", "Effects"].map(String::from);
    assert!(!colour_first(&paper_first));
    let old = ": Block {\n        title: @tr(\"Effects\");\n        StoreSlider { field: 8; }\n        StoreSlider { field: 9; }\n        StoreSlider { field: 10; }\n";
    assert_ne!(wired_in(old, "Effects"), indices(Block::Effects));
}

#[test]
fn balance_strength_stands_behind_its_keys_settings_alone_in_the_panel() {
    let panel = panel_source();
    // Behind the Colour block's settings key, as the flat-field's settings stand behind theirs.
    let strength = Field::BalanceStrength.index();
    assert_eq!(behind_the_settings_key(&panel, "Colour"), [strength], "only the dose behind the key's settings");
    let flat = [Field::FlatAmount, Field::FlatTemperature, Field::FlatTint].map(|f| f.index());
    assert_eq!(behind_the_settings_key(&panel, "Flat-Field"), flat);
    // Closed until the hand opens it.
    assert!(panel.contains("    property <bool> balance-settings;\n"), "the key's settings open closed");
    let wired = |text: &str| text.matches(&format!("field: {strength}; ")).count();
    assert_eq!(wired(&panel), 1, "one Balance strength in the whole panel");
    // Its reset is the slider's own: the Colour block's reset leaves the key's dose alone.
    assert_eq!(Field::BalanceStrength.block(), None);
    assert_eq!(Field::Temperature.block(), Some(Block::Color));
    // Twin: the dose at the surface, right under the key, is caught, and so is a second one.
    let surface = panel.replace("if root.balance-settings: StoreSlider { field: 11;", "StoreSlider { field: 11;");
    assert_eq!(behind_the_settings_key(&surface, "Colour"), [] as [i32; 0]);
    assert_eq!(wired(&format!("{panel}StoreSlider {{ field: 11; label: @tr(\"Strength\"); }}")), 2);
}

/// Each Store block's `block:` index and the `Store.<name>-modified` flag it shows, as laid.
fn reset_indices(panel: &str) -> Vec<(i32, String)> {
    let mut pending = None;
    let mut out = Vec::new();
    for line in panel.lines().map(str::trim) {
        if line.starts_with("title: @tr(\"") {
            pending = None;
        } else if let Some(n) = line.strip_prefix("block: ").and_then(|t| t.strip_suffix(';')) {
            pending = n.parse().ok();
        } else if let Some(name) = line.strip_prefix("modified: Store.").and_then(|t| t.strip_suffix("-modified;")) {
            out.push((pending.expect("a Store block names its index"), name.to_string()));
        }
    }
    out
}

#[test]
fn each_blocks_reset_key_clears_the_block_it_shows() {
    let named = [
        (Block::Color, "color"),
        (Block::Lighting, "lighting"),
        (Block::Effects, "effects"),
        (Block::DensityCeiling, "density-ceiling"),
        (Block::Sharpening, "sharpening"),
        (Block::ChromaDenoise, "chroma-denoise"),
        (Block::Texture, "texture"),
        (Block::PaperCorrection, "paper-correction"),
        (Block::SourceBalance, "source-balance"),
        (Block::FlatField, "flat-field"),
        (Block::ChannelPoints, "channel-points"),
        (Block::FilmEffects, "film-effects"),
        (Block::LensCorrections, "lens-corrections"),
        (Block::Film, "film"),
    ];
    let of = |name: &str| named.iter().find(|(_, n)| *n == name).map(|(b, _)| *b);
    let laid = reset_indices(&panel_source());
    assert_eq!(laid.len(), Block::ALL.len(), "{laid:?}");
    for (index, name) in &laid {
        assert_eq!(Block::from_index(*index), of(name), "block {index} shows {name}");
    }
    // Twin: Sharpening at the index it held beside a Balance Strength block resets Chroma Denoise.
    assert_ne!(Block::from_index(6), of("sharpening"));
}

/// Every `field: N` a slider wires, with the `Store.<stem>-fraction` it shows beside it: the pairs
/// the line holds, and the lines naming a field with no such fraction.
fn slider_pairs(panel: &str) -> (Vec<(i32, String)>, usize) {
    let mut pairs = Vec::new();
    let mut unpaired = 0;
    for line in panel.lines() {
        // A bare `field: -1` is a component's default, not a slider.
        let Some(n) = field_of(line).filter(|n| *n >= 0) else { continue };
        let stem = line.split("fraction: Store.").nth(1).and_then(|t| t.split("-fraction;").next());
        match stem {
            Some(stem) => pairs.push((n, stem.to_string())),
            None => unpaired += 1,
        }
    }
    (pairs, unpaired)
}

/// The sliders whose `field:` index names another field than their fraction's.
fn crossed(panel: &str) -> Vec<(i32, String)> {
    slider_pairs(panel).0.into_iter().filter(|(n, stem)| Field::from_index(*n).map(Field::slint_name) != Some(stem.as_str())).collect()
}

#[test]
fn every_slider_names_one_field_twice() {
    let panel = panel_source();
    let (pairs, unpaired) = slider_pairs(&panel);
    assert_eq!((crossed(&panel), unpaired), (vec![], 0), "a slider's index and its Store fraction name two fields");
    assert!(pairs.len() >= 32, "the panes' sliders are all read: {}", pairs.len());
    // Twin: an index shifted by one on the Exposure slider is caught.
    let shifted = panel.replace("field: 3; label: @tr(\"Exposure\")", "field: 4; label: @tr(\"Exposure\")");
    assert_ne!(shifted, panel);
    assert_eq!(crossed(&shifted), [(4, "exposure".to_string())]);
}

/// On a paper C, M and Y lay their filter on the negative, in stops: the enlarger's dial stays at its rest.
#[test]
fn on_a_paper_a_filter_moved_moves_the_negative_and_leaves_the_enlargers_dial() {
    use oni_core::knob::{Channel, Knob};
    let rest = oni_settings::PipelineSettings::rest(oni_settings::ConversionMode::Digital, true);
    let s = oni_settings::PipelineSettings { print_paper: Some(oni_settings::PaperStock::of("kodak-endura-premier")), ..rest };
    let dial = |s: &oni_settings::PipelineSettings| oni_pipeline::conversion::printing(s).expect("on its paper").filtration;
    let own = |s: &oni_settings::PipelineSettings| oni_pipeline::conversion::stage47(s).negative.map_or([0.0; 3], |n| n.own_shift);
    for c in [Channel::Red, Channel::Green, Channel::Blue] {
        let moved = Knob::Filtration(c).set(&s, Knob::Filtration(c).get(&s) + 0.2);
        assert_eq!(dial(&moved), dial(&s), "{c:?}: the enlarger at its rest");
        let stops = own(&moved).map(|v| v / std::f32::consts::LOG10_2);
        let filters = moved.print.filters();
        assert!((0..3).all(|k| (stops[k] - filters[k]).abs() < 1e-5) && filters != [0.0; 3], "{c:?}: {stops:?}");
        // Twin: at rest the negative takes no filter.
        assert_eq!(own(&s), [0.0; 3]);
    }
}

#[test]
fn grain_size_reads_in_the_photo_s_own_pixels_and_steps_by_them() {
    let f = Field::GrainSize;
    // 20 µm of a 36 mm frame: 3.4 px on a 24 Mpx scan, 4.6 px on a 47 Mpx one, on the film while none is known.
    assert_eq!((f.readout_on(20.0, Some(6048.0)), f.readout_on(20.0, Some(8368.0)), f.readout(20.0)), ("3.4 px".into(), "4.6 px".into(), "20 µm".into()));
    let track = crate::slider_track::track_range(f);
    let pressed = crate::slider_track::stepped_on(f, 20.0, 3, &track, Some(6048.0));
    assert_eq!(f.readout_on(pressed, Some(6048.0)), "3.7 px", "a key's three steps of the readout's last digit");
    assert_eq!(f.readout_on(crate::slider_track::stepped_on(f, pressed, -3, &track, Some(6048.0)), Some(6048.0)), "3.4 px");
    // The track's ends in pixels follow the scan: 10 to 60 µm.
    assert_eq!((f.readout_on(track.start().to_owned(), Some(6048.0)), f.readout_on(*track.end(), Some(6048.0))), ("1.7 px".into(), "10.1 px".into()));
    // Twin: a step on the film's micrometres, blind to the scan, moves three of them, half a pixel here.
    assert_eq!(f.readout_on(crate::slider_track::stepped(f, 20.0, 3, &track), Some(6048.0)), "3.9 px");
}
