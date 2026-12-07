//! `ONI_BENCH=dedust`: a stroke painted in De-dust, its patch waited for, then removed; `ONI_DUST_STROKES=n` paints n at
//! the largest brush, `ONI_DUST_DOTS=1` dots at the hand's, once `ONI_DUST_DURING` (0 to 1) of a frame's own are healed.

use super::*;

/// The stroke's moves, a 1000 Hz mouse's half second; a dot's, a few pixels.
const MOVES: usize = 500;
const DOT_MOVES: usize = 3;

fn strokes() -> usize {
    std::env::var("ONI_DUST_STROKES").ok().and_then(|v| v.parse().ok()).unwrap_or(1).max(1)
}

fn dots() -> bool {
    std::env::var_os("ONI_DUST_DOTS").is_some()
}

fn during() -> f64 {
    std::env::var("ONI_DUST_DURING").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

/// De-dust through its own key, the brush keys and the canvas's painting callbacks; the patch
/// waited for, then the correction removed and the tool left.
pub(super) fn dedust(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let timer = Rc::new(Timer::default());
    let step = Cell::new(0usize);
    let done = RefCell::new(Some(done));
    let lines = RefCell::new(Vec::<String>::new());
    let painted = Cell::new(None::<Instant>);
    // The strokes this bench paints, and when the last of their patches landed: a frame's own strokes
    // may still be healing, which they must not wait behind.
    let hand = RefCell::new(Vec::<oni_settings::id::Id>::new());
    let hand_healed = Cell::new(None::<Duration>);
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(200), move || {
        let timer = &held;
        let Some(ctl) = me.upgrade() else { return timer.stop() };
        let Some(w) = ctl.window() else { return };
        let (d, c) = (w.global::<crate::Dedust>(), w.global::<crate::Canvas>());
        let settings = || ctl.state.borrow().store().settings().clone();
        let corrections = || settings().corrections;
        let made = |c: &oni_settings::frame::Correction| crate::patches::made(&crate::patches::caches(), &settings(), c);
        let n = step.get();
        step.set(n + 1);
        match n {
            0 => {
                if ctl.state.borrow().renders() < 1 || ctl.state.borrow().placed().is_none() {
                    step.set(0);
                    return;
                }
                ctl.act(crate::Act::Correction);
                for _ in 0..if dots() { 0 } else if strokes() > 1 { 40 } else { 2 } {
                    ctl.act(crate::Act::BiggerBrush);
                }
            }
            1 => {
                // A frame holding strokes without patches is painted on while they are being made.
                let own = corrections();
                let landed = own.iter().filter(|c| made(c)).count();
                if landed < own.len() && (!ctl.state.borrow().healing() || (landed as f64) < during() * own.len() as f64) {
                    step.set(1);
                    return;
                }
                if !own.is_empty() {
                    lines.borrow_mut().push(format!("{landed} of the frame's {} patches made", own.len()));
                }
                lines.borrow_mut().push(format!("painting {}, brush {}", c.get_painting(), d.get_readout()));
                let before: Vec<oni_settings::id::Id> = corrections().iter().map(|c| c.id).collect();
                // Short strokes across the frame shown, the first in its middle.
                let n = strokes();
                let mut each = 0.0;
                for s in 0..n {
                    let (fx, fy) = if n == 1 { (0.4, 0.45) } else { (0.1 + 0.7 * (s % 6) as f32 / 5.0, 0.15 + 0.6 * (s / 6 % 6) as f32 / 5.0) };
                    let (x, y) = (c.get_frame_x() + c.get_frame_width() * fx, c.get_frame_y() + c.get_frame_height() * fy);
                    // Moves a point apart, as a 1000 Hz mouse sends them: each one's cost on the hand's thread.
                    c.invoke_paint_start(x, y);
                    let moved = Instant::now();
                    let moves = if dots() { DOT_MOVES } else { MOVES };
                    for k in 1..=moves {
                        if dots() {
                            c.invoke_paint_move(x + k as f32 * 0.5, y);
                        } else {
                            c.invoke_paint_move(x + k as f32 * 0.25 / n as f32, y + (k as f32 * 0.05).sin() * 4.0);
                        }
                    }
                    each = moved.elapsed().as_secs_f64() * 1e6 / moves as f64;
                    c.invoke_paint_end();
                }
                lines.borrow_mut().push(format!("{} moves: {each:.1} us each on the hand's thread", if dots() { DOT_MOVES } else { MOVES }));
                painted.set(Some(Instant::now()));
                let list = corrections();
                *hand.borrow_mut() = list.iter().map(|c| c.id).filter(|id| !before.contains(id)).collect();
                lines.borrow_mut().push(format!(
                    "{} correction, radius {:.0}, {} points, marks {}",
                    list.len(),
                    list.first().map_or(0.0, |c| c.radius),
                    list.first().map_or(0, |c| c.stroke.len()),
                    c.get_marks().row_count(),
                ));
            }
            2 => {
                let list = corrections();
                if list.is_empty() {
                    return finish(timer, &done, &lines, "no correction to wait on");
                }
                let healed = |id: &oni_settings::id::Id| list.iter().any(|c| c.id == *id && made(c));
                if hand_healed.get().is_none() && hand.borrow().iter().all(healed) {
                    hand_healed.set(painted.get().map(|t| t.elapsed()));
                }
                if !list.iter().all(|c| healed(&c.id)) {
                    if painted.get().is_some_and(|t| t.elapsed() > Duration::from_secs(120)) {
                        return finish(timer, &done, &lines, "the patch never came");
                    }
                    step.set(2);
                    return;
                }
                let row = d.get_rows().row_data(0);
                // The row's reminder of the dust lands beside the patch.
                if row.as_ref().is_some_and(|r| r.original.size().width == 0) && painted.get().is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
                    step.set(2);
                    return;
                }
                lines.borrow_mut().push(format!(
                    "the hand's {} patches {:.0} ms after the strokes; {} patches and reminder {:.0} ms after; row {:?}, pending {:?}, reminder {:?}",
                    hand.borrow().len(),
                    hand_healed.get().map_or(0.0, |t| t.as_secs_f64() * 1000.0),
                    list.len(),
                    painted.get().map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0),
                    row.as_ref().map(|r| r.label.to_string()),
                    row.as_ref().map(|r| r.pending),
                    row.as_ref().map(|r| (r.original.size().width, r.original.size().height))
                ));
            }
            3 => {
                let (first, before) = (corrections().first().cloned(), settings());
                for _ in 0..corrections().len() {
                    d.invoke_remove(0);
                }
                let gone = first.is_some_and(|c| !crate::patches::made(&crate::patches::caches(), &before, &c));
                lines.borrow_mut().push(format!("removed: {} corrections left, patch gone {gone}", corrections().len()));
                ctl.act(crate::Act::Correction);
                lines.borrow_mut().push(format!("left De-dust: painting {}", c.get_painting()));
                ctl.flush();
                finish(timer, &done, &lines, "done");
            }
            _ => {}
        }
    });
}

/// Auto De-dust through the tab's two keys: a reading, its dust removed, every patch waited for, a second
/// reading over the patches, then every correction taken back and the tool left. `ONI_SHOTS` takes the window
/// off as `<language>-dedust-detect.jpg` once the reading shows, `<language>-dedust-removed.jpg` once its patches do and
/// `<language>-dedust-tile.jpg` with the first tile under the hand; `ONI_DUST_SENSITIVITY` (0 to 1) reads that far in.
pub(super) fn autodust(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let timer = Rc::new(Timer::default());
    let step = Cell::new(0usize);
    let done = RefCell::new(Some(done));
    let lines = RefCell::new(Vec::<String>::new());
    let since = Cell::new(Instant::now());
    let shots = std::env::var_os("ONI_SHOTS").map(std::path::PathBuf::from);
    let shown = Cell::new(None::<Instant>);
    let removed = Cell::new(false);
    let asked = std::env::var("ONI_DUST_SENSITIVITY").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(100), move || {
        let timer = &held;
        let Some(ctl) = me.upgrade() else { return timer.stop() };
        let Some(w) = ctl.window() else { return };
        let (d, c) = (w.global::<crate::Dedust>(), w.global::<crate::Canvas>());
        let settings = || ctl.state.borrow().store().settings().clone();
        let corrections = || settings().corrections;
        let n = step.get();
        step.set(n + 1);
        let waited = since.get().elapsed() > Duration::from_secs(120);
        match n {
            0 => {
                // `ONI_DUST_EARLY`: the key pressed as soon as the tool opens, the frame still decoding.
                let early = std::env::var_os("ONI_DUST_EARLY").is_some();
                if !early && (ctl.state.borrow().renders() < 1 || ctl.state.borrow().placed().is_none()) {
                    step.set(0);
                    return;
                }
                ctl.act(crate::Act::Correction);
                if !c.get_painting() {
                    step.set(0);
                    return;
                }
                lines.borrow_mut().push(format!("key pressed after {} renders", ctl.state.borrow().renders()));
                since.set(Instant::now());
                d.invoke_detect();
            }
            1 | 4 => {
                if waited {
                    return finish(timer, &done, &lines, "the reading never came");
                }
                if !d.get_found_shown() {
                    step.set(n);
                    return;
                }
                if n == 1 && asked > 0.0 && shown.get().is_none() {
                    d.invoke_sensitivity_press(false);
                    // The drag moves the knob by its share of the track, from where it stood.
                    d.invoke_sensitivity_drag((asked - d.get_sensitivity()) * 300.0, 300.0, false);
                    d.invoke_sensitivity_release();
                }
                if n == 1 && !shot(&w, shots.as_deref(), "dedust-detect", &shown) {
                    step.set(n);
                    return;
                }
                lines.borrow_mut().push(format!(
                    "reading {} ms: {} dust, {:?}, veil {}, mask {:?}, rings {}",
                    since.get().elapsed().as_millis(),
                    d.get_found(),
                    d.get_found_note().to_string(),
                    c.get_dust_shown(),
                    (c.get_dust_mask().size().width, c.get_dust_mask().size().height),
                    c.get_dust_marks().row_count(),
                ));
                if n == 1 && shots.is_none() {
                    // The slider along its track, each step's cost on the hand's thread, then back at rest.
                    d.invoke_sensitivity_press(false);
                    for at in [0.25f32, 0.5, 0.75, 1.0, 0.0] {
                        let moved = Instant::now();
                        d.invoke_sensitivity_drag(at * 300.0, 300.0, false);
                        lines.borrow_mut().push(format!("sensitivity {:.0} %: {} dust, {} us on the hand's thread", at * 100.0, d.get_found(), moved.elapsed().as_micros()));
                    }
                    d.invoke_sensitivity_release();
                }
                if n == 4 {
                    for _ in 0..corrections().len() {
                        d.invoke_remove(0);
                    }
                    lines.borrow_mut().push(format!("taken back: {} corrections, veil {}", corrections().len(), c.get_dust_shown()));
                    ctl.act(crate::Act::Correction);
                    ctl.flush();
                    finish(timer, &done, &lines, "done");
                }
            }
            2 => {
                since.set(Instant::now());
                d.invoke_remove_found();
                let list = corrections();
                lines.borrow_mut().push(format!(
                    "removed: {} corrections, radii {:?}, points {:?}, veil {}",
                    list.len(),
                    list.iter().map(|c| c.radius.round()).collect::<Vec<_>>(),
                    list.iter().map(|c| c.stroke.len()).collect::<Vec<_>>(),
                    c.get_dust_shown(),
                ));
            }
            3 => {
                if waited {
                    return finish(timer, &done, &lines, "the patches never came");
                }
                if !corrections().iter().all(|c| crate::patches::made(&crate::patches::caches(), &settings(), c))
                    || (!removed.get() && !shot(&w, shots.as_deref(), "dedust-removed", &shown))
                {
                    step.set(3);
                    return;
                }
                removed.set(true);
                if shots.is_some() && d.get_hovered_row() != 0 {
                    d.set_hovered_row(0);
                    d.invoke_shown(0);
                }
                if !shot(&w, shots.as_deref(), "dedust-tile", &shown) {
                    step.set(3);
                    return;
                }
                d.set_hovered_row(-1);
                d.invoke_shown(-1);
                lines.borrow_mut().push(format!("{} patches {} ms after the key", corrections().len(), since.get().elapsed().as_millis()));
                since.set(Instant::now());
                d.invoke_detect();
            }
            _ => {}
        }
    });
}

/// The window taken off into `folder` once it has shown its state for `SHOT_SETTLE`; true once taken, or with no folder.
pub(super) fn shot(w: &crate::MainWindow, folder: Option<&std::path::Path>, name: &str, shown: &Cell<Option<Instant>>) -> bool {
    let Some(folder) = folder else { return true };
    let since = shown.get().unwrap_or_else(Instant::now);
    shown.set(Some(since));
    if since.elapsed() < SHOT_SETTLE {
        return false;
    }
    shown.set(None);
    let language = format!("{}{}", oni_i18n::current().key(), if crate::appearance::light() { "-light" } else { "" });
    let taken = w.window().take_snapshot().ok().and_then(|s| crate::thumbnails::jpeg(s.as_bytes(), s.width() as usize, s.height() as usize));
    if let Some(data) = taken {
        let _ = std::fs::write(folder.join(format!("{language}-{name}.jpg")), data);
    }
    true
}

/// What a state is given to draw and settle before it is taken.
const SHOT_SETTLE: Duration = Duration::from_millis(1500);

pub(super) fn finish(timer: &Timer, done: &RefCell<Option<impl FnOnce(String)>>, lines: &RefCell<Vec<String>>, last: &str) {
    timer.stop();
    if let Some(done) = done.borrow_mut().take() {
        done(format!("bench, dedust:\n{}\n{last}", lines.borrow().join("\n")));
    }
}
