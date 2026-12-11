use super::*;

const M: Metrics = Metrics { row: 32.0, small: 8.0, tiny: 2.0, caption: 14.0 };

#[test]
fn an_open_roll_holds_the_top_over_its_photos_until_the_next_pushes_it() {
    let h = M.row;
    let photo = [false, true, true, true, true, false, true];
    let depths = [0, 1, 1, 1, 1, 0, 1];
    let open = [true, false, false, false, false, true, false];
    let (laid, total) = frames(&photo, &depths, 200.0, 2, M);
    let mid = |f: Frame| f.y + f.height / 2.0;
    assert_eq!(pinned(mid(laid[2]), &laid, total, &depths, &open, h), Some((0, 0.0)), "the roll holds the top over its photos");
    assert_eq!(pinned(laid[0].y - 1.0, &laid, total, &depths, &open, h), None, "not before");
    let pushed = pinned(laid[5].y - h / 2.0, &laid, total, &depths, &open, h).expect("the roll still held");
    assert!(pushed.0 == 0 && pushed.1 < 0.0, "the next roll pushes it up: {pushed:?}");
    assert_eq!(pinned(mid(laid[6]), &laid, total, &depths, &open, h), Some((5, 0.0)), "the next roll takes its place");
    // Twin: the same rows with the roll closed pin nothing.
    let closed = [false, false, false, false, false, true, false];
    assert_eq!(pinned(mid(laid[2]), &laid, total, &depths, &closed, h), None);
}

#[test]
fn a_folder_over_its_roll_holds_the_top_and_the_roll_under_it_the_next() {
    // A folder, its roll and the roll's photos as names: deep in the photos, the roll is held, not the folder.
    let depths = [0, 1, 2, 2, 2, 2, 2, 2];
    let open = [true, true, false, false, false, false, false, false];
    let (laid, total) = frames(&[false; 8], &depths, 200.0, 0, M);
    let held = pinned(laid[5].y + 1.0, &laid, total, &depths, &open, M.row);
    assert_eq!(held.map(|h| h.0), Some(1), "the deepest open row over the first row seen");
    // Twin: the roll shut, the folder holds the top instead.
    let shut = [true, false, false, false, false, false, false, false];
    assert_eq!(pinned(laid[5].y + 1.0, &laid, total, &depths, &shut, M.row).map(|h| h.0), Some(0));
}

#[test]
fn photos_pair_up_beside_their_folder_and_a_folder_takes_the_width() {
    let photo = [false, true, true, true, false];
    let depth = [0, 1, 1, 1, 0];
    let (f, total) = frames(&photo, &depth, 200.0, 2, M);
    assert_eq!(f[0], Frame { x: 0.0, y: 8.0, width: 200.0, height: 32.0 });
    let cell = (200.0 - 8.0) / 2.0;
    let line = cell / 1.5 + 2.0 + 14.0 + 8.0;
    assert_eq!((f[1].y, f[2].y, f[2].x), (40.0, 40.0, cell + 8.0), "two a line");
    assert_eq!((f[3].y, f[3].x), (40.0 + line, 0.0), "the third starts the next line");
    // A line of photos spans the folder's band, edge to edge.
    let flush = |f: &[Frame]| f[1].x == f[0].x && f[2].x + f[2].width == f[0].x + f[0].width;
    assert!(flush(&f));
    // Twin: photos inset within the band leave their edges off the rows'.
    let inset: Vec<Frame> = f.iter().zip(photo).map(|(r, p)| if p { Frame { x: r.x + 16.0, width: r.width - 16.0, ..*r } } else { *r }).collect();
    assert!(!flush(&inset));
    assert_eq!(f[4].y, 40.0 + 2.0 * line);
    assert_eq!(total, 40.0 + 2.0 * line + 32.0 + 8.0);
    // Twin: names only lays every photo as a row.
    let (rows, _) = frames(&photo, &depth, 200.0, Layout::List.columns(), M);
    assert_eq!((rows[2].y, rows[2].height), (8.0 + 2.0 * 32.0, 32.0));
}

#[test]
fn a_row_is_centred_and_the_scroll_stays_inside_the_column() {
    let row = Frame { x: 0.0, y: 500.0, width: 200.0, height: 32.0 };
    assert_eq!(centred(row, 300.0, 2000.0), 500.0 - 150.0 + 16.0);
    assert_eq!(centred(Frame { y: 20.0, ..row }, 300.0, 2000.0), 0.0, "the top holds");
    // Twin: a row near the end scrolls no further than the column's end.
    assert_eq!(centred(Frame { y: 1990.0, ..row }, 300.0, 2000.0), 1700.0);
    assert_eq!((clamped(-5.0, 300.0, 2000.0), clamped(1800.0, 300.0, 2000.0), clamped(40.0, 300.0, 100.0)), (0.0, 1700.0, 0.0));
    assert_eq!(Layout::of_key("pairs"), Some(Layout::Pairs));
    assert_eq!(Layout::of_key("columns"), None, "twin: a word no layout keeps reads none");
}

#[test]
fn only_the_rows_near_the_view_are_made() {
    let (laid, _) = frames(&[false; 100], &[0; 100], 200.0, 0, M);
    // A view 320 tall scrolled to row 50: one view above it and two below.
    let top = laid[50].y;
    let made = near(&laid, top, 320.0);
    assert_eq!((made.start, made.end), (40, 70), "ten rows above, twenty below and the ten in view");
    assert_eq!(near(&laid, top, 0.0), 0..100, "a column with no size yet makes every row");
    // Twin: a window two views each way would make rows the view never nears.
    assert_ne!(made, 30..80);
}

#[test]
fn a_long_name_keeps_its_end_whole_and_a_short_one_is_never_cut() {
    let (head, end) = split_end("2026-06-18 Lisbon Portra 400 roll 37");
    let (other, other_end) = split_end("2026-06-18 Lisbon Portra 400 roll 38");
    assert_eq!((head.as_str(), end.as_str()), ("2026-06-18 Lisbon Portra 400", " roll 37"));
    assert_eq!(head, other, "the heads alike elide alike");
    assert_ne!(end, other_end, "the ends tell them apart");
    assert_eq!(split_end("Roll 12"), ("Roll 12".to_string(), String::new()), "twin: a short name is never cut");
    // A decomposed accent stays on its letter: the end starts on the letter it marks.
    let name = "Portra 400 à Lisbonne E\u{301}te\u{301}";
    let (head, end) = split_end(name);
    assert_eq!(format!("{head}{end}"), name);
    assert!(!end.starts_with('\u{301}'), "the mark keeps its letter: {end:?}");
}
