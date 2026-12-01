//! A gallery's tiles with no medal draw none: a medal with no place, drawn at opacity 0, cost every tile a layer and
//! two blurred shadows at each frame of a scroll, the GPU's frame three times as long on a full screen of tiles.

use oni_app::Library;
use slint::ComponentHandle;
use std::time::Duration;

use crate::common;

/// The medals the window draws.
fn drawn(window: &oni_app::MainWindow) -> usize {
    i_slint_backend_testing::ElementHandle::find_by_element_type_name(window, "Medal").count()
}

pub(crate) fn a_gallery_s_tiles_with_no_medal_draw_none() {
    let root = common::Root::new("gallery-medals");
    let folder = root.scans();
    for i in 0..60 {
        common::plain_tiff(&folder.join(format!("F{i:02}.tif")), 96, 64, 0.3 + 0.01 * i as f32);
    }
    let Some(app) = common::launch(root).size(1600, 1000).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let lib = shell.window.global::<Library>();
    app.read(&folder);
    rig.until("the thumbnails", Duration::from_secs(60), || {
        rig.pump();
        slint::Model::iter(&lib.get_tiles()).filter(|t| t.picture.size().width > 0).count() >= 20
    });
    rig.settle();
    assert_eq!(drawn(&shell.window), 0, "a gallery with no medal draws none");
    // Laid on the tiles the gallery shows, the drawing alone judged.
    let tiles = lib.get_tiles();
    for row in 0..slint::Model::row_count(&tiles) {
        let mut tile = slint::Model::row_data(&tiles, row).expect("a tile");
        tile.medal = 1;
        slint::Model::set_row_data(&tiles, row, tile);
    }
    rig.settle();
    assert!(drawn(&shell.window) >= 20, "twin: the medals laid are drawn, {}", drawn(&shell.window));
}
