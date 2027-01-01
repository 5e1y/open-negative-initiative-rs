//! Auto White Point's aim on every paper the app ships: the shares it takes as printed are the ones the papers print.

use oni_measure::lighting::{PAPER_WHITE, PRINTED_WHITE};
use oni_pipeline::paper::printed_share;
use oni_settings::PaperStock;

/// ONI 1.6's own prints, kept for its rolls, whose contrast is another.
const FORMER: [&str; 5] = ["oni-16", "frontier-16", "oni-16-scanner", "oni-highlights", "oni-shadows"];

#[test]
fn every_paper_prints_its_white_where_the_aim_takes_it() {
    let mut seen = 0;
    for paper in PaperStock::all().into_iter().filter(|p| !FORMER.contains(&p.key())) {
        let Some(white) = printed_share(paper, PAPER_WHITE) else { continue };
        assert!((white - PRINTED_WHITE).abs() < 0.025, "{}: {white}", paper.key());
        // Twin: the screen's white lies far from the paper's.
        assert!(printed_share(paper, 0.999).unwrap() - PRINTED_WHITE > 0.1, "{}", paper.key());
        seen += 1;
    }
    assert!(seen >= 8);
    let default = printed_share(PaperStock::ONI_DEFAULT, PAPER_WHITE).unwrap();
    assert!((default - PRINTED_WHITE).abs() < 1e-3, "ONI Default's own: {default}");
}
