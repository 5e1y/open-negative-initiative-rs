//! `ONI_BENCH=archive`: the gallery at a laptop's size, every folder of the column unfolded, the roll `ONI_ROLL` names
//! picked, then the Projects tab on its first project, then the archive filtered on Gold, each taken off the window into
//! `ONI_SHOTS` as `<language>-archive.jpg`, `<language>-projects.jpg` and `<language>-gold.jpg`; `ONI_ARCHIVE_SMALLER=1`
//! steps the gallery to its next smaller thumbnails first.

use super::*;

/// The window the archive is taken in, a laptop's.
const LAPTOP: (f32, f32) = (1440.0, 900.0);
/// A folder's row in the column; a roll's is 1.
const FOLDER: i32 = 0;
/// A project's row on the Projects tab.
const PROJECT: i32 = 1;
/// The filter's Gold, as the column's medal picker numbers it.
const GOLD: i32 = 1;

pub(super) fn archive(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let shots = std::env::var_os("ONI_SHOTS").map(std::path::PathBuf::from);
    let roll = std::env::var("ONI_ROLL").unwrap_or_default();
    let timer = Rc::new(Timer::default());
    let phase = Cell::new(0);
    let shown = Cell::new(None::<Instant>);
    // Each folder's unfolding asks and the tick of its last, as a fold asked before its rows are laid is lost.
    let unfolded = RefCell::new(std::collections::HashMap::<String, (u32, u32)>::new());
    let ticks = Cell::new(0u32);
    let smaller = std::env::var_os("ONI_ARCHIVE_SMALLER").is_some();
    let done = RefCell::new(Some(done));
    let started = Instant::now();
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(100), move || {
        let Some(ctl) = me.upgrade() else { return held.stop() };
        let Some(w) = ctl.window() else { return };
        let finish = |text: String| {
            held.stop();
            if let Some(done) = done.borrow_mut().take() {
                done(text);
            }
        };
        if started.elapsed() > LOADING {
            return finish(format!("archive: stuck at phase {}", phase.get()));
        }
        let lib = w.global::<crate::Library>();
        // A shot waits on every load the status bar shows, the thumbnails included.
        let resting = ctl.state.borrow().load_bar().is_none();
        match phase.get() {
            0 if ctl.state.borrow().read_done() => {
                let (width, height) = crate::starter::asked_size().unwrap_or(LAPTOP);
                w.window().set_size(slint::LogicalSize::new(width, height));
                phase.set(1);
            }
            1 if w.global::<crate::Preparing>().get_shown() => ctl.act(crate::Act::LeaveRoll),
            1 if !w.global::<crate::App>().get_gallery() => ctl.act(crate::Act::ToggleMode),
            1 => phase.set(2),
            2 => {
                if let Some(row) = lib.get_rows().iter().find(|r| r.title.as_str() == roll) {
                    lib.invoke_row_clicked(row.index, false, false);
                    if smaller {
                        ctl.act(crate::Act::Smaller);
                    }
                    phase.set(3);
                }
            }
            // One folder unfolded a tick, each asked again a second later while it stays folded, three times at most.
            3 => {
                ticks.set(ticks.get() + 1);
                let now = ticks.get();
                let due = lib.get_rows().iter().find(|r| {
                    r.kind == FOLDER && !r.expanded && unfolded.borrow().get(r.title.as_str()).is_none_or(|&(asks, at)| asks < 3 && now - at > 10)
                });
                match due {
                    Some(row) => {
                        let mut asked = unfolded.borrow_mut();
                        let entry = asked.entry(row.title.to_string()).or_insert((0, now));
                        *entry = (entry.0 + 1, now);
                        lib.invoke_row_folded(row.index);
                    }
                    None if unfolded.borrow().values().all(|&(_, at)| now - at > 10) => phase.set(4),
                    None => {}
                }
            }
            // The roll's first photo picked, so the column shows the roll.
            4 => {
                if let Some(first) = lib.get_tiles().iter().map(|t| t.index).min() {
                    lib.invoke_tile_clicked(first, false, false);
                    phase.set(5);
                }
            }
            5 if resting && super::dedust::shot(&w, shots.as_deref(), "archive", &shown) => {
                lib.set_surface(1);
                lib.invoke_surface_picked(1);
                phase.set(6);
            }
            6 => {
                if let Some(row) = lib.get_project_rows().iter().find(|r| r.kind == PROJECT) {
                    lib.invoke_project_row_clicked(row.index, false, false);
                    phase.set(7);
                }
            }
            7 if resting && super::dedust::shot(&w, shots.as_deref(), "projects", &shown) => {
                lib.set_surface(0);
                lib.invoke_surface_picked(0);
                lib.invoke_filter_picked(GOLD);
                phase.set(8);
            }
            // The first Gold photo picked, so the column keeps the roll.
            8 => {
                if let Some(first) = lib.get_tiles().iter().map(|t| t.index).min() {
                    lib.invoke_tile_clicked(first, false, false);
                    phase.set(9);
                }
            }
            9 if resting && super::dedust::shot(&w, shots.as_deref(), "gold", &shown) => {
                lib.invoke_filter_picked(0);
                finish("archive: taken".into());
            }
            _ => {}
        }
    });
}
