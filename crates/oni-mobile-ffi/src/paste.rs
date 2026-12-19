//! The open photo's look copied and laid on other frames of the roll, one step the store takes back whole.

use crate::{Core, Done, failed};
use oni_settings::PipelineSettings;
use oni_settings::settings::look_settings;

/// The open photo's Colour and Details tabs as a copy holds them, its framing and flat-field left out; the host keeps it
/// sealed and hands it back to `paste_settings`.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct CopiedSettings {
    pub sealed: String,
}

/// `s`'s look on a new photo's settings, every other field at rest.
fn look_of(s: &PipelineSettings) -> PipelineSettings {
    look_settings::copied(s, &PipelineSettings::default())
}

#[uniffi::export]
impl Core {
    /// The open photo's settings as a paste lays them: no crop, turn, mirror or flat-field.
    pub fn copy_settings(&self) -> Done<CopiedSettings> {
        let st = self.lock();
        st.path()?;
        let sealed = oni_settings::document::encode_settings(&look_of(st.settings())).map_err(|e| failed(e.to_string()))?;
        Ok(CopiedSettings { sealed })
    }

    /// `settings` laid on the photos at `indices`, else on every frame of the roll, each keeping its framing and
    /// flat-field, as one step; how many photos it changed.
    pub fn paste_settings(&self, settings: CopiedSettings, indices: Option<Vec<u32>>) -> Done<u32> {
        let donor = oni_settings::migrate::document(settings.sealed.as_bytes()).map_err(|e| failed(e.to_string()))?.document.settings;
        let refused = {
            let mut st = self.lock();
            let targets: Vec<String> = match indices {
                Some(indices) => indices.iter().filter_map(|i| st.photos.get(*i as usize).cloned()).collect(),
                None => st.photos.clone(),
            };
            let count = st.store.paste_look(&targets, look_of(&donor));
            let flushed = st.store.flush();
            st.store.failure.take().or(flushed).map_or(Ok(count as u32), |why| Err(failed(why)))
        };
        self.draw();
        refused
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roll::kept;
    use crate::roll::tests::{opened, roll};

    #[test]
    fn a_paste_lays_the_look_alone_on_the_roll_and_one_undo_takes_it_back() {
        let Some((root, core)) = roll("paste", 3, None) else { return crate::skipped("SKIPPED the paste: no device") };
        let file = |i: usize| root.join("roll").join(format!("P{i}.png"));
        let at = |i: usize| kept(&file(i).to_string_lossy());
        let turned = |quarters: i64, amount: f32| {
            move |s: &PipelineSettings| {
                let mut out = s.clone();
                out.geometry.rotate(quarters, (64.0, 48.0));
                out.flat_field.amount = amount;
                out
            }
        };
        oni_settings::sidecar::update(&file(0), false, turned(2, 0.4)).expect("photo 0 turned");
        oni_settings::sidecar::update(&file(2), false, turned(1, 0.7)).expect("photo 2 turned");
        let (framing, flat) = (at(2).geometry, at(2).flat_field);
        opened(&core, &root);
        core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
        core.flush();
        let open = core.lock().settings().clone();
        let copied = core.copy_settings().expect("a copy");
        let sealed = oni_settings::migrate::document(copied.sealed.as_bytes()).expect("a sealed copy").document.settings;
        let rest = PipelineSettings::default();
        assert_eq!((sealed.geometry, &sealed.flat_field), (rest.geometry, &rest.flat_field), "the copy holds no framing or flat-field");
        // Twin: the open photo's own framing and flat-field stand apart from a rest's, so a copy carrying them is seen.
        assert!(open.geometry != rest.geometry && open.flat_field != rest.flat_field);
        let before = (look_of(&at(1)), look_of(&at(2)));
        // Twin: the photos stand apart before the paste, so a paste that moved nothing fails below.
        assert_ne!(before.0, look_of(&open));
        assert_eq!(core.paste_settings(copied.clone(), Some(vec![1, 2, 9])).expect("a paste"), 2);
        assert_eq!((look_of(&at(1)), look_of(&at(2))), (look_of(&open), look_of(&open)));
        assert_eq!((at(2).geometry, &at(2).flat_field), (framing, &flat), "photo 2 keeps its framing and flat-field");
        assert_ne!(at(2).geometry, open.geometry, "a paste carrying the framing would be seen");
        // Twin: one undo takes both photos back, the open one kept.
        core.undo();
        assert_eq!((look_of(&at(1)), look_of(&at(2))), before);
        assert_eq!(look_of(core.lock().settings()), look_of(&open));
        assert_eq!(core.paste_settings(copied, None).expect("a paste on the roll"), 2, "the open photo already holds it");
        let _ = std::fs::remove_dir_all(&root);
    }
}
