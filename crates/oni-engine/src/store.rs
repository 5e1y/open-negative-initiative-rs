//! A block's reset: its sliders at the rest of the frame's own mode, decode and the automatic modes.

use crate::fields::{Block, Field};
use oni_settings::PipelineSettings;

/// The settings with the block's sliders at the rest of the frame's own mode, decode and measure.
pub fn rested(settings: &PipelineSettings, block: Block) -> PipelineSettings {
    rested_under(settings, block, oni_core::auto::Modes::current())
}

/// `rested` with Settings' automatic modes `modes`: a block's reset lays what they found, as the photo's Reset does.
pub fn rested_under(settings: &PipelineSettings, block: Block, modes: oni_core::auto::Modes) -> PipelineSettings {
    let mut next = settings.clone();
    if block == Block::FlatField {
        next.flat_field = Default::default();
        return next;
    }
    for f in block.fields().iter().filter(|f| f.shown_in(settings)) {
        next = f.knob().set(&next, f.base_under(settings, modes));
    }
    let found = oni_core::auto::Found::kept(settings, modes);
    if let Some(white) = found.white.filter(|_| block.fields().contains(&Field::WhitePoint)) {
        next = oni_core::auto::whitened(&next, white);
    }
    // The colour's rest is its automatic balance's, its filters laid whole so its choice shows again.
    match found.balance.filter(|_| block == Block::Color) {
        Some((outcome, auto)) => oni_core::balance::pressed(&outcome, &next, auto),
        None => next,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;

    /// A double click centres White point, Temperature and Tint whatever the automatic modes laid; twin, the photo's
    /// Reset and a block's reset lay the modes' Warm balance and White point again.
    #[test]
    fn a_double_click_centres_the_white_point_temperature_and_tint_and_a_reset_lays_the_modes() {
        use oni_core::auto::{Found, Modes};
        let modes = Modes { white: true, balance: Some(oni_core::balance::Auto::Warm) };
        let rest = PipelineSettings::rest(ConversionMode::Negative, true);
        let found = Found { balance: Some((oni_core::balance::Outcome { reference: None, filters: [0.3, 0.0, -0.3] }, oni_core::balance::Auto::Warm)), white: Some(0.07) };
        let prepared = found.laid(&rest);
        let fields = [Field::WhitePoint, Field::Temperature, Field::Tint];
        assert!(fields.iter().any(|f| f.knob().get(&prepared) != 0.0), "the modes moved them off centre");
        for f in fields {
            assert_eq!(f.base_under(&prepared, modes), 0.0, "{f:?} rests at its centre");
            assert_eq!(f.knob().get(&f.knob().set(&prepared, f.base_under(&prepared, modes))), 0.0, "{f:?} double-clicked lands on 0");
        }
        let reset = oni_core::auto::rested(&prepared, modes);
        assert_eq!((reset.print.white_point, reset.auto_balance_mode()), (0.07, Some(oni_core::balance::Auto::Warm)), "twin: Reset lays the modes");
        assert_eq!(reset.print.filters(), prepared.print.filters());
        let colour = rested_under(&prepared, Block::Color, modes);
        assert_eq!(colour.print.filters(), prepared.print.filters(), "twin: the colour block's reset lays Warm again");
        let white = Block::ALL.into_iter().find(|b| b.fields().contains(&Field::WhitePoint)).expect("White point's block");
        assert_eq!(rested_under(&prepared, white, modes).print.white_point, 0.07, "twin: its block's reset the White point found");
    }

}
