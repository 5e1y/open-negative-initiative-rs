use super::*;

#[test]
fn a_step_is_begun_from_its_first_frame_read_to_its_end() {
    let counter = Counter::default();
    counter.begin(3);
    assert!(counter.read().running && !counter.read().begun, "a roll's setup is no frame");
    counter.reading();
    assert!(counter.read().begun);
    counter.running.store(false, Ordering::Relaxed);
    assert!(!counter.read().begun, "an ended step is begun no more");
    // Twin: the next step starts unbegun, never on the last one's state.
    counter.begin(2);
    assert!(!counter.read().begun);
    counter.reached(0, Stage::Decoding);
    assert!(counter.read().begun, "an export's frame reaching a stage is read");
}

/// Two opens overlap as a hand goes on to the next photo: the first one's end never silences the second.
#[test]
fn the_latest_work_alone_says_what_is_done_until_it_ends() {
    let counter = Counter::default();
    assert_eq!(counter.told(None), None);
    let first = counter.acting(Act::Reading);
    let second = counter.acting(Act::Reading);
    second.over(Act::Black, 2, vec![4, 9]);
    first.at(Act::Converting);
    drop(first);
    let black = |done, under| Some(Doing { act: Act::Black, done, total: 2, under, share: None });
    assert_eq!(counter.told(None), black(0, vec![4, 9]));
    second.one(Some(9));
    assert_eq!(counter.told(None), black(1, vec![4]));
    // Twin: the work that holds the word silences it as it ends.
    drop(second);
    assert_eq!(counter.told(None), None);
}

#[test]
fn a_photo_read_from_a_slow_disk_tells_how_much_of_it_has_come() {
    let counter = Counter::default();
    let read = |share| counter.told(share).map(|d| (d.act, d.share));
    assert_eq!(read(Some(0.25)), Some((Act::Reading, Some(0.25))), "the screen's own decode takes no word");
    let work = counter.acting(Act::Reading);
    assert_eq!((read(None), read(Some(0.5))), (Some((Act::Reading, None)), Some((Act::Reading, Some(0.5)))));
    assert_eq!(read(Some(1.0)), Some((Act::Converting, None)));
    // Twin: work over several photos keeps its own count.
    work.over(Act::Reading, 36, Vec::new());
    assert_eq!((read(Some(0.5)), counter.told(Some(0.5)).map(|d| d.total)), (Some((Act::Reading, None)), Some(36)));
}

#[test]
fn an_export_tells_its_photos_as_they_land_and_its_earliest_frame_in_flight() {
    let counter = Counter::default();
    // Three frames, photos 4, 7 and 9 of the roll; frames 1 and 2 run ahead of frame 0.
    counter.begin_on(3, vec![4, 7, 9]);
    assert_eq!((counter.read().at, counter.read().stage), (Some(4), Stage::Waiting));
    counter.reached(1, Stage::Rendering);
    counter.reached(2, Stage::Writing);
    assert_eq!((counter.read().at, counter.read().stage), (Some(7), Stage::Rendering), "the earliest begun frame");
    counter.landed(2);
    counter.reached(0, Stage::Decoding);
    assert_eq!((counter.read().at, counter.read().stage), (Some(4), Stage::Decoding));
    counter.landed(1);
    assert_eq!(counter.read().done, 2);
    let shared = counter.landed_since(0);
    assert_eq!(shared, vec![9, 7], "in the order they landed");
    assert_eq!(counter.landed_since(1), vec![7], "only what the screen lacks");
    // Twin: the frame at `done` read as the one in flight is frame 2, already landed.
    let done = counter.read().done as usize;
    let by_done = counter.stages.lock().unwrap()[done];
    assert!(by_done.landed && by_done.stage == Stage::Writing);
    // Prepare names no photo.
    counter.begin(2);
    assert_eq!(counter.read().at, None);
    assert!(counter.landed_since(0).is_empty());
}

#[test]
fn a_demosaic_is_a_stage_of_its_own_whose_time_is_the_decodes() {
    let counter = Counter::default();
    counter.begin(1);
    counter.reached(0, oni_engine::export::batch::Stage::Decoding.into());
    counter.reached(0, oni_engine::export::batch::Stage::Demosaicing.into());
    assert_eq!(counter.read().stage, Stage::Demosaicing);
    std::thread::sleep(std::time::Duration::from_millis(20));
    counter.reached(0, Stage::Rendering);
    let spent = counter.spent();
    assert!(spent.len() == 4 && spent[0] >= 0.02, "{spent:?}");
    // Twin: the same wait in the render counts there, never in the decode.
    std::thread::sleep(std::time::Duration::from_millis(20));
    counter.reached(0, Stage::Encoding);
    assert!(counter.spent()[1] >= 0.02 && counter.spent()[0] == spent[0]);
}

#[test]
fn a_measured_tile_is_shown_halved_in_blocks_on_the_srgb_curve() {
    // A linear grey of 0.2158 is the sRGB code 128; one red pixel in four at 0.856 lifts the block's red to code 165.
    let (w, h) = (960, 482);
    let lit = |i: usize| (i / w) % 2 == 0 && (i % w) % 2 == 0;
    let pixels = (0..w * h).map(|i| [if lit(i) { 0.856 } else { 0.2158 }, 0.2158, 0.2158, 1.0]).collect();
    let tile = oni_measure::tiles::Picture { width: w, height: h, pixels };
    let shown = shown(&tile).expect("a picture");
    assert_eq!((shown.width, shown.height), (480, 241));
    assert_eq!(&shown.rgba[..4], &[165, 128, 128, 255]);
    // Twin: the block's mean written as a plain byte, off the curve, is another code.
    assert_ne!(shown.rgba[1], (0.2158f32 * 255.0).round() as u8);
}
