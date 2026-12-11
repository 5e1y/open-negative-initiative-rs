//! The parameters' resets against the engine's, a block's and the photo's, on photos every slider of which a hand moved and
//! whose balance and White point were read and kept, so each automation's rest is reached.

use oni_engine::fields::{Block, Field};
use oni_core::auto::Modes;
use oni_core::balance::{Auto, Outcome};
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

    fn base(&self, _: &str, _: &PipelineSettings, _: oni_settings::cg::Point, _: f64) -> Option<[f32; 3]> {
        None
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
    [negative, digital]
        .into_iter()
        .map(|s| Field::ALL.iter().fold(s, |s, f| f.knob().set(&s, f.spec().range.0 * 0.3 + f.spec().range.1 * 0.7)))
        .collect()
}

/// The app's block reset on one photo, as its reset key lays it (`reset_block`).
fn app_block(s: &PipelineSettings, b: Block) -> PipelineSettings {
    let rested = oni_engine::store::rested(s, b);
    let rested = if b == Block::Color { oni_core::balance::rest_read(rested, Some(&Outcome { reference: None, filters: READ })) } else { rested };
    if b.fields().contains(&Field::WhitePoint) { oni_core::auto::rest_white(rested, Some(WHITE)) } else { rested }
}

/// The module's block holding the block's first slider shown.
fn module_block(s: &PipelineSettings, b: Block) -> Option<(Tab, &'static str)> {
    let f = b.fields().iter().find(|f| f.shown_in(s))?;
    oni_params::all().iter().find(|p| p.slider().is_some_and(|k| k.knob == f.knob())).map(|p| (p.tab, p.block))
}

/// Every block's reset lays what the engine's lays, the flat field's clearing the mask picked. Twin: eyes that keep nothing
/// miss the Colour and Lighting, and a flat field's sliders rested alone keep the mask.
#[test]
fn a_blocks_reset_lays_what_the_apps_lays() {
    for s in edited() {
        for b in Block::ALL {
            let Some((tab, name)) = module_block(&s, b) else { continue };
            let ours = rest::block(tab, name, Prefs::default(), &Kept(true), "photo", &s);
            assert_eq!(format!("{ours:?}"), format!("{:?}", app_block(&s, b)), "{b:?} on {:?}", s.mode);
        }
    }
    let s = &edited()[0];
    for b in [Block::Color, Block::Lighting] {
        let (tab, name) = module_block(s, b).expect("shown");
        assert_ne!(rest::block(tab, name, Prefs::default(), &Kept(false), "photo", s), app_block(s, b), "{b:?}");
    }
    let (tab, name) = module_block(s, Block::FlatField).expect("shown with its mask");
    assert_eq!(rest::block(tab, name, Prefs::default(), &Kept(true), "photo", s), app_block(s, Block::FlatField));
    let sliders = oni_params::in_block(tab, name).filter_map(|p| p.slider());
    let rested = sliders.fold(s.clone(), |next, k| k.knob.set(&next, k.rest.of(k.knob, s, Modes::current())));
    assert_ne!(rested, app_block(s, Block::FlatField), "the mask stays without the block's clearing");
}

/// The photo's reset lays what the engine's Reset lays (`reset_frames_read`); twin, eyes that keep nothing miss it.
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
