//! Every automatic knob of LibRaw is pinned in `csrc/pinned.c`, so no frame decodes by its own content.

const PINNED: &str = include_str!("../csrc/pinned.c");

/// The knobs that would let LibRaw decide from the frame, each with the value that stops it.
const KNOBS: [&str; 7] = [
    "p->use_camera_wb = 0;",
    "p->use_auto_wb = 0;",
    "p->no_auto_bright = 1;",
    "p->adjust_maximum_thr = 0.0f;",
    "p->med_passes = 0;",
    "p->fbdd_noiserd = 0;",
    "lr->rawparams.options = LIBRAW_RAWOPTIONS_CONVERTFLOAT_TO_INT;",
];

fn unpinned(source: &str) -> Vec<&'static str> {
    KNOBS.iter().copied().filter(|k| !source.contains(k)).collect()
}

#[test]
fn no_automatic_knob_is_left_to_libraw() {
    assert_eq!(unpinned(PINNED), Vec::<&str>::new());
    // Twin: a copy that drops the white-level pin is caught.
    let loose = PINNED.replace("p->adjust_maximum_thr = 0.0f;", "");
    assert_eq!(unpinned(&loose), vec!["p->adjust_maximum_thr = 0.0f;"]);
}

/// The handles LibRaw makes past the one helper that pins their raw options.
fn unpinned_handles(source: &str) -> usize {
    source.matches("libraw_init(0)").count() - 1
}

#[test]
fn every_handle_takes_the_pinned_raw_options() {
    assert_eq!(unpinned_handles(PINNED), 0);
    // Twin: a handle made beside the helper is caught.
    let beside = PINNED.replacen("libraw_data_t *lr = oni_init();", "libraw_data_t *lr = libraw_init(0);", 1);
    assert_eq!(unpinned_handles(&beside), 1);
}
