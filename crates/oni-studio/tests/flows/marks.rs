//! A tile's marks for a file ONI cannot read: its format on a red seal, said under the hand anywhere on the tile.

use crate::common::{self, Root};

#[test]
fn a_file_no_reader_takes_wears_its_format_s_seal() {
    let root = Root::new("marks-unsupported");
    common::roll(&root, &["A.tif"]);
    std::fs::write(root.scans().join("D.avif"), b"no image held here").unwrap();
    let steps = [
        "wait 2500", "state listed", "hover tile-0 0.9 0.88", "wait 1500", "state plain", "hover tile-1 0.9 0.88", "wait 1500", "state sealed",
        "hover card 0.5 0.99", "wait 300", "hover tile-1 0.3 0.3", "wait 1500", "state picture",
    ];
    common::run(&root, &steps, &[]);

    let listed = root.state("listed");
    assert_eq!(listed["shown_photos"], serde_json::json!(["A.tif", "D.avif"]), "{listed}\n{}", root.said());
    assert_eq!(root.state("sealed")["tip"], "Format not supported (AVIF)", "the seal says the format no reader takes\n{}", root.said());
    assert_eq!(root.state("picture")["tip"], "Format not supported (AVIF)", "and so does the tile wherever the hand rests on it");
    // Twin: a photo ONI reads wears no such seal, so the hand at the same place raises no tip.
    assert!(root.state("plain")["tip"].is_null(), "{}", root.state("plain")["tip"]);
}
