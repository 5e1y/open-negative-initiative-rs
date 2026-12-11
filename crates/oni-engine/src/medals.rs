//! The medal as the tree writes it and as the podium places it.

use oni_i18n::tr;
use oni_settings::Medal;

/// The medal as the tree's caption writes it.
pub fn medal(label: Medal) -> String {
    match label {
        Medal::None => String::new(),
        Medal::Bronze => tr("Bronze").into(),
        Medal::Silver => tr("Silver").into(),
        Medal::Gold => tr("Gold").into(),
    }
}
