//! The roll draft a sidecar of format 21 and under keeps in each frame, gathered into its folder's
//! drafts: one a roll id, its shared fields from the first frame carrying it.

use crate::cg::Rect;
use crate::frame::{FlatField, PassOrder};
use crate::id::Id;
use crate::modes::ConversionMode;
use crate::prepare::{self, Draft, Mark};
use crate::sidecar::Error;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A roll being prepared, as format 21 and under wrote it with each of its frames.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollDraft {
    pub id: Id,
    pub step: String,
    pub film: ConversionMode,
    pub capture: String,
    #[serde(rename = "passOrder", skip_serializing_if = "Option::is_none", default)]
    pub pass_order: Option<PassOrder>,
    #[serde(rename = "passOffset", skip_serializing_if = "Option::is_none", default)]
    pub pass_offset: Option<usize>,
    #[serde(rename = "flatField", skip_serializing_if = "Option::is_none", default)]
    pub flat_field: Option<FlatField>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub window: Option<Rect>,
    pub ticked: bool,
}

/// The draft `name`'s sidecar kept, laid in its folder's file; a frame that file lists already keeps
/// the folder's word.
pub(crate) fn kept_in(folder: &Path, name: &str, stored: &RollDraft) -> Result<(), Error> {
    match placed(name, stored) {
        Some(draft) => prepare::adopt(folder, draft),
        None => Ok(()),
    }
}

/// The draft `original`'s sidecar `bytes` of an earlier format carry, laid in its folder's file; a
/// newer build's file keeps its own word.
pub(crate) fn kept_from(original: &Path, bytes: &[u8]) -> Result<(), Error> {
    let (Some(folder), Some(name), Some(stored)) = (original.parent(), original.file_name().and_then(|n| n.to_str()), carried(bytes)) else { return Ok(()) };
    match kept_in(folder, name, &stored) {
        Err(Error::Newer) => Ok(()),
        other => other,
    }
}

/// The draft `name`'s sidecar keeps, as its folder holds it now.
fn placed(name: &str, stored: &RollDraft) -> Option<Draft> {
    gathered([(name, stored)]).pop()
}

/// The roll draft a sidecar of format 21 and under carries.
fn carried(bytes: &[u8]) -> Option<RollDraft> {
    #[derive(Deserialize)]
    struct Carried {
        #[serde(rename = "rollDraft")]
        roll_draft: RollDraft,
    }
    serde_json::from_slice::<Carried>(bytes).ok().map(|c| c.roll_draft)
}

/// `folder`'s drafts with those its sidecars of an earlier format still keep for `names`, read and
/// never written: a roll whose frames are not brought yet resumes all the same.
pub fn found(folder: &Path, names: &[String]) -> Vec<Draft> {
    let mut drafts = prepare::read(folder);
    for name in names {
        let Ok(bytes) = std::fs::read(crate::sidecar::url_for(&folder.join(name))) else { continue };
        if !matches!(super::standing(&bytes), super::Standing::Older(_)) {
            continue;
        }
        if let Some(draft) = carried(&bytes).and_then(|d| placed(name, &d)) {
            prepare::laid(&mut drafts, draft);
        }
    }
    drafts
}

/// The drafts `frames` (each a file name and its stored draft) leave their folder, in the order their ids are met.
pub fn gathered<'a>(frames: impl IntoIterator<Item = (&'a str, &'a RollDraft)>) -> Vec<Draft> {
    let mut drafts: Vec<Draft> = Vec::new();
    for (name, d) in frames {
        let mark = Mark { ticked: d.ticked };
        if let Some(draft) = drafts.iter_mut().find(|g| g.id == d.id) {
            draft.frames.insert(name.to_string(), mark);
            continue;
        }
        drafts.push(Draft {
            id: d.id,
            step: d.step.clone(),
            film: d.film,
            stock: None,
            capture: d.capture.clone(),
            pass_order: d.pass_order,
            pass_offset: d.pass_offset,
            flat_field: d.flat_field.clone(),
            window: d.window.map(super::window_on_edge::widened),
            frames: [(name.to_string(), mark)].into(),
        });
    }
    drafts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(id: Id, ticked: bool) -> RollDraft {
        RollDraft { id, step: "flags".into(), film: ConversionMode::Negative, capture: "camera".into(), pass_order: None, pass_offset: None, flat_field: None, window: None, ticked }
    }

    #[test]
    fn each_id_keeps_its_own_frames() {
        let (roll, stray) = (Id::new(), Id::new());
        let frames = [("A.NEF", stored(stray, true)), ("B.NEF", stored(roll, true)), ("C.NEF", stored(roll, false))];
        let drafts = gathered(frames.iter().map(|(n, d)| (*n, d)));
        let ids: Vec<Id> = drafts.iter().map(|d| d.id).collect();
        assert_eq!(ids, [stray, roll], "each id its draft, none lost");
        let marks: Vec<(&str, Mark)> = drafts[1].frames.iter().map(|(n, m)| (n.as_str(), *m)).collect();
        assert_eq!(marks, [("B.NEF", Mark { ticked: true }), ("C.NEF", Mark { ticked: false })]);
        // Twin: no frame, no draft.
        assert!(gathered(std::iter::empty()).is_empty());
    }

    /// `name` in `folder` with a sidecar of format 19 carrying `draft`.
    fn frame(folder: &Path, name: &str, draft: &RollDraft) {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join(name), b"").unwrap();
        let old = serde_json::json!({ "version": 19, "settings": { "mode": "negative" }, "rollDraft": draft });
        std::fs::write(crate::sidecar::url_for(&folder.join(name)), serde_json::to_vec(&old).unwrap()).unwrap();
    }

    #[test]
    fn a_frame_not_brought_yet_resumes_its_roll_from_its_sidecar_unwritten() {
        let dir = std::env::temp_dir().join(format!("oni-draft-found-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let roll = Id::new();
        let draft = stored(roll, true);
        frame(&dir, "A.NEF", &draft);
        let before = std::fs::read(crate::sidecar::url_for(&dir.join("A.NEF"))).unwrap();
        let found = found(&dir, &["A.NEF".to_string()]);
        assert_eq!(found.iter().map(|d| (d.id, d.frames.len())).collect::<Vec<_>>(), [(roll, 1)]);
        assert_eq!(std::fs::read(crate::sidecar::url_for(&dir.join("A.NEF"))).unwrap(), before, "nothing written");
        assert!(!prepare::path(&dir).exists());
        // Twin: the folder's file alone knows nothing of it yet.
        assert!(prepare::read(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

