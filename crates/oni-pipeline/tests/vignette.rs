//! The vignette's reach and shape: the share of its corner's Exposure each place of the frame takes.

use oni_pipeline::conversion;
use oni_settings::blocks::Vignette;
use oni_settings::{ConversionMode, PipelineSettings};

/// What the vignette `v` adds to Exposure at `at` of a 600 by 400 frame, as a share of its corner's.
fn vignette_share(v: Vignette, at: [f32; 2]) -> f32 {
    let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
    s.vignette = v;
    let n = conversion::stage47(&s).negative.expect("a vignette lays on the negative").on_extent([0.0; 2], [600.0, 400.0]);
    n.at(at).odds / n.corners.odds
}

#[test]
fn the_vignette_comes_in_as_far_as_its_reach_on_an_oval_or_a_circle() {
    let [side, top, corner, centre] = [[600.0, 200.0], [300.0, 0.0], [600.0, 400.0], [300.0, 200.0]];
    // The same distance from the centre as the top's middle, along the length.
    let along = [500.0, 200.0];
    for reach in [0.2, Vignette::REACH_REST, 1.0] {
        let v = |circular| Vignette { stops: -2.0, reach, circular };
        for circular in [false, true] {
            let share = |at| vignette_share(v(circular), at);
            assert!((share(corner) - 1.0).abs() < 1e-5 && share(centre) == 0.0, "reach {reach}, circular {circular}: whole at the corner, none at the centre");
            // Just inside the reach nothing is laid, just past it something is.
            let out = |t: f32| [300.0 + 300.0 * t, 200.0 + 200.0 * t];
            assert_eq!(share(out((1.0 - reach) * 0.98)), 0.0, "reach {reach}, circular {circular}");
            assert!(share(out((1.0 - reach) * 1.02 + 0.02)) > 0.0, "reach {reach}, circular {circular}");
        }
        let (oval, circle) = (|at| vignette_share(v(false), at), |at| vignette_share(v(true), at));
        assert!((oval(side) - oval(top)).abs() < 1e-5, "reach {reach}: the oval meets both sides alike");
        assert!((circle(along) - circle(top)).abs() < 1e-5, "reach {reach}: the circle reads the distance alone");
        // Twins: a circle lays less on the near side than on the far one, and an oval does not read the distance alone.
        if reach > 0.5 {
            assert!(circle(side) > circle(top) + 0.1 && oval(top) > oval(along) + 0.05, "reach {reach}");
        }
    }
    // The rest draws what a vignette drew before it had a reach: none inside 0.3 of the half-diagonal.
    assert_eq!(1.0 - Vignette::REACH_REST, 0.3);
}
