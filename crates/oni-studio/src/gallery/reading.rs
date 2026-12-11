//! A folder read off the interface thread, one roll at a time: its photos, its band among rolls, and what each
//! photo's sidecar marks. The gallery shows the folder as its first roll lands, the others joining as they are read.

use crate::gallery::bands::{Band, Bands};
use crate::studio::Studio;
use futures::StreamExt;
use gpui::Context;
use oni_library::presence::Presence;
use oni_settings::Medal;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

/// What the photos' sidecars mark: those waiting on a Prepare by index, each one's medal, the ONI Trash's, their gear,
/// an RGB frame's seal, an original out of reach, and the JPEG a RAW is paired with by its extension (`+JPG`).
#[derive(Default)]
pub struct Marks {
    pub unprepared: BTreeSet<usize>,
    pub medals: HashMap<String, Medal>,
    pub trashed: BTreeSet<String>,
    pub gear: HashMap<String, oni_library::Entry>,
    pub seals: HashMap<String, Seal>,
    pub away: HashMap<String, Presence>,
    pub companions: HashMap<String, String>,
}

impl Marks {
    /// `paths`' marks, read off their sidecars and their folders.
    pub fn of(paths: &[String]) -> Marks {
        let mut marks = crate::gallery::medals::marked(paths);
        marks.unprepared = crate::prepare::unprepared(paths);
        marks.companions = companions(paths);
        marks
    }
}

/// An RGB frame's seal: its three passes beside it, or the first gone by channel (0 red) and name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seal {
    Rgb,
    Gone(usize, String),
}

impl Seal {
    /// The seal of a lead in `folder` naming `passes`. Reads the disk.
    pub fn of(folder: &str, passes: &oni_settings::frame::RgbPasses) -> Seal {
        let names = [&passes.red, &passes.green, &passes.blue];
        let gone = names.iter().position(|n| !Path::new(folder).join(n).exists());
        gone.map_or(Seal::Rgb, |c| Seal::Gone(c, names[c].clone()))
    }
}

/// Each RAW of `paths` whose folder holds a JPEG of its name standing behind it, not shown as a photo of its own, by that
/// JPEG's extension in capitals after a plus.
pub fn companions(paths: &[String]) -> HashMap<String, String> {
    let shown: std::collections::HashSet<&Path> = paths.iter().map(Path::new).collect();
    let stem = |p: &Path| p.with_extension("").to_string_lossy().to_lowercase();
    let kind = |p: &Path, kinds: &[&str]| p.extension().is_some_and(|e| kinds.iter().any(|k| e.eq_ignore_ascii_case(k)));
    let mut jpegs: HashMap<String, String> = HashMap::new();
    let folders: BTreeSet<&Path> = paths.iter().filter_map(|p| Path::new(p).parent()).collect();
    for folder in folders {
        for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let p = e.path();
            if kind(&p, &["jpg", "jpeg"]) && !shown.contains(p.as_path()) {
                let ext = p.extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
                jpegs.insert(stem(&p), format!("+{ext}"));
            }
        }
    }
    let raws = paths.iter().filter(|p| kind(Path::new(p), oni_library::library::RAW_EXTENSIONS));
    raws.filter_map(|p| Some((p.clone(), jpegs.get(&stem(Path::new(p)))?.clone()))).collect()
}

/// What a folder's read sends: a roll's photos and marks under the folder of rolls with the rolls looked at of all, what
/// the library kept of a folder out of reach, or why a folder there shows no photo.
pub enum Landing {
    Roll { root: String, photos: Vec<String>, band: Option<Band>, marks: Marks, read: (usize, usize) },
    Unreached(crate::gallery::reach::Unreached),
    Unshown(String),
}

/// `folder` read and sent a roll at a time while `send` takes it; a folder holding no photo sends why it shows none.
pub fn read(folder: &Path, mut send: impl FnMut(Landing) -> bool) {
    let mut any = false;
    crate::gallery::bands::each_roll(folder, |root, photos, band, read| {
        any = true;
        let marks = Marks::of(&photos);
        send(Landing::Roll { root: root.to_string(), photos, band, marks, read })
    });
    if !any {
        send(crate::gallery::reach::unshown(folder, &oni_library::navigator::Computer::system()));
    }
}

/// What a folder read again keeps: the photo shown and the selection, by path.
pub struct Kept {
    pub shown: String,
    pub selected: BTreeSet<String>,
}

impl Studio {
    /// `folder` read off this thread and laid in the gallery in place of the one shown as its first roll lands; refused
    /// while a Prepare or an export runs.
    pub fn open_folder(&mut self, folder: &Path, cx: &mut Context<Self>) {
        if self.prepare.progress.is_some() || self.export.running.is_some() {
            return;
        }
        self.read_folder(folder, None, cx);
    }

    /// The folder read under way left unlaid, as the gallery now lists photos another gesture laid.
    pub fn leave_read(&mut self) {
        self.gallery.reading += 1;
    }

    /// `folder` read off this thread, a newer read or `leave_read` ending it; with `kept`, the folder shown read again and
    /// laid at once as it ends, the view and the open photo kept.
    pub fn read_folder(&mut self, folder: &Path, kept: Option<Kept>, cx: &mut Context<Self>) {
        self.leave_read();
        let (asked, generation) = (folder.to_path_buf(), self.gallery.reading);
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        let reading = asked.clone();
        let spawned = std::thread::Builder::new().name("folder".into()).spawn(move || read(&reading, |l| tx.unbounded_send(l).is_ok()));
        if let Err(e) = spawned {
            eprintln!("oni-studio: no thread to read a folder: {e}");
            return;
        }
        self.loading.reading = Some(crate::app::load_bar::Read { generation, began: std::time::Instant::now(), rolls: (0, 0) });
        cx.spawn(async move |this, cx| {
            let (mut first, mut held, mut whole) = (true, Vec::new(), true);
            while let Some(landing) = rx.next().await {
                if let Landing::Roll { read, .. } = landing {
                    let _ = this.update(cx, |this, cx| this.rolls_read(generation, Some(read), cx));
                }
                if kept.is_some() && matches!(landing, Landing::Roll { .. }) {
                    held.push(landing);
                    continue;
                }
                whole = this.update(cx, |this, cx| this.land(&asked, generation, landing, first, cx)).unwrap_or(false);
                if !whole {
                    break;
                }
                first = false;
            }
            let _ = this.update(cx, |this, cx| {
                this.rolls_read(generation, None, cx);
                match kept {
                    _ if this.gallery.reading != generation || !whole => {}
                    Some(kept) => this.read_again(held, kept, cx),
                    None if !first => this.folder_read(cx),
                    None => {}
                }
            });
        })
        .detach();
    }

    /// Read `generation`'s rolls looked at so far of all, which the load bar counts, none once it ended; a read a newer
    /// one left counts nothing.
    fn rolls_read(&mut self, generation: u64, read: Option<(usize, usize)>, cx: &mut Context<Self>) {
        let Some(r) = self.loading.reading.as_mut().filter(|r| r.generation == generation) else { return };
        match read {
            Some(rolls) => r.rolls = rolls,
            None => self.loading.reading = None,
        }
        cx.notify();
    }

    /// A landing of read `generation`: the first lays the folder in place of the one shown, each roll joins it; whether
    /// the read goes on, which a newer read or a folder out of reach ends.
    fn land(&mut self, folder: &Path, generation: u64, landing: Landing, first: bool, cx: &mut Context<Self>) -> bool {
        if self.gallery.reading != generation {
            return false;
        }
        match landing {
            Landing::Unreached(kept) => {
                self.unreached_landed(folder, kept, cx);
                cx.notify();
                return false;
            }
            Landing::Unshown(said) => {
                self.notice.set(Some(said));
                cx.notify();
                return false;
            }
            Landing::Roll { root, photos, band, marks, .. } => {
                if first {
                    // A launch opens the folder that last showed photos, never one out of reach.
                    let _ = oni_engine::preferences::Preferences::load(&self.support).set(oni_engine::preferences::OPENED_FOLDER, folder.to_string_lossy().into());
                    self.lay_folder(band.is_some().then_some(root), cx);
                }
                self.join_roll_read(photos, band, marks);
                crate::scripting::records::rec("landed", self.paths.len() as u64);
            }
        }
        cx.notify();
        true
    }

    /// The gallery emptied for a folder, the open photo's edits written first, `rolls` its folder of rolls when it is one.
    pub(super) fn lay_folder(&mut self, rolls: Option<String>, cx: &mut Context<Self>) {
        self.back(cx);
        self.flush(cx);
        self.store.close();
        self.store.forget_measured();
        self.drop_tiles(cx);
        self.gallery.drawer.forget();
        self.gallery.viewed.clear();
        self.gallery.sides.bands = rolls.map(|folder| Bands { folder, rolls: Vec::new() });
        (self.projects.showing, self.gallery.unreached) = (None, None);
        (self.index, self.selected, self.gallery.filter) = (0, BTreeSet::from([0]), Default::default());
        self.prepare.clear();
        self.roll = None;
        self.marks_emptied();
        self.gallery.scroll = 0.0;
    }

    /// The photos listed, their marks and the ONI Trash's view emptied, for the rolls of a read to join.
    fn marks_emptied(&mut self) {
        self.paths = Vec::new();
        (self.prepare.unprepared, self.prepare.marks_read, self.gallery.trash_open) = (Default::default(), false, false);
        (self.gallery.medals, self.gallery.trashed, self.gallery.gear) = Default::default();
        (self.gallery.seals, self.gallery.away, self.gallery.companions) = Default::default();
    }

    /// A roll read joins the gallery after those landed, its tiles asked.
    fn join_roll_read(&mut self, photos: Vec<String>, band: Option<Band>, marks: Marks) {
        let at = self.paths.len();
        photos.iter().for_each(|p| self.gallery.drawer.ask(p));
        self.paths.extend(photos);
        if let (Some(band), Some(bands)) = (band, self.gallery.sides.bands.as_mut()) {
            bands.rolls.push(band);
        }
        self.store.set_archive_paths(self.paths.clone());
        self.prepare.unprepared.extend(marks.unprepared.into_iter().map(|i| i + at));
        self.prepare.marks_read = true;
        self.gallery.medals.extend(marks.medals);
        self.gallery.trashed.extend(marks.trashed);
        self.gallery.gear.extend(marks.gear);
        self.gallery.seals.extend(marks.seals);
        self.gallery.away.extend(marks.away);
        self.gallery.companions.extend(marks.companions);
        self.info_stale();
        self.keep_on_shown();
    }

    /// The folder shown read again, its rolls `held` laid at once in place of its photos, the open photo, the scroll, the
    /// Prepare's choices and what `kept` names left as they were.
    fn read_again(&mut self, held: Vec<Landing>, kept: Kept, cx: &mut Context<Self>) {
        let Some(Landing::Roll { root, band, .. }) = held.first() else { return };
        self.gallery.sides.bands = band.is_some().then(|| Bands { folder: root.clone(), rolls: Vec::new() });
        self.marks_emptied();
        for landing in held {
            if let Landing::Roll { photos, band, marks, .. } = landing {
                self.join_roll_read(photos, band, marks);
            }
        }
        let at: HashMap<&str, usize> = self.paths.iter().enumerate().map(|(i, p)| (p.as_str(), i)).collect();
        self.index = at.get(kept.shown.as_str()).copied().unwrap_or(0);
        self.selected = kept.selected.iter().filter_map(|p| at.get(p.as_str()).copied()).chain([self.index]).collect();
        for gone in self.gallery.tiles.retain(|p| at.contains_key(p.as_str())) {
            cx.drop_image(gone, None);
        }
        self.ask_tree_tiles();
        self.index_shown(cx);
        cx.notify();
    }

    /// The folder's read ended: its draft resumed, the library told of its photos, its High Efficiency NEFs offered.
    fn folder_read(&mut self, cx: &mut Context<Self>) {
        if self.gallery.sides.bands.is_none() {
            self.resume_draft(cx);
        }
        if !self.prepare.unprepared.is_empty() {
            let folder = self.shown_folder();
            if let Some(nav) = self.gallery.sides.nav.as_mut() {
                nav.model.list(&folder, true);
            }
        }
        self.ask_tree_tiles();
        self.index_shown(cx);
        self.dng_folder_read(cx);
        cx.notify();
    }

    /// The marks of the photos shown read again off this thread and laid unless the photos changed meanwhile; `draft`, at
    /// a launch, the folder's draft resumed on them.
    pub fn read_marks(&mut self, draft: bool, cx: &mut Context<Self>) {
        let paths = self.paths.clone();
        let read = cx.background_executor().spawn(async move {
            let marks = Marks::of(&paths);
            (paths, marks)
        });
        cx.spawn(async move |this, cx| {
            let (paths, marks) = read.await;
            let _ = this.update(cx, |this, cx| {
                if this.paths != paths {
                    return;
                }
                this.unprepared_laid(marks.unprepared);
                (this.gallery.medals, this.gallery.trashed, this.gallery.gear) = (marks.medals, marks.trashed, marks.gear);
                (this.gallery.seals, this.gallery.away, this.gallery.companions) = (marks.seals, marks.away, marks.companions);
                this.info_stale();
                this.keep_on_shown();
                if draft {
                    this.resume_draft(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[&str]) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("oni-reading-{name}-{}", std::process::id()));
        for f in files {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, b"x").unwrap();
        }
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn a_folder_of_rolls_lands_a_roll_at_a_time_and_an_empty_one_says_why() {
        let root = folder("rolls", &["2024/Roll 1/A.tif", "2024/Roll 1/B.tif", "2024/Roll 2/C.tif"]);
        let landed = std::cell::RefCell::new(Vec::new());
        read(&root, |l| {
            if let Landing::Roll { photos, band, read, .. } = l {
                landed.borrow_mut().push((band.map(|b| b.title), photos.iter().map(|p| oni_library::paths::name(p)).collect::<Vec<_>>(), read));
            }
            true
        });
        let landed = landed.into_inner();
        assert_eq!(landed.len(), 2, "one landing a roll: {landed:?}");
        // Each landing counts the rolls read of all, which the load bar shows.
        assert_eq!((landed[0].2, landed[1].2), ((1, 2), (2, 2)));
        assert_ne!(landed[0].2, landed[1].2, "twin: a count standing still never shows the read moving");
        // In the gallery's order, the last roll first.
        assert_eq!(landed[0].1, vec!["C.tif"]);
        assert_eq!(landed[1].1, vec!["A.tif", "B.tif"]);
        // Twin: a folder holding no photo lands no roll, only why it shows none.
        let empty = folder("empty", &[]);
        let mut rolls = 0;
        read(&empty, |l| {
            rolls += usize::from(matches!(l, Landing::Roll { .. }));
            true
        });
        assert_eq!(rolls, 0);
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(empty);
    }

    #[test]
    fn a_raw_is_paired_with_its_jpeg_and_a_pass_gone_is_named() {
        let root = folder("pairs", &["A.NEF", "A.jpg", "B.NEF", "R.tif", "G.tif"]);
        let at = |n: &str| root.join(n).to_string_lossy().into_owned();
        let paired = companions(&[at("A.NEF"), at("B.NEF")]);
        assert_eq!(paired.get(&at("A.NEF")).map(String::as_str), Some("+JPG"));
        // Twins: a RAW alone carries no tag, nor one whose JPEG shows as a photo of its own.
        assert!(!paired.contains_key(&at("B.NEF")));
        assert!(companions(&[at("A.NEF"), at("A.jpg")]).is_empty());
        let folder = root.to_string_lossy();
        let passes = |b: &str| oni_settings::frame::RgbPasses { red: "R.tif".into(), green: "G.tif".into(), blue: b.into(), registration: None };
        assert_eq!(Seal::of(&folder, &passes("G.tif")), Seal::Rgb);
        assert_eq!(Seal::of(&folder, &passes("B.tif")), Seal::Gone(2, "B.tif".into()));
        let _ = std::fs::remove_dir_all(root);
    }
}
