//! A photo of a roll never prepared, opened from the gallery, opens neither Prepare nor the editor: the gallery stays,
//! a notice saying to prepare the roll first, the column showing its Prepare as. A photo of a prepared roll opens.

use oni_app::{Act, App, Bar, Library, Preparing, Told};
use slint::ComponentHandle;
use std::time::Duration;

use crate::common;

pub(crate) fn a_photo_of_a_roll_never_prepared_opens_nothing_and_says_so_a_prepared_one_opens() {
    let root = common::Root::new("open-unprepared");
    let (raw, done) = (root.join("Scans").join("Raw"), root.join("Scans").join("Done"));
    for (name, tone) in [("A.tif", 0.7), ("B.tif", 0.5)] {
        common::graded_tiff(&raw.join(name), 240, 160, tone);
        common::graded_tiff(&done.join(name), 240, 160, tone);
    }
    common::prepared(&["A.tif", "B.tif"].map(|n| done.join(n)));
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, p, told, gallery) = (w.global::<Library>(), w.global::<Preparing>(), w.global::<Told>(), w.global::<App>());
    let open = |folder: &std::path::Path| {
        shell.open_folder(folder);
        rig.until("the folder read", Duration::from_secs(30), || ctl.state.borrow().read_done() && ctl.state.borrow().order().len() == 2);
        rig.settle();
    };
    // A double click on A's tile, as the hand gives it.
    let double = || {
        let t = oni_app::app::tiles(w).into_iter().find(|t| t.caption == "A").expect("A's tile");
        let at = (lib.get_grid_x() + t.x + t.width / 2.0, lib.get_grid_y() + t.y - lib.get_scroll() + t.height / 2.0);
        std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
        common::click(rig, w, at);
        common::click(rig, w, at);
        rig.settle();
    };
    let said = || told.get_shown() && told.get_message().as_str() == "To edit this photograph, prepare the roll first";

    // Never prepared: a double click keeps the gallery, Prepare shut, the notice shown, the column on Prepare as.
    open(&raw);
    double();
    assert!(gallery.get_gallery() && !p.get_shown() && ctl.state.borrow().open_path().is_none(), "nothing opens");
    assert!(said(), "the notice says why: {:?}", told.get_message());
    rig.until("the column's Prepare as", Duration::from_secs(10), || {
        rig.pump();
        p.get_staged()
    });
    // Return on the grid and the bar's EDIT say the same.
    told.invoke_closed();
    rig.pump();
    rig.key("\r");
    rig.settle();
    assert!(gallery.get_gallery() && !p.get_shown() && said(), "Return opens nothing either");
    told.invoke_closed();
    rig.pump();
    w.global::<Bar>().invoke_act(Act::ToggleMode);
    rig.settle();
    assert!(gallery.get_gallery() && !p.get_shown() && said(), "EDIT opens nothing either");
    told.invoke_closed();

    // Twin: a photo of a prepared roll opens in the editor, no notice.
    open(&done);
    double();
    rig.until("A open in the editor", Duration::from_secs(30), || {
        rig.pump();
        !gallery.get_gallery() && ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("A.tif"))
    });
    assert!(!p.get_shown() && !told.get_shown());
}
