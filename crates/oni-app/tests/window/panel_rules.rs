//! The Colour tab rules every block off the one above it with the design system's divider, a digital photo's Film block
//! from its Colour block included; the block that leads the tab has none above it.

use i_slint_backend_testing::{AccessibleRole as Role, ElementRoot};
use oni_app::{PanelState, PanelTab};
use slint::ComponentHandle;

use crate::common;
use crate::panel_bindings::opened;

const TITLES: [&str; 10] = ["Film", "Colour", "More Color Settings", "Paper", "Lighting", "Effects", "Film Effects", "Curves", "Colour Mixer", "Saturation Curve"];

/// Each block title shown in the panel, by its top, and each divider's.
fn laid(w: &oni_app::MainWindow) -> (Vec<(f32, &'static str)>, Vec<f32>) {
    let panel = w.get_panel_x();
    // Under the tab bar, whose Colour names the tab, not a block.
    let tabs = common::the(w, Role::Tab, "Colour");
    let below = tabs.y + tabs.height;
    let mut titles: Vec<(f32, &str)> = TITLES
        .iter()
        .filter_map(|t| common::placed(w, Role::Text, t).into_iter().filter(|p| p.x >= panel && p.y > below).map(|p| (p.y, *t)).min_by(|a, b| a.0.total_cmp(&b.0)))
        .collect();
    titles.sort_by(|a, b| a.0.total_cmp(&b.0));
    let rules = w
        .root_element()
        .query_descendants()
        .match_inherits("Divider")
        .find_all()
        .into_iter()
        .filter(|e| e.absolute_position().x >= panel && e.absolute_position().y > below && e.size().width > e.size().height && e.size().height > 0.0)
        .map(|e| e.absolute_position().y)
        .collect();
    (titles, rules)
}

pub(crate) fn a_digital_photo_s_film_block_is_ruled_off_its_colour_block_as_every_block_is() {
    let Some(app) = opened("panel-rules") else { return };
    let common::App { rig, shell, .. } = &app;
    let (w, panel) = (&shell.window, shell.window.global::<PanelState>());
    panel.set_tab(PanelTab::Color);
    panel.invoke_tab_picked(PanelTab::Color);
    panel.invoke_film_type_picked(3);
    // Tall enough for most of the tab's blocks to stand in sight.
    rig.window.set_size(slint::PhysicalSize::new(1280, 1800));
    rig.settle();
    let (titles, mut rules) = laid(w);
    // The tab bar's own rule, its header's, comes first: the blocks' rules follow it.
    rules.sort_by(f32::total_cmp);
    let header = rules.remove(0);
    println!("titles {titles:?}, rules {rules:?}");
    assert!(titles.len() >= 3 && titles[0].1 == "Film" && titles[1].1 == "Colour", "a digital photo opens on Film, then Colour: {titles:?}");
    for pair in titles.windows(2) {
        let ((above, a), (below, b)) = (pair[0], pair[1]);
        assert!(rules.iter().any(|r| *r > above && *r < below), "a rule between {a} and {b}: {rules:?}");
    }
    // Twin: no rule above the block that leads the tab, so the probe tells a rule from none.
    let top = titles[0].0;
    assert!(!rules.iter().any(|r| *r > header && *r < top), "no block's rule over {}: {rules:?}", titles[0].1);
    println!("shot {}", rig.shot("panel-rules-digital").display());
}
