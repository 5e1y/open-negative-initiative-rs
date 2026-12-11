//! The person's gear: the bodies and the lenses typed anywhere in ONI, kept in the support folder's
//! `collection.json`, the last used first, and offered back where an export's EXIF is filled. A scan's
//! own metadata names the camera that digitised the film, never the one that took it, so only a hand adds.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What a piece of gear is: a camera body or a lens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gear {
    Body,
    Lens,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    #[serde(default)]
    pub bodies: Vec<String>,
    #[serde(default)]
    pub lenses: Vec<String>,
    /// Whether the bodies a hand gave the rolls were taken in, once, so one forgotten never comes back.
    #[serde(default)]
    pub seeded: bool,
    /// The body and the lens every export names where nothing else does, by their Kit name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_lens: Option<String>,
}

impl Collection {
    pub fn file_path(support: &Path) -> PathBuf {
        support.join("collection.json")
    }

    /// Empty while the file was never written or cannot be read: a hand fills it again.
    pub fn load(support: &Path) -> Collection {
        crate::read_json::<Collection>(&Self::file_path(support)).unwrap_or_default()
    }

    pub fn save(&self, support: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(support)?;
        let text = serde_json::to_vec(self).map_err(std::io::Error::other)?;
        crate::replace_readable(&Self::file_path(support), &text)
    }

    pub fn default_of(&self, gear: Gear) -> Option<&str> {
        match gear {
            Gear::Body => self.default_body.as_deref(),
            Gear::Lens => self.default_lens.as_deref(),
        }
    }

    /// `name` made the default of its kind, or none made it on the default named again. Whether it is now.
    pub fn toggle_default(&mut self, gear: Gear, name: &str) -> bool {
        let slot = match gear {
            Gear::Body => &mut self.default_body,
            Gear::Lens => &mut self.default_lens,
        };
        let again = slot.as_deref().is_some_and(|d| d.to_lowercase() == name.trim().to_lowercase());
        *slot = (!again).then(|| name.trim().to_string());
        !again
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_is_one_piece_of_its_kind_and_named_again_is_none() {
        let mut c = Collection::default();
        assert!(c.toggle_default(Gear::Body, "Nikon FM2"));
        assert!(c.toggle_default(Gear::Body, "Leica M6"));
        assert_eq!((c.default_of(Gear::Body), c.default_of(Gear::Lens)), (Some("Leica M6"), None), "one body, the lens apart");
        assert!(!c.toggle_default(Gear::Body, "leica m6"));
        assert_eq!(c.default_of(Gear::Body), None, "the default named again is no default");
        // Twin: a lens named like the body becomes the lens's default, the body's untouched.
        c.toggle_default(Gear::Body, "Leica M6");
        assert!(c.toggle_default(Gear::Lens, "Leica M6"));
        assert_eq!(c.default_of(Gear::Body), Some("Leica M6"));
    }

    #[test]
    fn the_collection_reads_back_as_written_and_an_absent_file_is_empty() {
        let support = std::env::temp_dir().join(format!("oni-collection-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&support);
        assert_eq!(Collection::load(&support), Collection::default(), "no file, nothing kept");
        let mut c = Collection::default();
        c.bodies.push("Leica M6".into());
        c.lenses.push("Summicron 50".into());
        c.toggle_default(Gear::Lens, "Summicron 50");
        c.save(&support).unwrap();
        assert_eq!(Collection::load(&support), c);
        // Twin: a file another build wrote without lenses still reads, its bodies kept.
        std::fs::write(Collection::file_path(&support), br#"{"bodies":["Nikon F3"]}"#).unwrap();
        assert_eq!(Collection::load(&support).bodies, ["Nikon F3"]);
        assert!(Collection::load(&support).lenses.is_empty());
        let _ = std::fs::remove_dir_all(&support);
    }
}
