use super::*;

#[test]
fn tab_walks_the_top_sheet_alone_while_one_stands() {
    let stops = [(None, true), (Some(0), true), (Some(1), true), (Some(1), true)];
    assert_eq!(reachable(2, &stops), vec![2, 3], "two sheets: the top one's controls alone");
    // Twin: with no sheet standing, every control is on the walk, in the order laid.
    assert_eq!(reachable(0, &[(None, true), (None, true), (None, true)]), vec![0, 1, 2]);
}

#[test]
fn a_control_laid_but_never_drawn_is_off_the_walk() {
    let stops = [(Some(0), true), (Some(0), false), (Some(0), true)];
    assert_eq!(reachable(1, &stops), vec![0, 2], "an unseen page's control is skipped");
    // Twin: drawn, the same control is on the walk.
    assert_eq!(reachable(1, &[(Some(0), true), (Some(0), true), (Some(0), true)]), vec![0, 1, 2]);
}

#[test]
fn tab_goes_round_from_the_last_control_to_the_first_and_back() {
    assert_eq!(step(None, 3, false), 0, "none holding it, Tab takes the first");
    assert_eq!(step(None, 3, true), 2, "and Shift-Tab the last");
    assert_eq!(step(Some(2), 3, false), 0);
    assert_eq!(step(Some(0), 3, true), 2);
    // Twin: in the middle of the walk a step moves one place, either way.
    assert_eq!((step(Some(1), 3, false), step(Some(1), 3, true)), (2, 0));
}
