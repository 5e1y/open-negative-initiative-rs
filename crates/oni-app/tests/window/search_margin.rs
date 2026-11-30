//! A sheet's search, The Lens DB's and the film stocks' alike: its answers start as far under the bar as the bar
//! stands under the sheet's head, a margin that stays while they scroll under it.

use i_slint_backend_testing::{AccessibleRole as Role, ElementHandle, ElementRoot};

use crate::common::{self, Placed};

fn shown(within: &ElementHandle, kind: &str) -> Vec<Placed> {
    within
        .query_descendants()
        .match_inherits(kind)
        .find_all()
        .into_iter()
        .map(|e| Placed { x: e.absolute_position().x, y: e.absolute_position().y, width: e.size().width, height: e.size().height })
        .filter(|p| p.width > 0.5 && p.height > 0.5)
        .collect()
}

/// The bar `field` names: the rule over it, the scrolled answers under it, the margins either side, and the first
/// answer's top, which a margin scrolled with the answers would push below the scroller's own top.
pub(crate) fn margins(w: &oni_app::MainWindow, field: &str) -> (f32, f32, f32) {
    let bar = common::the(w, Role::TextInput, field);
    // The sheet holding the bar: a rule of the column the sheet covers is none of its own.
    let holds = |s: &ElementHandle| s.query_descendants().match_accessible_role(Role::TextInput).find_all().iter().any(|t| t.accessible_label().is_some_and(|l| l == field));
    let sheet = &w.root_element().query_descendants().match_inherits("Sheet").find_all().into_iter().find(holds).expect("the bar's sheet");
    let around = |f: &Placed| f.y <= bar.y && f.y + f.height >= bar.y + bar.height;
    let face = shown(sheet, "FieldFace").into_iter().filter(around).min_by(|a, b| a.width.total_cmp(&b.width)).expect("the bar's face");
    let rule = shown(sheet, "Divider").into_iter().filter(|d| d.y + d.height <= face.y && d.x <= face.x && d.x + d.width >= face.x + face.width).map(|d| d.y + d.height).fold(f32::MIN, f32::max);
    let under = |s: &Placed| s.y >= face.y + face.height && s.x <= face.x && s.x + s.width >= face.x;
    let scroller = shown(sheet, "Scroller").into_iter().filter(under).min_by(|a, b| a.y.total_cmp(&b.y)).expect("the answers' scroller");
    let answer = shown(sheet, "PieceCard").into_iter().filter(|c| c.y >= scroller.y - 0.5).min_by(|a, b| a.y.total_cmp(&b.y)).expect("an answer");
    let (above, below) = (face.y - rule, scroller.y - (face.y + face.height));
    println!("{field}: {above} pt above the bar, {below} under it, the first answer {} under the scroller's top", answer.y - scroller.y);
    (above, below, answer.y - scroller.y)
}

/// The margin under the bar is the one above it, fixed over the scrolled answers, which start at the scroller's top.
pub(crate) fn assert_even(w: &oni_app::MainWindow, field: &str) {
    let (above, below, first) = margins(w, field);
    assert!(above > 1.0 && (above - below).abs() < 0.5, "{field}: {below} pt under the bar against {above} above it");
    // Twin: a margin laid inside the scroller would start the first answer below its top, and scroll away with it.
    assert!(first.abs() < 0.5, "{field}: the first answer {first} pt under the scroller's top");
}
