//! The parameters' resets, a block's and the photo's, on photos every slider of which a hand moved and whose balance and
//! White point were read and kept, so each automation's rest is reached.

use oni_core::auto::Modes;
use oni_core::balance::{Auto, Outcome};
use oni_core::knob::Knob;
use oni_params::{Eyes, Prefs, Tab, rest};
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};
const READ: [f32; 3] = [0.12, -0.04, 0.03];
const WHITE: f32 = 0.07;

/// Eyes that keep one balance and one White point for every photo, or nothing.
struct Kept(bool);

impl Eyes for Kept {
    fn balance(&self, _: &str, _: &PipelineSettings) -> Option<Outcome> {
        None
    }

    fn kept_balance(&self, _: &str, _: &PipelineSettings) -> Option<Outcome> {
        self.0.then_some(Outcome { reference: None, filters: READ })
    }

    fn white_point(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        None
    }

    fn kept_white(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        self.0.then_some(WHITE)
    }
}

/// Photos moved on every slider, Settings laying Auto Soft and Auto White Point as they do at first.
fn edited() -> Vec<PipelineSettings> {
    Modes { white: true, balance: Some(Auto::Soft) }.make_current();
    let mut negative = PipelineSettings::rest(ConversionMode::Negative, true);
    negative.balance_filters = Some([0.05, 0.02, -0.01]);
    negative.auto_white_point = Some(0.03);
    negative.flat_field.mask = oni_settings::frame::FlatFieldMask::ValoiEasy35V1;
    let digital = PipelineSettings::rest(ConversionMode::Digital, true).picking(VirtualStock::all()[2]);
    let sliders = || oni_params::all().iter().filter_map(|p| p.slider());
    [negative, digital].into_iter().map(|s| sliders().fold(s, |s, k| k.knob.set(&s, k.range.0 * 0.3 + k.range.1 * 0.7))).collect()
}

/// The block holding the slider moving `knob`.
fn block_of(knob: Knob) -> (Tab, &'static str) {
    let p = oni_params::all().iter().find(|p| p.slider().is_some_and(|k| k.knob == knob)).expect("a slider");
    (p.tab, p.block)
}

/// Colour's reset lays the balance kept for the photo on the block at rest, Lighting's the White point kept, the flat
/// field's clears the mask picked. Twin: eyes that keep nothing lay neither, and the flat field's sliders alone keep the mask.
#[test]
fn a_blocks_reset_lays_what_its_automations_keep() {
    let outcome = Outcome { reference: None, filters: READ };
    let reset = |knob, eyes: &Kept, s: &PipelineSettings| {
        let (tab, name) = block_of(knob);
        rest::block(tab, name, Prefs::default(), eyes, "photo", s)
    };
    for s in edited() {
        let none = reset(Knob::Temperature, &Kept(false), &s);
        assert_eq!(reset(Knob::Temperature, &Kept(true), &s), oni_core::balance::rest_read(none, Some(&outcome)), "{:?}", s.mode);
    }
    let s = &edited()[0];
    let none = reset(Knob::WhitePoint, &Kept(false), s);
    assert_eq!(reset(Knob::WhitePoint, &Kept(true), s), oni_core::auto::rest_white(none.clone(), Some(WHITE)));
    assert_ne!(reset(Knob::WhitePoint, &Kept(true), s), none, "twin: the White point kept is laid");
    assert_ne!(reset(Knob::Temperature, &Kept(true), s), reset(Knob::Temperature, &Kept(false), s), "twin: the balance kept is laid");
    let flat = reset(Knob::FlatFieldAmount, &Kept(true), s);
    assert_eq!(flat.flat_field, Default::default(), "the flat field's reset clears it whole");
    let (tab, name) = block_of(Knob::FlatFieldAmount);
    let sliders = oni_params::in_block(tab, name).filter_map(|p| p.slider());
    let rested = sliders.fold(s.clone(), |next, k| k.knob.set(&next, k.rest.of(k.knob, s, Modes::current())));
    assert_ne!(rested.flat_field.mask, flat.flat_field.mask, "twin: the mask stays without the block's clearing");
}

/// The photo's reset lays the blank photo, then the balance and White point kept; twin, eyes that keep nothing miss it.
#[test]
fn the_photos_reset_lays_what_the_apps_lays() {
    let outcome = Outcome { reference: None, filters: READ };
    for s in edited() {
        let laid = oni_core::balance::rest_read(oni_core::parameters::reset_blank(&s), Some(&outcome));
        let app = oni_core::auto::rest_white(laid, Some(WHITE));
        assert_eq!(rest::photo(&Kept(true), "photo", &s), app, "{:?}", s.mode);
        if !s.mode.is_digital() {
            assert_ne!(rest::photo(&Kept(false), "photo", &s), app);
        }
    }
}

/// Eyes keeping another White point for each photo, as each frame shown together keeps its own reading.
struct ByPath;

impl Eyes for ByPath {
    fn balance(&self, _: &str, _: &PipelineSettings) -> Option<Outcome> {
        None
    }

    fn kept_balance(&self, _: &str, _: &PipelineSettings) -> Option<Outcome> {
        None
    }

    fn white_point(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        None
    }

    fn kept_white(&self, path: &str, _: &PipelineSettings) -> Option<f32> {
        Some(if path == "b" { 2.0 * WHITE } else { WHITE })
    }
}

/// A block's reset lays on each frame it reaches the reading kept for that frame's own photo, the open one's included.
/// Twin: eyes that read nothing by path lay the same White point on both, the readings kept missed.
#[test]
fn a_blocks_reset_reads_each_frames_own_readings() {
    let s = &edited()[0];
    let (tab, name) = block_of(Knob::WhitePoint);
    let each = crate::editor::reset::block_rest(tab, name, Prefs::default(), ByPath);
    let none = rest::block(tab, name, Prefs::default(), &rest::Unread, "", s);
    assert_eq!(each.on("a", s), oni_core::auto::rest_white(none.clone(), Some(WHITE)));
    assert_eq!(each.on("b", s), oni_core::auto::rest_white(none.clone(), Some(2.0 * WHITE)));
    let unread = crate::editor::reset::block_rest(tab, name, Prefs::default(), rest::Unread);
    assert_eq!(unread.on("a", s), unread.on("b", s));
    assert_ne!(unread.on("b", s), each.on("b", s));
}
