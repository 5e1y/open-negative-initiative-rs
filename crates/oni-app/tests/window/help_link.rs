//! A help card stands level with its mark, a lower mark's lower; its Learn more asks the manual's window for the
//! section the site's table gives that mark, and the Help menu's ONI Manual asks its home.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, PanelState, PanelTab, Tip};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::rc::Rc;

use crate::common::{self, Placed};
use crate::help_demo::{mark, press_help};

const COLOUR: &str = "https://open-negative-initiative.com/manual/color?app=1#colour";
const LIGHTING: &str = "https://open-negative-initiative.com/manual/color?app=1#lighting";
const HOME: &str = "https://open-negative-initiative.com/manual?app=1";

/// Whether the card's top lies level with the mark's.
fn level(card: &Placed, mark: &Placed) -> bool {
    (card.y - mark.y).abs() < 0.5
}

pub(crate) fn a_help_card_stands_by_its_mark_and_opens_its_section_of_the_manual() {
    let root = common::Root::new("help-link");
    common::plain_tiff(&root.scans().join("A.tif"), 96, 64, 0.5);
    let asked: Rc<RefCell<Vec<String>>> = Rc::default();
    let heard = asked.clone();
    let opener = move |o: &mut oni_app::app::Options| o.manual = Rc::new(move |_: &oni_app::MainWindow, url: &str| heard.borrow_mut().push(url.to_owned()));
    // Tall enough to hold the Lighting block's title well inside the canvas.
    let Some(app) = common::launch(root).size(1280, 1400).with(opener).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let tip = w.global::<Tip>();
    app.edit_first();
    w.global::<PanelState>().set_tab(PanelTab::Color);
    w.global::<PanelState>().invoke_tab_picked(PanelTab::Color);
    rig.settle();

    // Each card's top lies level with its own mark; twin: the lower mark's card stands lower, off the first's height.
    press_help(rig, w, "Colour");
    let (colour, colour_card) = (mark(w, "Colour"), common::the(w, Role::Groupbox, "Help on Colour"));
    assert!(level(&colour_card, &colour), "level with its mark: {colour_card:?} {colour:?}");
    press_help(rig, w, "Lighting");
    let (lighting, card) = (mark(w, "Lighting"), common::the(w, Role::Groupbox, "Help on Lighting"));
    assert!(level(&card, &lighting), "level with its own mark: {card:?} {lighting:?}");
    assert!(lighting.y > colour.y + 100.0 && !level(&card, &colour), "twin: a lower mark moves the card: {card:?} {colour:?}");

    // Learn more, the hand crossed from the mark onto the card, asks the section the table gives the mark, and closes it.
    assert!(asked.borrow().is_empty(), "nothing asked before a press");
    let link = common::the(w, Role::Button, "Learn more");
    assert!(link.y > card.y && link.y + link.height <= card.y + card.height, "Learn more on the card: {link:?} {card:?}");
    common::click(rig, w, link.middle());
    rig.settle();
    assert_eq!(asked.borrow().as_slice(), [LIGHTING], "the Lighting mark's section");
    assert!(tip.get_open().is_empty(), "the card goes as the manual opens");
    // Twin: another mark asks its own section, never the first's anchor.
    press_help(rig, w, "Colour");
    common::click(rig, w, common::the(w, Role::Button, "Learn more").middle());
    rig.settle();
    assert_eq!(asked.borrow().last().map(String::as_str), Some(COLOUR));
    assert_ne!(asked.borrow()[0], asked.borrow()[1], "two marks, two sections");

    // The Help menu's item asks the manual's home.
    ctl.act(Act::Manual);
    rig.settle();
    assert_eq!(asked.borrow().last().map(String::as_str), Some(HOME));
}
