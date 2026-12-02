//! The films' checks: every film reads and decodes; the player, replayed on a clock of its own with a chosen cost of
//! decoding, keeps the film's time on any processor, so no check here hangs on how loaded the machine is.

use super::*;

fn films() -> Vec<(Cut, &'static [u8])> {
    FILMS.iter().map(|(gift, bytes, list)| (Cut::read(*gift, bytes, list, false).expect("the film's list matches its frames"), *bytes)).collect()
}

fn gift_takes() -> Vec<(Cut, &'static [u8])> {
    TAKES.iter().map(|(gift, bytes, list)| (Cut::read(*gift, bytes, list, true).expect("the take's list matches its frames"), *bytes)).collect()
}

/// Each gift's still, as the sheet shows it wrapped.
const STILLS: [&[u8]; 4] = [
    include_bytes!("../../../../../oni-ui/ui/welcome/gift-0-closed.jpg"),
    include_bytes!("../../../../../oni-ui/ui/welcome/gift-1-closed.jpg"),
    include_bytes!("../../../../../oni-ui/ui/welcome/gift-2-closed.jpg"),
    include_bytes!("../../../../../oni-ui/ui/welcome/gift-3-closed.jpg"),
];

/// The brightest channel of frame `i` in its columns `across`, 0 to 255.
fn lit(cut: &Cut, bytes: &[u8], i: usize, across: std::ops::Range<usize>) -> u8 {
    let frame = decode(cut, bytes, i).expect("a frame");
    let columns = frame.as_slice().iter().enumerate().filter(|(at, _)| across.contains(&(at % cut.size.0)));
    columns.map(|(_, p)| p.r.max(p.g).max(p.b)).max().unwrap_or(0)
}

fn brightest(cut: &Cut, bytes: &[u8], i: usize) -> u8 {
    lit(cut, bytes, i, 0..cut.size.0)
}

#[test]
fn every_gifts_take_runs_as_the_direction_times_it_from_the_gift_wrapped_to_black() {
    use crate::stage::direction::{TAKE_RATE, TAKE_SHAPE, frames, take};
    for (cut, bytes) in gift_takes() {
        let (gift, count, wide) = (cut.gift, cut.frames.len(), cut.size.0);
        // Filmed again whenever the direction's timing moves: every frame it asks, each held one beat of its rate.
        assert_eq!(count, frames(gift), "gift {gift}: the frames filmed");
        assert!((cut.length - count as f32 / TAKE_RATE).abs() < 0.002 && cut.length > take(gift), "gift {gift}: {} s filmed, {} s directed", cut.length, take(gift));
        assert_eq!(wide as f32 / cut.size.1 as f32, TAKE_SHAPE, "gift {gift}: the take's shape");
        for i in [0, count / 3] {
            assert!(brightest(&cut, bytes, i) > 200, "gift {gift} wrapped then coming undone, lit: frame {i}");
            // Its sides are black, so it stands on the black of a window wider than it.
            let sides = lit(&cut, bytes, i, 0..2).max(lit(&cut, bytes, i, wide - 2..wide));
            assert!(sides <= 8, "gift {gift}: frame {i}'s sides at {sides}");
        }
        // Twin: its last frame is black, the gift gone as its words stand.
        assert!(brightest(&cut, bytes, count - 1) <= 8, "gift {gift} ends at {}", brightest(&cut, bytes, count - 1));
    }
}

#[test]
fn a_gifts_still_is_its_takes_first_frame() {
    for ((cut, bytes), still) in gift_takes().into_iter().zip(STILLS) {
        let mut decoder = jpeg_decoder::Decoder::new(still);
        let still = decoder.decode().expect("the still");
        let info = decoder.info().expect("its size");
        assert_eq!((usize::from(info.width), usize::from(info.height), still.len()), (cut.size.0, cut.size.1, 3 * cut.size.0 * cut.size.1), "gift {}", cut.gift);
        // How far a frame lies from the still, in levels a channel: the tap swaps one for the other in place.
        let apart = |i: usize| {
            let frame = decode(&cut, bytes, i).expect("a frame");
            let levels = frame.as_slice().iter().zip(still.chunks_exact(3)).map(|(p, s)| u32::from(p.r.abs_diff(s[0])) + u32::from(p.g.abs_diff(s[1])) + u32::from(p.b.abs_diff(s[2])));
            levels.sum::<u32>() as f32 / still.len() as f32
        };
        assert!(apart(0) < 2.0, "gift {}: its still {} levels from its take's first frame", cut.gift, apart(0));
        // Twin: its lid gone, the take is far from it.
        assert!(apart(cut.frames.len() / 2) > 4.0, "gift {}: {} levels from the take's middle", cut.gift, apart(cut.frames.len() / 2));
    }
}

#[test]
fn a_take_played_once_orders_its_frames_as_they_are_numbered() {
    let (gift, bytes, list) = TAKES[0];
    let take = Cut::read(gift, bytes, list, true).unwrap();
    let count = take.frames.len();
    // A frame far ahead of another is ahead of it, however far: the screen left for a second picks the take up.
    assert_eq!((take.behind(5, 90), take.behind(90, 5)), (Some(85), None));
    assert_eq!(pick(&take, [5, 90].into_iter(), 95), Some(90), "the latest one past");
    assert_eq!(pick(&take, [count - 1].into_iter(), 2), None, "its last frame is not past its third");
    assert!(!kept(&take, 2, 90, &[91, 95], Some(90)), "nor is a frame long past kept as one to come");
    // Twin: the same frames in a loop, where more than half a turn ahead is behind.
    let looped = Cut::read(gift, bytes, list, false).unwrap();
    assert_eq!(looped.behind(90, 5), Some(count - 85));
    assert_eq!(pick(&looped, [count - 1].into_iter(), 2), Some(count - 1));
}

#[test]
fn a_take_plays_once_and_rests_on_its_last_frame() {
    let (gift, bytes, list) = TAKES[2];
    let cut = Cut::read(gift, bytes, list, true).unwrap();
    let last = cut.frames.len() - 1;
    assert_eq!((cut.index(0.0, false), cut.index(cut.length + 5.0, false)), (0, last), "past its end, its last frame");
    assert_eq!(aimed(&cut, cut.length - 0.001, 0.0), vec![last], "nothing aimed at past its end");
    // Twin: the same frames played as a demo come back to their first.
    let looped = Cut::read(gift, bytes, list, false).unwrap();
    assert_eq!(looped.index(looped.length + 0.001, false), 0);
    assert!(aimed(&looped, looped.length - 0.001, 0.0).contains(&0));
}

#[test]
fn a_take_on_a_clock_that_stands_gives_the_very_frame_due() {
    let mut take = takes().into_iter().nth(1).expect("a take");
    let given = |take: &mut Reel, t: f32| {
        let asked = Instant::now();
        while take.held(t).is_none() && asked.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(8));
        }
        take.shown
    };
    // Stepped past half the take, then back: each time the frame due, however long it was waited for.
    for t in [0.1, 1.9, 0.5] {
        assert_eq!(given(&mut take, t), Some(take.cut.index(t, false)), "the frame due at {t} s");
    }
    // A frame decoded for an earlier moment never stands in for the one due.
    take.rest();
    assert!(take.held(0.5).is_none());
    std::thread::sleep(Duration::from_millis(400));
    assert!(take.held(1.0).is_none() && take.shown.is_none(), "the frame of 0.5 s is not given at 1 s");
    assert_eq!(given(&mut take, 1.0), Some(take.cut.index(1.0, false)));
    // Twin: asked on a running clock, the decoders aim past that frame, where the take will be.
    let due = take.cut.index(0.5, false);
    assert!(aimed(&take.cut, 0.5, FIRST_COST).iter().all(|i| *i > due));
}

#[test]
fn every_film_reads_and_each_frame_decodes_at_its_size() {
    for (gift, bytes, list) in FILMS {
        let cut = Cut::read(gift, bytes, list, false).expect("the film's list matches its frames");
        assert!(cut.length > 4.0 && cut.frames.len() > 20, "gift {gift}: {} s, {} frames", cut.length, cut.frames.len());
        for i in [0, cut.frames.len() / 2, cut.frames.len() - 1] {
            assert!(decode(&cut, bytes, i).is_some(), "gift {gift}: frame {i}");
        }
        // Twin: a list that leaves a frame out does not match the file.
        let short: String = list.lines().take(list.lines().count() - 1).map(|l| format!("{l}\n")).collect();
        assert!(Cut::read(gift, bytes, &short, false).is_none());
    }
}

#[test]
fn the_decoder_aims_where_the_film_will_be_and_the_screen_never_goes_back() {
    let (cut, _) = films().remove(0);
    let t = 3.0;
    assert_eq!(aimed(&cut, t, 0.0)[0], cut.index(t, false), "with no cost, the frame due now");
    let ahead = aimed(&cut, t, 0.3)[0];
    assert_eq!(ahead, cut.index(t + 0.3, false), "a frame costing 0.3 s aims at the one due then");
    assert!(cut.after(cut.index(t, false), ahead).is_some_and(|by| by > 0), "twin: past the frame due now");
    // The frame due if it is ready, else the latest past; never one still to come.
    assert_eq!(pick(&cut, [5, 6, 7].into_iter(), 6), Some(6));
    assert_eq!(pick(&cut, [3, 5, 9].into_iter(), 7), Some(5));
    assert_eq!(pick(&cut, [8, 9].into_iter(), 7), None);
}

/// What a screen at 120 Hz saw of `cut` over its whole length, with `decoders` that each take `cost` seconds a frame,
/// aiming ahead by what a frame costs or not: how many frames were late on the tick that first wanted them, by how
/// many frames at most the screen fell behind the film, and how many of the frames it showed were already past.
fn replay(cut: &Cut, cost: f32, decoders: usize, lead: bool) -> (usize, usize, usize, usize) {
    let tick = 1.0 / 120.0;
    let (mut decoded, mut busy): (Vec<usize>, Vec<(usize, f32)>) = (Vec::new(), Vec::new());
    let (mut shown, mut last, mut late, mut changes, mut behind, mut reckoned) = (None, usize::MAX, 0, 0, 0, FIRST_COST);
    let mut stale = 0;
    let mut t = 0.0;
    while t < cut.length {
        t += tick;
        let aim = |reckoned: f32| aimed(cut, t, if lead { reckoned } else { 0.0 });
        // Decoders done by now hand in their frame, kept as the decoders keep it.
        for (frame, _) in busy.iter().filter(|(_, done)| *done <= t) {
            reckoned = 0.7 * reckoned + 0.3 * cost;
            decoded.push(*frame);
        }
        busy.retain(|(_, done)| *done > t);
        let due = cut.index(t, false);
        let past = pick(cut, decoded.iter().copied(), due);
        let wanted = aim(reckoned);
        decoded.retain(|i| kept(cut, *i, due, &wanted, past));
        while busy.len() < decoders {
            let Some(next) = wanted.iter().find(|i| !decoded.contains(i) && busy.iter().all(|(b, _)| b != *i)) else { break };
            busy.push((*next, t + cost));
        }
        if let Some(chosen) = pick(cut, decoded.iter().copied(), due)
            && shown.is_none_or(|s| cut.behind(chosen, s).is_none())
        {
            shown = Some(chosen);
            stale += usize::from(chosen != due);
        }
        if due != last {
            (changes, last) = (changes + 1, due);
            late += usize::from(shown != Some(due));
        }
        let lag = shown.and_then(|s| cut.after(s, due)).unwrap_or(0);
        if lag > behind && std::env::var_os("ONI_REPLAY").is_some() {
            eprintln!("t {t:.2} due {due} shown {shown:?} decoded {decoded:?} busy {busy:?} reckoned {reckoned:.3}");
        }
        behind = behind.max(lag);
        assert!(decoded.len() <= AHEAD + 2, "at most {} frames held: {}", AHEAD + 2, decoded.len());
    }
    (late, changes, behind, stale)
}

#[test]
fn the_player_keeps_the_films_time_however_slow_its_decoders() {
    // Each film's frames as decoded here, timed: printed, never judged, as the machine's load moves them.
    for (cut, bytes) in films().into_iter().chain(gift_takes()) {
        let began = Instant::now();
        let some = (0..cut.frames.len()).step_by(cut.frames.len() / 8).inspect(|i| assert!(decode(&cut, bytes, *i).is_some())).count();
        let kind = if cut.once { "take" } else { "demo" };
        eprintln!("films: gift {}'s {kind}: a frame decodes in {:.0} ms here", cut.gift, began.elapsed().as_secs_f32() * 1000.0 / some as f32);
    }
    for (cut, _) in films() {
        let gift = cut.gift;
        // At this Mac's pace, about 30 ms a frame, two decoders keep every frame on time.
        let (late, changes, _, _) = replay(&cut, 0.03, 2, true);
        assert!(late <= 1, "gift {gift}: {late} of {changes} frames late at 30 ms a frame");
        // Four times slower, a processor a quarter as fast: frames are skipped, the film keeps its time.
        let (late, changes, behind, stale) = replay(&cut, 0.12, 2, true);
        // Twin: a decoder that aims at the frame due now, not where the film will be, shows frames already past.
        let (_, _, behind_now, stale_now) = replay(&cut, 0.12, 2, false);
        eprintln!("films: gift {gift} at 120 ms a frame: {behind} frames behind at most, {stale} shown past, {late} of {changes} skipped; aimed at now: {behind_now} behind, {stale_now} shown past");
        assert!(behind <= 4 && late < changes, "gift {gift}: {behind} frames behind, {late} of {changes} late, at 120 ms a frame");
        assert!(stale_now >= 3 * stale.max(1) && behind_now > behind, "gift {gift}: aimed at now {stale_now} shown past and {behind_now} behind, aimed ahead {stale} and {behind}");
    }
    // A take, 50 frames a second: the same decoders skip more of its frames, and it keeps its time as closely.
    for (cut, _) in gift_takes() {
        let (gift, frame) = (cut.gift, cut.length / cut.frames.len() as f32);
        let (late, changes, _, _) = replay(&cut, 0.03, 2, true);
        assert!(late <= 3, "gift {gift}'s take: {late} of {changes} frames late at 30 ms a frame");
        let (late, _, behind, _) = replay(&cut, 0.12, 2, true);
        // Twin: aimed at the frame due now, it falls further behind.
        let (_, _, behind_now, _) = replay(&cut, 0.12, 2, false);
        eprintln!("films: gift {gift}'s take at 120 ms a frame: {behind} frames behind at most, {late} of {changes} skipped; aimed at now: {behind_now} behind");
        assert!(behind as f32 * frame <= 0.2 && late < changes, "gift {gift}'s take: {behind} frames behind, {late} of {changes} late, at 120 ms a frame");
        assert!(behind_now > behind, "gift {gift}'s take: aimed at now {behind_now} behind, aimed ahead {behind}");
    }
}

#[test]
fn a_film_on_screen_comes_without_holding_the_interface_and_off_screen_holds_nothing() {
    let mut reel = reels().into_iter().next().expect("a film");
    let asked = Instant::now();
    let mut first = None;
    while first.is_none() && asked.elapsed() < Duration::from_secs(10) {
        let t = asked.elapsed().as_secs_f32();
        let call = Instant::now();
        first = reel.at(t, false);
        // The interface asks and is answered at once, whatever the decoders are doing.
        assert!(call.elapsed() < Duration::from_millis(5), "a frame asked takes {:?}", call.elapsed());
        std::thread::sleep(Duration::from_millis(8));
    }
    assert!(first.is_some(), "a frame comes");
    assert!(reel.slots.0.lock().unwrap().decoded.len() <= AHEAD + 2);
    reel.rest();
    std::thread::sleep(Duration::from_millis(100));
    assert!(reel.slots.0.lock().unwrap().decoded.is_empty(), "a film off screen holds no frame");
    // Twin: held still, the frame it holds longest.
    let still = reel.cut.index(0.0, true);
    reel.again();
    let asked = Instant::now();
    while reel.at(0.0, true).is_none() && asked.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(8));
    }
    assert_eq!(reel.shown, Some(still));
}
