//! The papers a print may be made on: ONI's own tones, the colour and the black and white papers each profiled from its
//! maker's data sheet, and the Frontier SP-3000's print refitted from its measured table. A paper is a choice laid over
//! the pure inversion; a new photo prints on ONI Default.

use crate::stocks::PaperEntry;

crate::stocks::keyed!(
    /// A paper by the key a sidecar stores, its file's (`crate::stocks`). A key no file defines is kept as stored and
    /// prints on no paper until its file is back.
    PaperStock, Paper
);

impl PaperStock {
    /// The tone a new photo prints on: the owner's own curve over the pure inversion.
    pub const ONI_DEFAULT: PaperStock = PaperStock::of("oni-default");

    /// Every paper of the catalogue in use, in the menu's order.
    pub fn all() -> Vec<PaperStock> {
        crate::stocks::current().papers().iter().map(|p| p.paper).collect()
    }

    /// Its file's entry, none where no file defines it.
    pub fn entry(self) -> Option<PaperEntry> {
        crate::stocks::current().paper(self).cloned()
    }

    pub fn is_known(self) -> bool {
        crate::stocks::current().paper(self).is_some()
    }

    /// The paper's trade name, never translated; a key no file defines is named by itself.
    pub fn name(self) -> &'static str {
        self.entry().map_or(self.key(), |e| e.name)
    }

    /// Its maker's name; none for a key no file defines.
    pub fn brand(self) -> &'static str {
        self.entry().map_or("", |e| e.brand)
    }

    /// Its box's SVG beside its file, none where it has none or no file defines it.
    pub fn canister(self) -> Option<&'static str> {
        self.entry().and_then(|e| e.canister)
    }

    /// The finish its file's look rests on: its compression, its black and its white.
    pub fn rests(self) -> Option<Rests> {
        self.entry()?.rests
    }

    /// A machine measured, the Frontier SP-3000, rather than a data sheet's profile.
    pub fn is_machine(self) -> bool {
        self.entry().is_some_and(|e| e.profile.is_none())
    }

    /// A black and white paper, offered on a black and white photo alone; a key no file defines is none.
    pub fn is_silver(self) -> bool {
        self.entry().is_some_and(|e| e.silver)
    }
}

/// The finish a paper rests on as its look bakes it (`scripts/paper-looks.py`): the colour compression its print through
/// its dyes' spectra or on its measured table lays over its look, and the light it lays on the window's black and white.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct Rests {
    pub compression: f32,
    pub black: [f32; 3],
    pub white: [f32; 3],
}

impl Rests {
    /// Black lift and White lift on its own black and white: the luminance its black rises to and its white falls by.
    pub fn lifts(&self) -> (f32, f32) {
        (luminance(self.black), 1.0 - luminance(self.white))
    }
}

/// A light's luminance in Rec. 2020.
pub fn luminance(v: [f32; 3]) -> f32 {
    0.2627 * v[0] + 0.678 * v[1] + 0.0593 * v[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_paper_keeps_its_key_and_an_unknown_one_is_kept_as_stored() {
        for p in PaperStock::all() {
            let back: PaperStock = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
            assert_eq!(back, p);
            assert!(p.is_known() && !p.brand().is_empty());
        }
        let frontier: PaperStock = serde_json::from_str("\"fujifilm-frontier-sp-3000\"").unwrap();
        assert!(frontier.is_machine() && !PaperStock::of("kodak-endura-premier").is_machine());
        // A grade of a black and white paper is a data sheet's, and black and white; a colour paper is not.
        let grade = PaperStock::of("ilford-multigrade-fb-classic-2");
        assert!(grade.is_silver() && !grade.is_machine() && !PaperStock::of("kodak-endura-premier").is_silver());
        // Twin: an unknown key is kept as stored, never read as another, and names itself.
        let unknown: PaperStock = serde_json::from_str("\"oni-standard\"").unwrap();
        assert_eq!((unknown.key(), unknown.is_known(), unknown.name(), unknown.is_machine()), ("oni-standard", false, "oni-standard", false));
        assert_eq!(serde_json::to_string(&unknown).unwrap(), "\"oni-standard\"");
    }
}
