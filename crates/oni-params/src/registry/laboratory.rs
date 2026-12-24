//! The laboratory: several ways of drawing a picture out of a negative too ruined for its conversion, and the amount laid.

use super::*;
use oni_i18n::marked;
use oni_settings::rescue::{Recipe, Rescue};

const LABORATORY: (Tab, &str) = (Tab::Colour, marked("Laboratory"));

/// A letter alone: no name promises to mend one defect, so the eye chooses.
fn name(r: Recipe) -> &'static str {
    match r {
        Recipe::Votes => "A",
        Recipe::Ends => "B",
        Recipe::Ranks => "C",
        Recipe::Middles => "D",
        Recipe::Greys => "E",
        Recipe::Places => "F",
        Recipe::Pair => "G",
        Recipe::Silver => "H",
    }
}

/// The recipes `s` may take: a black and white film has no layers to bring together.
fn offered(s: &PipelineSettings) -> impl Iterator<Item = Recipe> {
    let silver = s.is_monochrome();
    Recipe::ALL.into_iter().filter(move |r| !(silver && r.is_colour()))
}

fn open(s: &PipelineSettings, p: Prefs) -> bool {
    p.laboratory && s.laboratory().is_some()
}

pub(super) fn all() -> Vec<Param> {
    let recipes = Choice {
        options: |s, _| {
            let none = Entry { key: None, name: marked("None"), group: "" };
            std::iter::once(none).chain(offered(s).map(|r| Entry { key: Some(r.key()), name: name(r), group: "" })).collect()
        },
        chosen: |s| s.rescue.map(|r| r.recipe.key()),
        choose: |s, key| {
            let recipe = Recipe::ALL.into_iter().find(|r| Some(r.key()) == key);
            // The recipe already laid keeps its amount.
            let kept = s.rescue.filter(|r| Some(r.recipe) == recipe);
            PipelineSettings { rescue: kept.or(recipe.map(Rescue::whole)), ..s.clone() }
        },
    };
    let map = Formula::Textures { kernel: "rescue", textures: "each layer's share drawn on the photo at 900 px, and how much of the pixel's own density it keeps" };
    let dose = Formula::Kernel { kernel: "rescue", equation: "d + amount × (the drawn density − d), d the pixel's density over the bare film" };
    vec![
        choice("laboratory.recipe", marked("Recipe"), LABORATORY, Stage::Rescue, map, recipes).shown(open),
        slider("laboratory.amount", marked("Amount"), LABORATORY, Stage::Rescue, dose, Slider::on(Knob::Rescue, Rescue::RANGE, Readout::Percent))
            .shown(|s, p| open(s, p) && s.rescue.is_some()),
    ]
}
