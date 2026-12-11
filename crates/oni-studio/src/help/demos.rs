//! The help cards' demos: one short square loop a block, filmed from the real controls over the real render, played
//! above its note; a demo showing words is filmed once a language.

use gpui::{Image, ImageFormat};
use oni_i18n::Language;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// Each block's demo by its title: its film in English, then in French and Spanish when it shows words.
const FILMS: &[(&str, &[u8], Option<(&[u8], &[u8])>)] = &[
    ("Film Base", include_bytes!("../../resources/demos/film-base.gif"), Some((
        include_bytes!("../../resources/demos/film-base.fr.gif"),
        include_bytes!("../../resources/demos/film-base.es.gif"),
    ))),
    ("Film Type", include_bytes!("../../resources/demos/film-type.gif"), Some((
        include_bytes!("../../resources/demos/film-type.fr.gif"),
        include_bytes!("../../resources/demos/film-type.es.gif"),
    ))),
    ("Scan Profile", include_bytes!("../../resources/demos/source-encoding.gif"), Some((
        include_bytes!("../../resources/demos/source-encoding.fr.gif"),
        include_bytes!("../../resources/demos/source-encoding.es.gif"),
    ))),
    ("Sharpening", include_bytes!("../../resources/demos/sharpening.gif"), None),
    ("Colour", include_bytes!("../../resources/demos/white-balance.gif"), None),
    ("Crop", include_bytes!("../../resources/demos/crop.gif"), None),
    ("Prepared Roll", include_bytes!("../../resources/demos/measured-roll.gif"), None),
    ("Flat-Field", include_bytes!("../../resources/demos/flat-field.gif"), None),
    ("Highlight Detail", include_bytes!("../../resources/demos/density-ceiling.gif"), None),
    ("ICC Profile Correction", include_bytes!("../../resources/demos/paper-correction.gif"), None),
    ("Lighting", include_bytes!("../../resources/demos/lighting.gif"), None),
    ("Effects", include_bytes!("../../resources/demos/effects.gif"), None),
    ("Curves", include_bytes!("../../resources/demos/curves.gif"), None),
    ("Colour Mixer", include_bytes!("../../resources/demos/spectrogram.gif"), None),
    ("Saturation Curve", include_bytes!("../../resources/demos/saturation-curve.gif"), None),
    ("Chroma Denoise", include_bytes!("../../resources/demos/chroma-denoise.gif"), None),
    ("Texture", include_bytes!("../../resources/demos/texture.gif"), None),
    ("Dust & Scratches", include_bytes!("../../resources/demos/dust.gif"), None),
];

/// The film of the block titled `subject` in `language`, none for a block without one.
pub fn film(subject: &str, language: Language) -> Option<&'static [u8]> {
    let (_, english, worded) = FILMS.iter().find(|(s, ..)| *s == subject)?;
    Some(match (worded, language) {
        (Some((french, _)), Language::French) => french,
        (Some((_, spanish)), Language::Spanish) => spanish,
        _ => english,
    })
}

thread_local! {
    /// Each film decoded once, known by its own bytes: a worded demo is one film a language, so a language changed
    /// plays its own.
    static DECODED: RefCell<HashMap<usize, Arc<Image>>> = RefCell::new(HashMap::new());
}

/// The demo of `subject` in the app's language, as the card plays it; the window decodes its frames once.
pub fn clip(subject: &str) -> Option<Arc<Image>> {
    clip_in(subject, oni_i18n::current())
}

fn clip_in(subject: &str, language: Language) -> Option<Arc<Image>> {
    let bytes = film(subject, language)?;
    let made = || Arc::new(Image::from_bytes(ImageFormat::Gif, bytes.to_vec()));
    Some(DECODED.with_borrow_mut(|d| d.entry(bytes.as_ptr() as usize).or_insert_with(made).clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A demo's ceiling, so the demos stay a small part of the app.
    const CEILING: usize = 400 * 1024;

    fn within_ceiling(film: &[u8]) -> bool {
        film.len() <= CEILING
    }

    fn frames(bytes: &[u8]) -> usize {
        let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes));
        decoder.map(|d| image::AnimationDecoder::into_frames(d).filter(Result::is_ok).count()).unwrap_or(0)
    }

    #[test]
    fn each_demo_is_a_looping_film_under_its_ceiling_and_has_a_note() {
        for subject in FILMS.iter().map(|(s, ..)| *s) {
            assert!(crate::help::notes::note_in(subject, Default::default()).is_some(), "{subject}: its card has a note to stand on");
            for language in Language::ALL {
                let bytes = film(subject, language).expect("a demo");
                assert!(within_ceiling(bytes), "{subject} weighs {} KB", bytes.len() / 1024);
                assert!(frames(bytes) > 1, "{subject}: a film of frames");
            }
        }
        // Twin: a block without a demo shows none, a film past the ceiling is caught, and so is a still.
        assert!(film("Lens", Language::English).is_none());
        assert!(!within_ceiling(&vec![0u8; CEILING + 1]));
        assert_eq!(frames(b"GIF89a"), 0);
        assert_ne!(film("Film Base", Language::French), film("Film Base", Language::English), "a worded demo in each language");
    }

    /// A worded demo played in English, then in French, plays the French film; a demo without words is one film in
    /// every language, decoded once.
    #[test]
    fn a_language_changed_plays_its_own_demo() {
        let english = clip_in("Film Base", Language::English).unwrap();
        let french = clip_in("Film Base", Language::French).unwrap();
        assert!(!Arc::ptr_eq(&english, &french), "the French film, not the English one decoded first");
        assert!(Arc::ptr_eq(&english, &clip_in("Film Base", Language::English).unwrap()), "each film decoded once");
        // Twin: a demo without words is one film, shared by every language.
        assert!(Arc::ptr_eq(&clip_in("Crop", Language::English).unwrap(), &clip_in("Crop", Language::Spanish).unwrap()));
    }
}
