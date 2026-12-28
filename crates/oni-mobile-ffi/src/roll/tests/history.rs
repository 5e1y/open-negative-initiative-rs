//! What the bar's Undo reaches, and what becomes of an edit its disk refused.

use super::*;
use std::os::unix::fs::PermissionsExt;

/// Every refusal the screen is told.
struct Told(std::sync::Mutex<std::sync::mpsc::Sender<String>>);
impl crate::Watcher for Told {
    fn landed(&self, _: u32) {}
    fn presented(&self, _: u32, _: u32) {}
    fn displayed(&self, _: crate::Displayed) {}
    fn shared(&self) {}
    fn refused(&self, reason: String) {
        let _ = self.0.lock().unwrap().send(reason);
    }
}

fn told(core: &Core) -> std::sync::mpsc::Receiver<String> {
    let (tell, hear) = std::sync::mpsc::channel();
    core.watch(Box::new(Told(std::sync::Mutex::new(tell))));
    hear
}

const STOCK: &str = "kodak-gold200";

/// Photo `index` asked and opened.
fn open(core: &Core, index: u32) -> Photo {
    core.ask_photo(index);
    core.open_photo(index).expect("a prepared photo")
}

/// Three negatives prepared with no frame read, photo 0 open.
fn begun(name: &str) -> Option<(PathBuf, Arc<Core>)> {
    let (root, core) = negatives(name)?;
    core.prepare_generic(STOCK.into()).expect("a roll on its film");
    open(&core, 0);
    Some((root, core))
}

fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn expose(core: &Core, to: f32) {
    core.set_slider("lighting.exposure".into(), to).expect("a slider");
}

fn exposure(path: &Path) -> f32 {
    kept(&text(path)).print.exposure
}

/// Whether the folder takes a write.
fn takes(folder: &Path, writes: bool) {
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(if writes { 0o755 } else { 0o555 })).unwrap();
}

/// The roll's steps stay its own: another roll opens with nothing to take back and its Undo writes none of the first's.
#[test]
fn an_undo_reaches_the_open_roll_alone() {
    let Some((root, core)) = begun("undo-rolls") else { return crate::skipped("SKIPPED the rolls' undo: no device") };
    let (first, other) = (root.join("roll"), root.join("other"));
    std::fs::create_dir_all(&other).unwrap();
    std::fs::copy(first.join("N0.png"), other.join("O0.png")).unwrap();
    expose(&core, 0.8);
    // Twin: the same roll opened again keeps its steps.
    core.open_roll(text(&first)).expect("the same roll");
    assert!(open(&core, 0).can_undo);
    core.open_roll(text(&other)).expect("another roll");
    core.prepare_generic(STOCK.into()).expect("prepared");
    let there = std::fs::read(first.join("N0.png.json")).unwrap();
    assert!(!open(&core, 0).can_undo);
    core.undo();
    assert!(std::fs::read(first.join("N0.png.json")).unwrap() == there, "the roll left is as it was");
    let _ = std::fs::remove_dir_all(&root);
}

/// No Undo takes a photo back before its first Prepare; one laid over edits is taken back with them, a photo it prepared
/// first left prepared.
#[test]
fn a_first_prepare_is_no_step_and_one_made_again_gives_the_edits_back() {
    let Some((root, core)) = begun("undo-prepare") else { return crate::skipped("SKIPPED the Prepare's undo: no device") };
    let folder = root.join("roll");
    let ready = |core: &Core| core.open_roll(text(&folder)).expect("the roll").prepared;
    assert!(!core.photo().unwrap().can_undo);
    expose(&core, 0.8);
    core.undo();
    core.undo();
    assert_eq!(ready(&core), [true; 3]);
    open(&core, 0);
    expose(&core, 0.8);
    core.flush();
    let edited = exposure(&folder.join("N0.png"));
    std::fs::copy(folder.join("N0.png"), folder.join("N3.png")).unwrap();
    assert_eq!(ready(&core), [true, true, true, false]);
    core.prepare_generic(STOCK.into()).expect("prepared again");
    assert_ne!(exposure(&folder.join("N0.png")), edited, "a Prepare lays every photo anew");
    assert!(open(&core, 1).can_undo);
    core.undo();
    assert_eq!(exposure(&folder.join("N0.png")), edited);
    assert_eq!(ready(&core), [true; 4]);
    let _ = std::fs::remove_dir_all(&root);
}

/// What an opening lays on single photos is no step; an edit made on one is.
#[test]
fn single_photos_open_with_nothing_to_take_back() {
    let Some((root, core)) = negatives("undo-singles") else { return crate::skipped("SKIPPED the single photos' undo: no device") };
    let (folder, apart) = (root.join("roll"), root.join("support").join("Photos"));
    core.open_photos(text(&apart), vec![text(&folder.join("N0.png"))]).expect("a single photo");
    assert!(!open(&core, 0).can_undo);
    expose(&core, 0.8);
    core.open_photos(text(&apart), Vec::new()).expect("the same list");
    assert!(open(&core, 0).can_undo, "the same list keeps its steps");
    core.open_photos(text(&apart), vec![text(&folder.join("N1.png"))]).expect("another list");
    assert!(!open(&core, 0).can_undo);
    let _ = std::fs::remove_dir_all(&root);
}

/// An edit its folder refused is told by every flush, whatever photo or roll is open, until one writes it.
#[test]
fn a_flush_tells_an_edit_refused_on_a_photo_left_until_it_lands() {
    let Some((root, core)) = begun("flush-left") else { return crate::skipped("SKIPPED the refused edit: no device") };
    let (first, other) = (root.join("roll"), root.join("other"));
    std::fs::create_dir_all(&other).unwrap();
    std::fs::copy(first.join("N0.png"), other.join("O0.png")).unwrap();
    let rest = exposure(&first.join("N0.png"));
    takes(&first, false);
    expose(&core, 0.8);
    open(&core, 1);
    assert!(core.flush().is_some(), "photo 0's edit is on no disk");
    core.open_roll(text(&other)).expect("another roll");
    assert!(core.flush().is_some(), "nor is it from another roll");
    assert_eq!(exposure(&first.join("N0.png")), rest);
    takes(&first, true);
    assert_eq!(core.flush(), None);
    assert_ne!(exposure(&first.join("N0.png")), rest);
    let _ = std::fs::remove_dir_all(&root);
}

/// A roll's step its folder refuses is laid on every photo all the same: the open one shows it, the refusal is told, the
/// others keep it with their own edits until their disk takes them, and an undo meanwhile takes it back from all.
#[test]
fn a_pick_refused_is_laid_and_lands_on_the_whole_roll() {
    let Some((root, core)) = begun("pick-refused") else { return crate::skipped("SKIPPED the refused pick: no device") };
    let folder = root.join("roll");
    let blacks = || [0, 1, 2].map(|i| kept(&text(&folder.join(format!("N{i}.png")))).roll_reference.expect("a roll").black);
    let first = blacks();
    let hear = told(&core);
    open(&core, 1);
    takes(&folder, false);
    expose(&core, 0.8);
    open(&core, 0);
    let photo = core.pick_base(0.05, 0.05).expect("laid");
    assert!(!photo.awaiting_base && photo.can_undo);
    assert!(hear.try_recv().is_ok(), "the refusal is told");
    core.behind.idle();
    assert_eq!(blacks(), first, "nothing on the disk yet");
    core.undo();
    takes(&folder, true);
    assert_eq!(core.flush(), None);
    assert_eq!(blacks(), first, "taken back from every photo");
    takes(&folder, false);
    core.redo();
    takes(&folder, true);
    assert_eq!(core.flush(), None);
    let now = blacks();
    assert!(now[0] != first[0] && now.iter().all(|b| *b == now[0]), "{now:?}");
    assert_ne!(exposure(&folder.join("N1.png")), exposure(&folder.join("N2.png")), "the edit refused before it landed with it");
    let _ = std::fs::remove_dir_all(&root);
}

/// A photo whose disk left says so, never that its roll waits on a Prepare.
#[test]
fn a_photo_out_of_sight_says_its_disk_is() {
    let Some((root, core)) = begun("out-of-sight") else { return crate::skipped("SKIPPED the disk away: no device") };
    let folder = root.join("roll");
    for name in ["N1.png", "N1.png.json"] {
        std::fs::rename(folder.join(name), root.join(name)).unwrap();
    }
    core.ask_photo(1);
    let why = core.open_photo(1).err().expect("no photo").to_string();
    assert!(why.contains("cannot be found"), "{why}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A slider on a photo that takes no write is refused aloud, and never answers for the next photo's step.
#[test]
fn a_slider_refused_is_told_on_its_own_photo() {
    let Some((root, core)) = begun("read-only") else { return crate::skipped("SKIPPED the read-only photo: no device") };
    let sidecar = root.join("roll").join("N1.png.json");
    let mut newer: serde_json::Value = serde_json::from_slice(&std::fs::read(&sidecar).unwrap()).unwrap();
    newer["version"] = 9999.into();
    std::fs::write(&sidecar, serde_json::to_vec(&newer).unwrap()).unwrap();
    let hear = told(&core);
    open(&core, 1);
    while hear.try_recv().is_ok() {}
    for refused in [core.set_slider("lighting.exposure".into(), 0.8), core.set_field(0.7, 0.4)] {
        assert!(refused.is_ok() && hear.try_recv().is_ok_and(|why| why.contains("read-only")));
    }
    core.lock().store.failure = Some("the photo left".into());
    open(&core, 0);
    expose(&core, 0.8);
    assert!(hear.try_recv().is_err(), "the next photo's edit is its own");
    let _ = std::fs::remove_dir_all(&root);
}

/// The whole decode an export was readied with goes as another photo opens; the same photo opened again keeps it.
#[test]
fn a_photo_readied_for_export_is_let_go_as_another_opens() {
    let Some((root, core)) = begun("readied") else { return crate::skipped("SKIPPED the readied export: no device") };
    let holds = || core.laid.lock().unwrap().is_some();
    core.ready_export();
    let since = std::time::Instant::now();
    while !holds() {
        assert!(since.elapsed().as_secs() < 60, "never readied");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    open(&core, 0);
    assert!(holds());
    open(&core, 1);
    assert!(!holds());
    let _ = std::fs::remove_dir_all(&root);
}

/// The export's screen open, the editor keeps the open photo alone; left, the photo it made ready whole goes too.
#[test]
fn an_export_chosen_takes_the_editor_s_room_and_left_gives_its_own_back() {
    let Some((root, core)) = begun("left") else { return crate::skipped("SKIPPED the export left: no device") };
    for i in [1, 0] {
        open(&core, i);
        core.lock().negative().expect("a decode");
    }
    let around = || core.negatives.0.lock().unwrap().iter().map(|(p, ..)| p.clone()).collect::<Vec<_>>();
    // Twin: before it, the photo just left stands beside the open one.
    assert!(around().len() > 1, "{:?}", around());
    core.ready_export();
    assert_eq!(around(), [core.path_of(0).unwrap()]);
    let since = std::time::Instant::now();
    while core.laid.lock().unwrap().is_none() {
        assert!(since.elapsed().as_secs() < 60, "never readied");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    core.leave_export();
    assert!(core.laid.lock().unwrap().is_none());
    let _ = std::fs::remove_dir_all(&root);
}

/// Memory asked back leaves nothing on the GPU a render makes again.
#[test]
fn memory_given_back_leaves_no_engine_holding_a_photo() {
    let Some((root, core)) = begun("given-back") else { return crate::skipped("SKIPPED the memory given back: no device") };
    open(&core, 0);
    core.in_view(false);
    core.lock().negative().expect("a decode");
    let held = || core.held().map(|(_, bytes)| bytes);
    let [editor, ..] = held();
    core.trim(true);
    let [left, apart, _] = held();
    // Twin: the photo open lay there before.
    assert!(left < editor / 2 && apart == 0, "{editor} then {left} and {apart}");
    let _ = std::fs::remove_dir_all(&root);
}
