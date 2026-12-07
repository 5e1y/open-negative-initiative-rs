//! A digital photo takes no Auto White Point: opened while Settings keeps the mode on, it lays and reads none, Lighting
//! shows it no Auto key and its Reset rests its White point, one an earlier reading laid included. Twin: a negative on
//! its roll is read as it opens and again once recropped, shows the key, and each rest lays the reading kept.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::fields::{Block, Field};
use oni_app::{Act, Framing, Library, PanelState, PanelTab, Store};
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::frame::RollReference;
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::Duration;

use crate::common;

pub(crate) fn a_digital_photo_takes_no_auto_white_point_and_lighting_shows_it_no_auto_key() {
    let root = common::Root::new("auto-white-open");
    let folder = root.join("Phone");
    let canonical = |name: &str| PathBuf::from(oni_library::paths::canonical(&folder.join(name)));
    let (rest, mut negative) = (PipelineSettings::rest(ConversionMode::Digital, false), PipelineSettings::rest(ConversionMode::Negative, false));
    negative.roll_reference = Some(RollReference { id: Id::new(), stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false });
    let negative = oni_core::parameters::imported(&negative);
    // A never white-pointed, C laid by an earlier reading; N a negative on its roll, a ramp from left to right, so a
    // square cut from its middle reads other lights than the whole frame.
    let laid = PipelineSettings { auto_white_point: Some(0.05), ..oni_core::auto::whitened(&rest, 0.05) };
    for (name, s) in [("A.tif", &rest), ("C.tif", &laid)] {
        common::graded_tiff(&folder.join(name), 240, 160, 0.45);
        sidecar::write(s, &canonical(name), WriteOptions::default()).unwrap();
    }
    oni_fixtures::tiff::pixels_tiff(&folder.join("N.tif"), 240, 160, |x, _| [0.2 + 0.6 * x as f32 / 240.0; 3]);
    sidecar::write(&negative, &canonical("N.tif"), WriteOptions::default()).unwrap();
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let open = || ctl.state.borrow().store().settings().clone();
    let lit = || (open().print.white_point, open().auto_white_point);
    let kept = |name: &str| sidecar::auto_white(&canonical(name), false);
    assert!(oni_core::auto::Modes::current().white, "Settings keeps Auto White Point on");
    app.read(&folder);
    rig.settle();
    let open_named = |name: &str| {
        let i = oni_app::app::tiles(w).into_iter().find(|t| t.caption == name).unwrap_or_else(|| panic!("{name}")).index;
        w.global::<Library>().invoke_tile_opened(i);
        rig.until(name, Duration::from_secs(30), || ctl.state.borrow().open_path().is_some_and(|o| o.ends_with(&format!("{name}.tif"))));
        w.global::<PanelState>().set_tab(PanelTab::Color);
        w.global::<PanelState>().invoke_tab_picked(PanelTab::Color);
        for _ in 0..3 {
            rig.settle();
        }
        // Lighting brought into view: the blocks above it folded.
        for above in ["Hide Film Base", "Hide Film", "Hide Colour"] {
            if let Some(fold) = common::placed(w, Role::Button, above).first() {
                common::click(rig, w, fold.middle());
                rig.settle();
            }
        }
    };
    // Lighting's keys in view: Exposure's two, and its Auto key.
    let keys = || (common::keys_named(w, "Exposure").len(), common::placed(w, Role::Button, "Auto").len());
    let reset = || {
        ctl.act(Act::Reset);
        rig.pump();
    };

    // Twin first, so the reading is seen at work: the negative is read as it opens and shows Lighting's Auto key.
    open_named("N");
    rig.until("N's White point read as it opened", Duration::from_secs(60), || kept("N.tif").is_some());
    rig.settle();
    let first = kept("N.tif").unwrap();
    let read = first.white;
    assert_ne!(read, negative.print.white_point, "the dim photo reads a White point of its own");
    assert_eq!(keys(), (2, 1), "a negative's Lighting shows its Auto key");
    reset();
    assert_eq!(lit(), (read, Some(read)), "a negative's Reset lays the White point read as it opened");
    assert_eq!(oni_core::compare::reference(&open()).print.white_point, read, "and Compare's before holds it");
    let store = w.global::<Store>();
    store.invoke_step(Field::WhitePoint.index(), 6);
    rig.pump();
    assert_ne!(open().print.white_point, read);
    store.invoke_reset(Block::ALL.iter().position(|b| *b == Block::Lighting).unwrap() as i32);
    rig.pump();
    assert_eq!(open().print.white_point, read, "and Lighting's own reset");
    // Recropped to a square, the frame is read again as the crop is left, kept under its own fingerprint; Reset lays it.
    ctl.act(Act::Framing);
    rig.settle();
    w.global::<Framing>().invoke_ratio_picked(3);
    rig.settle();
    common::click(rig, w, common::the(w, Role::Button, "DONE").middle());
    rig.until("the recropped frame read", Duration::from_secs(60), || kept("N.tif").is_some_and(|k| k.fingerprint != first.fingerprint));
    let second = kept("N.tif").unwrap().white;
    assert_ne!(second, read, "the square's lights read apart from the whole frame's");
    reset();
    assert_eq!(lit(), (second, Some(second)), "Reset lays the reading of the frame as it rests");
    assert_ne!(open().print.white_point, read, "twin: never the earlier frame's");

    // The digital photo: nothing laid, nothing read, no key, and a Reset that rests its White point.
    open_named("A");
    assert_eq!((lit(), kept("A.tif")), ((rest.print.white_point, None), None), "a digital photo opens on no White point and is not read");
    assert_eq!(keys(), (2, 0), "Lighting, in view, shows a digital photo no Auto key");
    reset();
    assert_eq!(lit(), (rest.print.white_point, None), "its Reset rests its White point");

    // A White point an earlier reading laid stays the photo's own until its Reset.
    open_named("C");
    assert_eq!(lit(), (0.05, Some(0.05)), "C's White point, laid, does not move as it opens");
    reset();
    assert_eq!(lit(), (rest.print.white_point, None), "its Reset rests it, the reading it kept gone with it");
}
