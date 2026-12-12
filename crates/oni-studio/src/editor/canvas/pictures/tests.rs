use super::*;

fn written() -> Look {
    Look { shows: Shows::Written(None), tile: None }
}

fn ask(path: &str) -> Queued {
    ((path.to_string(), written(), (100.0, 100.0, 10.0)), futures::channel::oneshot::channel().0)
}

/// A frame's crop renders at the side its room shows its long side at, scaled to the whole frame; twin: a portrait laid
/// by the room's width alone would render too small.
#[test]
fn a_picture_renders_at_the_side_its_room_shows_its_long_side() {
    assert_eq!(preview_side((3000.0, 2000.0), 3000.0, (450.0, 300.0, 160.0)), 450);
    assert_eq!(preview_side((2000.0, 3000.0), 6000.0, (900.0, 600.0, 160.0)), 1200, "a portrait's height is its long side");
    assert_eq!(preview_side((2000.0, 3000.0), 3000.0, (90.0, 60.0, 160.0)), 135, "the floor lets a portrait stand taller than its room");
    assert_ne!(preview_side((2000.0, 3000.0), 6000.0, (900.0, 600.0, 160.0)), 800);
}

/// Past `KEPT` the oldest picture no screen shows is let go, never one shown; twin: once no screen shows it, the oldest
/// goes first.
#[test]
fn a_picture_a_screen_shows_is_never_let_go() {
    let mut kept = Kept { shown: ["0", "1"].map(String::from).into(), ..Kept::default() };
    for i in 0..KEPT + 2 {
        kept.keep(i.to_string(), (written(), (1.0, 1.0, 0.0), None));
    }
    let held = |kept: &Kept, p: &str| kept.by.contains_key(p);
    assert!(held(&kept, "0") && held(&kept, "1"), "the pictures shown stay");
    assert!(!held(&kept, "2") && !held(&kept, "3") && held(&kept, "4"), "the oldest not shown go");
    assert_eq!(kept.by.len(), KEPT);
    kept.shown.clear();
    kept.keep("last".into(), (written(), (1.0, 1.0, 0.0), None));
    assert!(!held(&kept, "0"), "shown no more, the oldest goes first");
}

/// A screen's asks keep its order and drop the photos it no longer shows; twin: a photo still shown keeps its ask.
#[test]
fn the_asks_follow_the_screen_and_drop_the_photos_it_left() {
    let mut asked = Asked::default();
    asked.queue.extend(["a", "b", "c"].map(ask));
    let screen: Vec<Ask> = ["c", "a"].map(|p| ask(p).0).to_vec();
    asked.follow(&screen);
    let queued: Vec<&str> = asked.queue.iter().map(|((p, ..), _)| p.as_str()).collect();
    assert_eq!(queued, ["c", "a"], "b scrolled past is never drawn, and c, first on the screen, is drawn first");
    assert!(asked.serves("a", &written(), (50.0, 50.0, 10.0)));
}

/// A picture kept for its look shows, asked again only for a larger room; a failure shows as one; twin: another look is
/// drawing, never the old one shown.
#[test]
fn a_kept_picture_shows_until_its_look_moves() {
    let mut kept = Kept::default();
    kept.keep("a".into(), (written(), (100.0, 100.0, 10.0), None));
    let (slot, ask) = kept.slot("a", &written(), (100.0, 100.0, 10.0));
    assert!(matches!(slot, Slot::Failed) && !ask, "a failure is kept and never asked again for its room");
    assert!(kept.slot("a", &written(), (200.0, 100.0, 10.0)).1, "a larger room asks it again");
    let edited = Look { shows: Shows::Written(Some(PipelineSettings::default())), tile: None };
    assert!(matches!(kept.slot("a", &edited, (100.0, 100.0, 10.0)), (Slot::Drawing, true)));
}

/// Prepare's picture is the frame carried onto the roll's film with the roll's flat-field; twin: no flat-field laid keeps
/// the frame's own.
#[test]
fn a_framed_picture_takes_the_rolls_film_and_flat_field() {
    let base = PipelineSettings::rest(ConversionMode::Negative, true);
    let flat = FlatField { amount: 0.5, ..FlatField::default() };
    let on = on_film(&base, ConversionMode::Positive, Some(&flat));
    assert_eq!((on.mode, on.flat_field.clone()), (ConversionMode::Positive, flat));
    assert_eq!(on_film(&base, ConversionMode::Positive, None).flat_field, base.flat_field);
}
