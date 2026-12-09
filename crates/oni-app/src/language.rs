//! The language the app speaks: the Settings' choice, else the system's, set on the interface's
//! bundled catalogues and on the Rust side's words together.

pub use oni_engine::language::{chosen, resolved};
use oni_i18n::Language;

/// Speaks `language`, or the system's for none, from the next text drawn; after the window exists,
/// as Slint selects its catalogue on a live component.
pub fn speak(language: Option<Language>) {
    let language = resolved(language);
    oni_i18n::set(language);
    let _ = slint::select_bundled_translation(language.code());
}

