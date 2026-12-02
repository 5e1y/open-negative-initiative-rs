//! Compare's before: the bar's reset frame with its dust and scratches bare, so the after shows what each repair healed.

use crate::parameters::reset_blank;
use oni_settings::PipelineSettings;

pub fn reference(live: &PipelineSettings) -> PipelineSettings {
    PipelineSettings { corrections: Vec::new(), scratches: Vec::new(), ..reset_blank(live) }
}
