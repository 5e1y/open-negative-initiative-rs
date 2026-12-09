//! The language the app speaks: the Settings' choice, else the system's.

use crate::preferences::{self, Preferences};
use oni_i18n::Language;

/// The language kept in the preferences, none to follow the system.
pub fn chosen(preferences: &Preferences) -> Option<Language> {
    preferences.string(preferences::LANGUAGE).and_then(Language::from_key)
}

/// `language`, else the system's; `ONI_LANGUAGE` stands in for the system's, so the checks read
/// English on any machine.
pub fn resolved(language: Option<Language>) -> Language {
    let fallback = || std::env::var("ONI_LANGUAGE").ok().and_then(|k| Language::from_key(&k)).unwrap_or_else(Language::system);
    language.unwrap_or_else(fallback)
}
