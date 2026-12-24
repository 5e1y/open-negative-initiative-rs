use super::*;

mod carried;
mod rested;
mod drawn;
mod moved;

/// A look of an image of `full` pixels on a surface of `canvas` pixels with `inset` over one edge.
fn looking(full: (f64, f64), canvas: (f64, f64), inset: Bands) -> Look {
    let mut look = Look { full, ..Look::default() };
    look.stage_on(canvas, inset);
    look
}

#[test]
fn a_photo_is_fitted_whole_in_the_stage_a_band_leaves_on_any_edge() {
    // Upright, a 3:2 frame under a sheet 1000 px tall: 1080 wide, centred in the 1000 px above it.
    let upright = looking((6000.0, 4000.0), (1080.0, 2000.0), Bands { bottom: 1000.0, ..Bands::default() }).displayed().unwrap();
    assert_eq!(upright.photo, Bounds { left: 0.0, top: 140.0, right: 1080.0, bottom: 860.0 });
    assert_eq!(upright.stage, Bounds { left: 0.0, top: 0.0, right: 1080.0, bottom: 1000.0 });
    // On its side, a 2:3 frame beside a panel down the left: centred in the 1600 px right of it.
    let beside = looking((4000.0, 6000.0), (2400.0, 1080.0), Bands { left: 800.0, ..Bands::default() }).displayed().unwrap();
    assert_eq!(beside.photo, Bounds { left: 1240.0, top: 0.0, right: 1960.0, bottom: 1080.0 });
    assert_eq!((beside.scale, beside.fit, beside.fitted), (0.18, 0.18, true));
    // Twin: the stage laid from the surface's corner puts the frame under the panel's edge.
    let cornered = Displayed::of(
        &Viewport::default(),
        &Framing { full: (4000.0, 6000.0), stage: Stage { at: (0.0, 0.0), size: (1600.0, 1080.0) }, mat: Mat::default() },
        Turn::default(),
    );
    assert_ne!(cornered.photo, beside.photo);
    assert_eq!(Stage::of((1080.0, 2000.0), Bands { bottom: 2500.0, ..Bands::default() }).size, (1080.0, 1.0), "a band past the surface leaves a pixel");
}

const MAT: Mat = Mat { left: 40.0, top: 120.0, right: 40.0, bottom: 200.0, release: 2.0, bias: 0.4, panorama: 3.0 };

/// A look of an image of `full` pixels on an upright 1080 by 2000 surface, `inset` over its foot, inside `MAT`.
fn matted(full: (f64, f64), inset: f64) -> Look {
    let mut look = Look { full, mat: MAT, ..Look::default() };
    look.stage_on((1080.0, 2000.0), Bands { bottom: inset, ..Bands::default() });
    look
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn a_photo_is_fitted_inside_the_mat_its_height_to_spare_split_by_the_bias() {
    // A 3:2 frame fitted by its width in the 1000 px the mat leaves across: 667 px tall, 1680 px of room.
    let at = matted((6000.0, 4000.0), 0.0).displayed().unwrap();
    assert!(close(at.fit, 1000.0 / 6000.0) && at.fitted);
    assert!(close(at.photo.left, 40.0) && close(at.photo.right, 1040.0));
    let spare = 1680.0 - 4000.0 * at.fit;
    assert!(close(at.photo.top, 120.0 + 0.4 * spare), "{:?}", at.photo);
    assert!(close(2000.0 - 200.0 - at.photo.bottom, 0.6 * spare));
    // Twin: centred, as a frame with no bias lies, the gap above is a half of the room, not 0.4.
    assert!(!close(at.photo.top, 120.0 + 0.5 * spare));
}

#[test]
fn a_photo_fitted_by_its_height_or_wider_than_the_panorama_is_centred() {
    // A 1:2 frame fitted by its height: the mat's top and foot, centred across.
    let tall = matted((2000.0, 4000.0), 0.0).displayed().unwrap();
    assert!(close(tall.photo.top, 120.0) && close(tall.photo.bottom, 1800.0), "{:?}", tall.photo);
    assert!(close(tall.photo.left - 40.0, 1040.0 - tall.photo.right));
    // A 4:1 panorama has room above and below, shared evenly.
    let wide = matted((8000.0, 2000.0), 0.0).displayed().unwrap();
    assert!(close(wide.photo.top - 120.0, 1800.0 - wide.photo.bottom), "{:?}", wide.photo);
    // Twin: a 3:1 panorama, at the limit, still takes the bias.
    let three = matted((6000.0, 2000.0), 0.0).displayed().unwrap();
    assert!(!close(three.photo.top - 120.0, 1800.0 - three.photo.bottom));
}

#[test]
fn the_mat_melts_with_the_zoom_to_none_at_its_release() {
    let mut look = matted((2000.0, 4000.0), 0.0);
    let fit = look.displayed().unwrap().fit;
    let region = |look: &Look| look.framing().region(look.framing().melted(look.framing().scale(&look.viewport)));
    assert_eq!(region(&look), (40.0, 120.0, 1000.0, 1680.0), "the whole mat at fit");
    look.set(Some(1.5 * fit), (0.5, 0.5), false);
    let (x, y, w, h) = region(&look);
    assert!(close(x, 20.0) && close(y, 60.0) && close(w, 1040.0) && close(h, 1840.0), "half at the midpoint: {:?}", (x, y, w, h));
    look.set(Some(2.0 * fit), (0.5, 0.5), false);
    assert_eq!(region(&look), (0.0, 0.0, 1080.0, 2000.0), "none at its release");
    look.set(Some(3.0 * fit), (0.5, 0.5), false);
    assert_eq!(region(&look), (0.0, 0.0, 1080.0, 2000.0), "none past it");
    // Twin: a mat that never melted would still hold the photo's pan inside its region at release.
    let kept = Framing { mat: Mat { release: 1e9, ..MAT }, ..look.framing() };
    assert!(kept.region(kept.melted(2.0 * fit)).0 > 39.0);
}

#[test]
fn a_band_over_the_foot_leaves_the_mat_s_foot_above_it() {
    let at = matted((4000.0, 5000.0), 700.0).displayed().unwrap();
    assert_eq!(at.stage.bottom, 1300.0);
    assert!(at.stage.bottom - at.photo.bottom >= 200.0 - 1e-6, "{:?}", at.photo);
    assert!(at.photo.top >= 120.0 - 1e-6);
    // Twin: the mat laid on the surface rather than the stage leaves the photo under the band.
    let surface = Framing { stage: Stage::of((1080.0, 2000.0), Bands { bottom: 0.0, ..Bands::default() }), ..matted((4000.0, 5000.0), 700.0).framing() };
    assert!(surface.image(&Viewport::default()).1 + surface.image(&Viewport::default()).3 > 1300.0);
}

#[test]
fn the_engine_lays_the_photo_where_displayed_says() {
    let mut look = matted((6000.0, 4000.0), 300.0);
    let check = |look: &Look| {
        let framing = look.framing();
        let shown = look.displayed().unwrap();
        let over = framing.drawn(&look.viewport, look.canvas);
        let (x, y, w, h) = framing.engine(&look.viewport, over).placement(framing.full, over.size).image;
        let at = over.at;
        let laid = Bounds { left: at.0 + x, top: at.1 + y, right: at.0 + x + w, bottom: at.1 + y + h };
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(
            near(laid.left, shown.photo.left)
                && near(laid.top, shown.photo.top)
                && near(laid.right, shown.photo.right)
                && near(laid.bottom, shown.photo.bottom),
            "{laid:?} {:?}",
            shown.photo
        );
        laid
    };
    let fitted = check(&look);
    look.set(Some(0.4), (0.2, 0.7), false);
    check(&look);
    look.gesture(1.0, (0.0, 0.0), (5000.0, -5000.0));
    check(&look);
    // Twin: the engine's own fitted view ignores the mat and lays the photo wider.
    let framing = look.framing();
    let bare = Viewport::default().placement(framing.full, framing.stage.size).image;
    assert!(bare.2 > fitted.right - fitted.left + 1.0);
}

#[test]
fn a_photo_laid_beside_an_inset_lands_on_the_stage_of_the_surface() {
    let stage = Stage::of((1080.0, 2000.0), Bands { top: 1000.0, ..Bands::default() });
    let (at, size) = (stage.at, stage.size);
    assert_eq!(corners((at.0, at.1, size.0, size.1), (1080.0, 2000.0)), [-1.0, 0.0, 1.0, -1.0]);
    // Twin: laid against the stage instead of the surface, the photo would stretch over the band.
    assert_eq!(corners((at.0, at.1, size.0, size.1), size), [-1.0, -1.0, 1.0, -3.0]);
}

#[test]
fn a_zoomed_photo_is_rendered_under_the_bands_and_a_fitted_one_in_the_stage() {
    let mut look = looking((4000.0, 6000.0), (1080.0, 2000.0), Bands { top: 200.0, bottom: 600.0, ..Bands::default() });
    let rows = |look: &Look, over: Stage| {
        let framing = look.framing();
        let p = framing.engine(&look.viewport, over).placement(framing.full, over.size);
        let top = over.at.1 + p.image.1 + p.visible.1;
        (top, top + p.visible.3)
    };
    let fitted = look.framing().drawn(&look.viewport, look.canvas);
    assert_eq!(fitted, look.stage, "a fitted photo is rendered over the stage alone");
    let (top, bottom) = rows(&look, fitted);
    assert!(top >= 200.0 - 1e-6 && bottom <= 1400.0 + 1e-6, "{top} {bottom}");
    // Twin: the stage's view rendered over the whole surface centres the photo there, past the foot's band.
    let framing = look.framing();
    let astray = framing.engine(&look.viewport, look.stage).placement(framing.full, look.canvas).image;
    assert!(astray.1 + astray.3 > 1400.0 + 1.0, "{astray:?}");
    look.set(Some(0.5), (0.5, 0.5), false);
    let zoomed = look.framing().drawn(&look.viewport, look.canvas);
    assert_eq!(zoomed, Stage { at: (0.0, 0.0), size: (1080.0, 2000.0) });
    let (top, bottom) = rows(&look, zoomed);
    assert!(top <= 1e-6 && bottom >= 2000.0 - 1e-6, "the band rows are covered: {top} {bottom}");
    // Twin: rendered over the stage alone, as fitted, the zoomed photo stops at the bands.
    let (top, bottom) = rows(&look, look.stage);
    assert!(top >= 200.0 - 1e-6 && bottom <= 1400.0 + 1e-6, "{top} {bottom}");
}

#[test]
fn four_bands_leave_the_photo_fitted_whole_in_what_is_left() {
    let bands = Bands { left: 100.0, top: 200.0, right: 50.0, bottom: 600.0 };
    let look = looking((6000.0, 4000.0), (1080.0, 2000.0), bands);
    assert_eq!((look.stage.at, look.stage.size), ((100.0, 200.0), (930.0, 1200.0)));
    let p = look.displayed().unwrap().photo;
    assert!(close(p.left, 100.0) && close(p.right, 1030.0), "{p:?}");
    assert!(p.top > 200.0 && p.bottom < 1400.0 && close(p.top - 200.0, 1400.0 - p.bottom), "{p:?}");
    // Twin: bands wider and taller than the canvas leave a pixel each way.
    assert_eq!(Stage::of((1080.0, 2000.0), Bands { left: 700.0, top: 1500.0, right: 700.0, bottom: 900.0 }).size, (1.0, 1.0));
}

#[test]
fn where_the_photo_lies_is_told_once_each_time_a_band_moves_it() {
    let mut look = looking((6000.0, 4000.0), (1080.0, 2000.0), Bands::default());
    assert!(look.moved().is_some());
    assert_eq!(look.moved(), None, "told once");
    let below = Bands { bottom: 700.0, ..Bands::default() };
    look.stage_on((1080.0, 2000.0), below);
    assert_eq!(look.moved(), look.displayed(), "a band moves the photo");
    // Twin: the same bands again move nothing.
    look.stage_on((1080.0, 2000.0), below);
    assert_eq!(look.moved(), None);
    look.stage_on((1080.0, 2000.0), Bands { left: 120.0, ..below });
    assert!(look.moved().is_some());
}

#[test]
fn a_photo_open_before_any_canvas_has_no_place_until_one_is_laid() {
    let bands = Bands { top: 200.0, bottom: 600.0, ..Bands::default() };
    let mut look = Look::default();
    look.opened(1, Some((6000.0, 4000.0)), Turn::default(), true);
    assert_eq!(look.moved(), None, "no canvas");
    look.stage_on((0.0, 0.0), bands);
    assert_eq!(look.moved(), None, "bands over no canvas");
    // Twin: fitted in that empty stage, the photo is a stamp half past the top left corner.
    let stamp = Displayed::of(&look.viewport, &look.framing(), look.turn).photo;
    assert!(stamp.right - stamp.left < 200.0 && stamp.left < 0.0 && stamp.top < 0.0, "{stamp:?}");
    look.stage_on((1080.0, 2000.0), bands);
    let told = look.moved().expect("its place as the canvas is laid").photo;
    assert!(close(told.right - told.left, 1080.0) && told.top > 200.0, "{told:?}");
}

#[test]
fn the_watcher_is_told_where_the_photo_lies_on_each_band_change() {
    let Some((root, core)) = crate::roll::tests::roll("bands", 1, None) else { return crate::skipped("SKIPPED the bands: no device") };
    struct Told(Arc<Mutex<Vec<Displayed>>>);
    impl Watcher for Told {
        fn landed(&self, _: u32) {}
        fn presented(&self, _: u32, _: u32) {}
        fn displayed(&self, at: Displayed) {
            self.0.lock().unwrap().push(at);
        }
        fn shared(&self) {}
        fn refused(&self, _: String) {}
    }
    let told: Arc<Mutex<Vec<Displayed>>> = Arc::default();
    core.watch(Box::new(Told(told.clone())));
    core.screens.view(|look| look.full = (640.0, 480.0));
    core.stage(1080, 2000);
    let below = Bands { bottom: 600.0, ..Bands::default() };
    core.inset(below, true);
    core.inset(below, true);
    core.inset(Bands { left: 100.0, ..below }, true);
    let told = told.lock().unwrap().clone();
    assert_eq!(told.len(), 3, "the stage, then each band that moved the photo: {told:?}");
    assert_eq!(told.last().copied(), core.displayed());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_photo_opened_is_displayed_at_once_where_its_frame_lays_it() {
    let Some((root, core)) = crate::roll::tests::prepared("seeded") else { return crate::skipped("SKIPPED the seed: no device") };
    core.stage(1080, 2000);
    assert_eq!(core.displayed(), None, "no photo open");
    core.open_photo(1).expect("a prepared photo");
    let seeded = core.displayed().expect("laid from the header before any frame");
    let full = {
        let mut st = core.lock();
        let s = st.settings().clone();
        st.negative().expect("the negative").shown(&s)
    };
    let look = core.screens.look();
    assert_eq!(seeded, Displayed::of(&look.viewport, &Framing { full, ..look.framing() }, look.turn));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_mirror_or_a_half_turn_of_a_square_photo_is_a_new_displayed() {
    let look = looking((4000.0, 4000.0), (1080.0, 2000.0), Bands { bottom: 0.0, ..Bands::default() });
    let plain = Displayed::of(&look.viewport, &look.framing(), Turn::default());
    let mut s = PipelineSettings::default();
    s.geometry.mirrored = true;
    s.geometry.quarter_turns = 6;
    let turned = Displayed::of(&look.viewport, &look.framing(), Turn::of(&s));
    assert_eq!((turned.quarters, turned.mirrored), (2, true));
    assert_ne!(plain, turned);
    // Twin: the bounds alone, which the change test read before, do not move.
    assert_eq!((plain.photo, plain.stage), (turned.photo, turned.stage));
}
