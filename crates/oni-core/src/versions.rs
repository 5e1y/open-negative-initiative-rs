//! A photo's versions as their keys show them: the letters a key reads, the name a new one takes, and whether the photo
//! stands on one.

use crate::parameters::version_on;
use oni_i18n::tr;
use oni_settings::{PipelineSettings, Version};

/// A version's key: its name's first letter and the number it ends on, "V2" for "Version 2", else its first three letters.
pub fn letters(name: &str) -> String {
    let number: String = name.chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    match name.chars().next() {
        Some(first) if !number.is_empty() && number.len() < name.len() => format!("{first}{number}"),
        _ => name.chars().take(3).collect(),
    }
}

/// The first "Version n" no version of the photo is named.
pub fn next_name(versions: &[Version]) -> String {
    (1..).map(|n: usize| tr!("Version {n}", n = n)).find(|name| versions.iter().all(|v| &v.name != name)).unwrap_or_default()
}

/// Where the photo stands on `kept`, a version's state or a step's: laying it would move nothing.
pub fn stands_on(kept: &PipelineSettings, settings: &PipelineSettings) -> bool {
    &version_on(kept, settings) == settings
}

#[cfg(test)]
mod tests {
    use super::letters;

    #[test]
    fn a_version_reads_its_initial_and_number_else_its_first_three_letters() {
        assert_eq!((letters("Version 2"), letters("Version 12"), letters("Warm")), ("V2".into(), "V12".into(), "War".into()));
        // Twin: a name that is a number alone keeps its first three digits.
        assert_eq!(letters("2024"), "202");
    }
}
