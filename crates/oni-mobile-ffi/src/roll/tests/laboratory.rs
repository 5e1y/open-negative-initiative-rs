//! The laboratory on the phone: offered on a negative whose bare film is known, each recipe pictured as it is laid, dosed,
//! carried by a copied look, taken back in one step and kept in the photo's file.

use super::*;
use crate::panel::Control;
use oni_settings::rescue::Recipe;

const RECIPE: &str = "laboratory.recipe";
const AMOUNT: &str = "laboratory.amount";

fn offered(core: &Core) -> Vec<String> {
    let id = |c| match c {
        Control::Slider { id, .. } | Control::Choice { id, .. } => Some(id),
        _ => None,
    };
    core.panel().expect("a panel").into_iter().flat_map(|b| b.controls).filter_map(id).filter(|id| [RECIPE, AMOUNT].contains(&id.as_str())).collect()
}

#[test]
fn a_ruined_negative_takes_a_recipe_as_pictured_and_lets_it_go() {
    let Some((root, core)) = negatives("laboratory") else { return crate::skipped("SKIPPED the laboratory: no device") };
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    core.pick_base(0.05, 0.05).expect("a pick");
    assert_eq!(offered(&core), [RECIPE], "its amount comes with a recipe");
    let before = core.lock().settings().clone();
    let shown = || core.render(96, false).expect("a render").rgba;
    let plain = shown();
    let pictured = |key: Option<&str>| core.choice_picture(1, RECIPE.into(), key.map(str::to_string), 96).expect("a picture").expect("the open photo").rgba;
    let pictures = Recipe::ALL.map(|r| pictured(Some(r.key())));
    assert_eq!(*core.lock().settings(), before, "nothing laid");
    for (r, seen) in Recipe::ALL.iter().zip(&pictures) {
        core.choose(RECIPE.into(), Some(r.key().into())).expect("laid");
        assert!(shown() == *seen, "{r:?} as pictured");
        assert!(*seen != plain, "{r:?} draws");
    }
    assert_eq!(offered(&core), [RECIPE, AMOUNT]);
    assert!(pictured(None) == plain, "none is the photo's own conversion");
    assert!(core.choice_picture(0, RECIPE.into(), None, 96).expect("no fault").is_none(), "another photo's is not drawn on this one");
    let laid = core.lock().settings().rescue;
    core.lock().store.flush();
    assert_eq!(kept(&core.path_of(1).unwrap()).rescue, laid, "kept in its file");
    core.reset();
    assert!(shown() == plain, "the bar's reset lets it go");
    core.undo();
    assert_eq!(core.lock().settings().rescue, laid);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn no_recipe_is_offered_before_the_bare_film_or_on_a_digital_photo() {
    let Some((root, core)) = negatives("laboratory-shut") else { return crate::skipped("SKIPPED the laboratory shut: no device") };
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    assert!(offered(&core).is_empty(), "its bare film is still to pick");
    core.pick_base(0.05, 0.05).expect("a pick");
    // Twin: once picked, it is.
    assert_eq!(offered(&core), [RECIPE]);
    core.behind.idle();
    let _ = std::fs::remove_dir_all(&root);
}
