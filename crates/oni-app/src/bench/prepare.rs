//! `ONI_BENCH=prepare`: the roll prepared through its steps, measured, landed and undone.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Prep {
    Loading,
    Picked,
    Entering,
    Window,
    Measuring,
    Landed,
}

/// The window step's index, as the panel holds it.
fn window_step() -> i32 {
    i32::try_from(crate::app::prepare::Step::Window.index()).unwrap_or_default()
}

/// The panel's step key, at the footer's trailing end.
pub(super) fn action_key(p: &crate::Preparing) -> slint::LogicalPosition {
    slint::LogicalPosition::new(p.get_footer_x() + p.get_footer_width() - 12.0, p.get_footer_y() + p.get_footer_height() / 2.0)
}

pub(super) fn prepare(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let timer = Rc::new(Timer::default());
    let phase = Cell::new(Prep::Loading);
    let done = RefCell::new(Some(done));
    let lines = RefCell::new(Vec::<String>::new());
    let started = Instant::now();
    let since = Cell::new(Instant::now());
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let timer = &held;
        let Some(ctl) = me.upgrade() else { return timer.stop() };
        let Some(w) = ctl.window() else { return };
        let p = w.global::<crate::Preparing>();
        let lib = w.global::<crate::Library>();
        let finish = |text: String| {
            timer.stop();
            if let Some(done) = done.borrow_mut().take() {
                done(format!("bench, prepare:\n{}\n{text}", lines.borrow().join("\n")));
            }
        };
        let note = |what: String| {
            lines.borrow_mut().push(format!("{what}: {:.0} ms", since.get().elapsed().as_secs_f64() * 1000.0));
            since.set(Instant::now());
        };
        let stuck = |what: &str| since.get().elapsed() > Duration::from_secs(120) && { finish(format!("prepare: stuck {what} at step {}", p.get_step())); true };
        match phase.get() {
            Prep::Loading => {
                // A support with no photo left open starts on the gallery, once its folder is read.
                let gallery = w.global::<crate::App>().get_gallery();
                if ctl.state.borrow().renders() >= 1 || (gallery && ctl.state.borrow().read_done()) {
                    if !gallery {
                        ctl.act(crate::Act::ToggleMode);
                    }
                    since.set(Instant::now());
                    phase.set(Prep::Picked);
                } else if started.elapsed() > LOADING {
                    finish("prepare: no frame rendered".into());
                }
            }
            Prep::Picked => {
                let Some(t) = tile(&w, 0).filter(|_| lib.get_grid_x() > 0.0) else { return };
                click_at(&w, slint::LogicalPosition::new(lib.get_grid_x() + t.x + t.width / 2.0, lib.get_grid_y() + t.y - lib.get_scroll() + t.height / 2.0));
                w.global::<crate::App>().invoke_menu(crate::Act::PrepareRoll);
                phase.set(Prep::Entering);
            }
            Prep::Entering => {
                if p.get_shown() && ctl.state.borrow().prepare.read_whole() {
                    note(format!("{} frames entered and read", p.get_cells().row_count()));
                    phase.set(Prep::Window);
                } else {
                    stuck("entering");
                }
            }
            Prep::Window => {
                if p.get_step() != window_step() {
                    stuck("reaching the window");
                    return;
                }
                lines.borrow_mut().push(p.get_action_title().to_string());
                since.set(Instant::now());
                click_at(&w, action_key(&p));
                phase.set(Prep::Measuring);
            }
            Prep::Measuring => {
                if !p.get_shown() {
                    let app = w.global::<crate::App>();
                    note(format!("measured and landed, the editor {}", if app.get_gallery() { "not open" } else { "open" }));
                    phase.set(Prep::Landed);
                } else if !stuck("measuring") && w.global::<crate::Advice>().get_shown() {
                    finish(format!("prepare: {}", w.global::<crate::Advice>().get_message()));
                }
            }
            Prep::Landed => {
                ctl.act(crate::Act::ToggleMode);
                let label = w.global::<crate::Menus>().get_titles().undo.to_string();
                // Taken back, so the test copy reads its own measure again.
                ctl.act(crate::Act::Undo);
                let advice = w.global::<crate::Advice>();
                let said = if advice.get_shown() { format!(", told: {}", advice.get_message()) } else { String::new() };
                finish(format!("prepare: {label} landed and undone in {:.1} s, no failure{said}", started.elapsed().as_secs_f64()));
            }
        }
    });
}

/// `ONI_BENCH=digital-roll`: the folder's roll prepared as Digital from the gallery's column, each stage timed from the
/// press, the editor walked by its arrow as the gallery draws, then every photo picked; BLOCKED lies beside them.
pub(super) fn digital_roll(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    const WALKS: u32 = 30;
    const BURST: u32 = 8;
    let timer = Rc::new(Timer::default());
    let (phase, before) = (Cell::new(0), Cell::new(0));
    let (pressed, since) = (Cell::new(Instant::now()), Cell::new(Instant::now()));
    let lines = RefCell::new(Vec::<String>::new());
    let done = RefCell::new(Some(done));
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(20), move || {
        let timer = &held;
        let Some(ctl) = me.upgrade() else { return timer.stop() };
        let Some(w) = ctl.window() else { return };
        let (p, lib) = (w.global::<crate::Preparing>(), w.global::<crate::Library>());
        let note = |what: &str| {
            let line = format!("{what}: {:.0} ms", pressed.get().elapsed().as_secs_f64() * 1000.0);
            crate::timing::line(&format!("digital-roll · {line}"));
            lines.borrow_mut().push(line);
        };
        let finish = |text: String| {
            timer.stop();
            if let Some(done) = done.borrow_mut().take() {
                done(format!("bench, digital-roll:\n{}\n{text}", lines.borrow().join("\n")));
            }
        };
        if since.get().elapsed() > Duration::from_secs(1800) {
            return finish(format!("digital-roll: stuck at {}", phase.get()));
        }
        match phase.get() {
            0 if ctl.state.borrow().read_done() => {
                crate::timing::line(&format!("digital-roll · the folder read, {} photos", ctl.state.borrow().order().len()));
                // At the screen's size, as a small window never reads past the preview.
                maximise(&w);
                if !w.global::<crate::App>().get_gallery() {
                    ctl.act(crate::Act::ToggleMode);
                }
                lib.invoke_tile_clicked(0, false, false);
                phase.set(1);
            }
            // The pick waits for the roll's frames read, as the first one's lays the film it names.
            1 if p.get_staged() && ctl.state.borrow().prepare.read_whole() => {
                p.invoke_film_picked(3);
                before.set(ctl.state.borrow().rolls_prepared());
                let photos = ctl.state.borrow().order().len();
                pressed.set(Instant::now());
                p.invoke_prepare_roll();
                note(&format!("{photos} photos, the hand given back"));
                phase.set(2);
                since.set(Instant::now());
            }
            2 if ctl.state.borrow().rolls_prepared() > before.get() => {
                note("the roll written");
                phase.set(3);
                since.set(Instant::now());
            }
            // A hand looking at each photo a second, then a quick run of presses.
            3.. if since.get().elapsed() > Duration::from_millis(if phase.get() < 3 + WALKS { 1200 } else { 150 }) => {
                if phase.get() == 3 + WALKS + BURST {
                    ctl.act(crate::Act::ToggleMode);
                    let at = Instant::now();
                    ctl.act(crate::Act::SelectAll);
                    let line = format!("every photo picked: {:.0} ms", at.elapsed().as_secs_f64() * 1000.0);
                    crate::timing::line(&format!("digital-roll · {line}"));
                    lines.borrow_mut().push(line);
                    return finish(format!("digital-roll: walked {} photos, {} picked", WALKS + BURST, ctl.state.borrow().picked().len()));
                }
                let text: slint::SharedString = slint::platform::Key::RightArrow.into();
                w.window().dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
                w.window().dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
                phase.set(phase.get() + 1);
                since.set(Instant::now());
            }
            _ => {}
        }
    });
}

