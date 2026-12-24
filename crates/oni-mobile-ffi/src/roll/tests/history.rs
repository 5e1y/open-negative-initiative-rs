//! What the bar's Undo reaches, and what becomes of an edit its disk refused.

use super::*;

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

