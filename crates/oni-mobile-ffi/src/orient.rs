//! The roll turned as one: the open photo's quarter turns and mirror laid on every other frame standing otherwise, one
//! step the store takes back whole.

use crate::roll::kept;
use crate::{Core, Done, failed};
use oni_settings::PipelineSettings;
use std::path::Path;

/// The open photo's quarter turns counter-clockwise, 0 to 3, its mirror, and how many of the roll's other frames, its flat-field
/// left out, stand otherwise.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Orientation {
    pub quarter_turns: i32,
    pub mirrored: bool,
    pub apart: u32,
}

/// How `s` lays its photo: its quarter turns, 0 to 3, and its mirror.
pub(crate) fn turn(s: &PipelineSettings) -> (i64, bool) {
    (s.geometry.quarter_turns.rem_euclid(4), s.geometry.mirrored)
}

/// `s` turned and mirrored as `target`, its crop with it, on a photo whose header is `size` pixels.
fn oriented(s: &PipelineSettings, target: (i64, bool), size: (f64, f64)) -> PipelineSettings {
    let (own, mut out) = (turn(s), s.clone());
    out.geometry.rotate((target.0 - own.0).rem_euclid(4), size);
    if own.1 != target.1 {
        out.geometry.mirror();
    }
    out
}

impl Core {
    /// The open photo's path and orientation, and the roll's other frames, flat-field left out, standing otherwise.
    fn apart(&self) -> Done<((i64, bool), Vec<String>)> {
        let st = self.lock();
        let open = st.path()?;
        let target = turn(st.settings());
        let flat = self.flat_field(&st);
        let others = st.photos.iter().enumerate().filter(|(i, p)| Some(*i) != flat && **p != open).map(|(_, p)| p.clone()).collect::<Vec<_>>();
        drop(st);
        Ok((target, others.into_iter().filter(|p| turn(&kept(p)) != target).collect()))
    }
}

#[uniffi::export]
impl Core {
    /// The open photo's orientation and how many of the roll's frames stand otherwise.
    pub fn orientation(&self) -> Done<Orientation> {
        let ((quarters, mirrored), apart) = self.apart()?;
        Ok(Orientation { quarter_turns: quarters as i32, mirrored, apart: apart.len() as u32 })
    }

    /// The open photo's quarter turns and mirror laid on every frame of the roll standing otherwise, its flat-field left
    /// out, each crop turning with its frame, as one step; how many frames it turned.
    pub fn orient_roll(&self) -> Done<u32> {
        let (target, apart) = self.apart()?;
        let sizes: std::collections::HashMap<String, (f64, f64)> =
            apart.iter().filter_map(|p| oni_decode::full_size(Path::new(p)).map(|(w, h)| (p.clone(), (w as f64, h as f64)))).collect();
        let targets: Vec<String> = apart.into_iter().filter(|p| sizes.contains_key(p)).collect();
        let refused = {
            let mut st = self.lock();
            let laid = move |p: &str, s: &PipelineSettings| sizes.get(p).map_or_else(|| s.clone(), |size| oriented(s, target, *size));
            let count = st.store.lay_orientation(&targets, laid);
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
    use crate::roll::tests::{opened, roll};

    #[test]
    fn a_photo_turned_and_mirrored_says_so_and_its_undo_reads_back() {
        let Some((root, core)) = roll("turned", 1, None) else { return crate::skipped("SKIPPED the turn: no device") };
        opened(&core, &root);
        let turned = core.rotate(1).expect("a turn");
        assert_eq!((turned.quarter_turns, turned.mirrored), (1, false));
        let mirrored = core.mirror().expect("a mirror");
        assert_eq!((mirrored.quarter_turns, mirrored.mirrored), (1, true));
        core.undo();
        let back = core.photo().expect("the photo");
        assert_eq!(back.quarter_turns + u32::from(back.mirrored), 0, "one step took both back");
        // Twin: three quarters the other way read as one.
        let left = core.rotate(-3).expect("a turn");
        assert_eq!(left.quarter_turns, 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_roll_takes_the_open_photo_s_orientation_its_flat_field_left_out_in_one_step() {
        let Some((root, core)) = roll("orient", 4, None) else { return crate::skipped("SKIPPED the orientation: no device") };
        opened(&core, &root);
        let flat = core.lock().photos[3].clone();
        core.set_flat(Some(flat)).expect("a flat-field");
        core.rotate(1).expect("a turn");
        core.mirror().expect("a mirror");
        assert_eq!(core.orientation().expect("an orientation"), Orientation { quarter_turns: 1, mirrored: true, apart: 2 });
        assert_eq!(core.orient_roll().expect("the roll turned"), 2);
        let at = |i: usize| turn(&kept(&root.join("roll").join(format!("P{i}.png")).to_string_lossy()));
        assert_eq!((at(1), at(2)), ((1, true), (1, true)));
        assert_eq!(at(3), (0, false), "the flat-field is left as it is");
        assert_eq!(core.orientation().expect("an orientation").apart, 0);
        // Twin: the undo takes the whole roll back, the open photo kept.
        core.undo();
        assert_eq!((at(1), at(2)), ((0, false), (0, false)));
        assert_eq!(turn(core.lock().settings()), (1, true));
        let _ = std::fs::remove_dir_all(&root);
    }
}
