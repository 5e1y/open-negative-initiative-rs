//! `ONI_BENCH=screens`: the main screens at the smallest window, or `ONI_WINDOW`'s, each taken off the window into
//! `ONI_SHOTS` as `<language>-<screen>.jpg` (`<language>-light-<screen>.jpg` in the light appearance): the editor's three panes and De-dust, the export, Settings and its
//! Automatic Modes, the gallery, Select Film Stock, Prepare the Roll with its measuring window, then a contact sheet's export, for the eye to judge a face or a language.

use super::*;

/// The window the checks of width hold the interface to, in points.
const SMALLEST: (f32, f32) = (1100.0, 680.0);
/// The photos a contact sheet is taken on, the gallery's first ones.
const SHEET: usize = 10;
/// A place on the main screen, below its menu bar.
const MAIN_SCREEN: (f32, f32) = (80.0, 120.0);
/// What a screen is given to lay out and settle before it is taken.
const SETTLE: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy)]
enum Shot {
    Colour,
    Roll,
    Details,
    Dedust,
    Export,
    Settings,
    AutoModes,
    Gallery,
    Stocks,
    Prepare,
    Film,
    Window,
    Pick,
    Sheet,
    Compare,
}

const SHOTS: [Shot; 15] = [
    Shot::Colour,
    Shot::Compare,
    Shot::Pick,
    Shot::Roll,
    Shot::Details,
    Shot::Dedust,
    Shot::Export,
    Shot::Settings,
    Shot::AutoModes,
    Shot::Gallery,
    Shot::Stocks,
    Shot::Prepare,
    Shot::Film,
    Shot::Window,
    Shot::Sheet,
];


/// Settings' Automatic Modes page, by the section number its page keeps.
const AUTO_MODES: i32 = 6;

impl Shot {
    fn name(self) -> &'static str {
        match self {
            Shot::Colour => "colour",
            Shot::Roll => "roll",
            Shot::Details => "details",
            Shot::Dedust => "dedust",
            Shot::Export => "export",
            Shot::Settings => "settings",
            Shot::AutoModes => "settings-automatic-modes",
            Shot::Gallery => "gallery",
            Shot::Stocks => "stocks",
            Shot::Prepare => "prepare",
            Shot::Film => "prepare-film",
            Shot::Window => "prepare-window",
            Shot::Pick => "colour-pick",
            Shot::Sheet => "export-sheet",
            Shot::Compare => "compare",
        }
    }

    /// The screen brought up from the one before it.
    fn show(self, ctl: &Rc<Ctl>, w: &crate::MainWindow) {
        let tab = |tab: crate::PanelTab| {
            let panel = w.global::<crate::PanelState>();
            panel.set_tab(tab);
            panel.invoke_tab_picked(tab);
        };
        match self {
            Shot::Colour => tab(crate::PanelTab::Color),
            Shot::Compare => ctl.act(crate::Act::Compare),
            // Compare's key again leaves it; then Film Base unfolded on its key, pressed, the loupe over the picture's lower edge,
            // where a scan holds its bare film.
            Shot::Pick => {
                ctl.act(crate::Act::Compare);
                w.global::<crate::PanelState>().invoke_base_fold_toggled(false);
                w.global::<crate::PanelState>().invoke_base_arm_toggled();
                let c = w.global::<crate::Canvas>();
                c.invoke_base_hover(c.get_picture_x() + c.get_picture_width() * 0.5, c.get_picture_y() + c.get_picture_height() * 0.97, true);
            }
            Shot::Roll => tab(crate::PanelTab::Roll),
            Shot::Details => tab(crate::PanelTab::Details),
            Shot::Dedust => ctl.act(crate::Act::Correction),
            // De-dust's key again leaves the tool for the panel before it, as the hand does.
            Shot::Export => {
                ctl.act(crate::Act::Correction);
                ctl.act(crate::Act::Export);
            }
            Shot::Settings => {
                ctl.leave_export();
                ctl.act(crate::Act::Settings);
            }
            Shot::AutoModes => w.global::<crate::AppSettings>().set_section(AUTO_MODES),
            Shot::Gallery => {
                w.global::<crate::AppSettings>().set_shown(false);
                ctl.act(crate::Act::ToggleMode);
            }
            // Back in the gallery, its first photos picked and exported on one sheet.
            Shot::Sheet => {
                ctl.act(crate::Act::LeaveRoll);
                let lib = w.global::<crate::Library>();
                for (i, t) in first_tiles(w).iter().take(SHEET).enumerate() {
                    lib.invoke_tile_clicked(t.index, i > 0, false);
                }
                ctl.act(crate::Act::Export);
                w.global::<crate::Exporting>().invoke_sheet_set(true);
            }
            Shot::Stocks => ctl.act(crate::Act::SelectRollType),
            // The gallery's first photo picked, so the column prepares that photo's roll.
            Shot::Prepare => {
                w.global::<crate::Stocks>().invoke_chosen(-1);
                if let Some(first) = first_tiles(w).first() {
                    w.global::<crate::Library>().invoke_tile_clicked(first.index, false, false);
                }
                ctl.act(crate::Act::PrepareRoll);
            }
            Shot::Film => {
                let film = i32::try_from(crate::app::prepare::Step::Film.index()).unwrap_or_default();
                w.global::<crate::Preparing>().invoke_step_picked(film);
            }
            Shot::Window => {
                let window = i32::try_from(crate::app::prepare::Step::Window.index()).unwrap_or_default();
                w.global::<crate::Preparing>().invoke_step_picked(window);
            }
        }
    }
}

/// The gallery's photos in their order, its contact sheets left out.
fn first_tiles(w: &crate::MainWindow) -> Vec<crate::Tile> {
    let mut tiles: Vec<_> = crate::app::tiles(w).into_iter().filter(|t| !t.caption.contains("contact sheet")).collect();
    tiles.sort_by_key(|t| t.index);
    tiles
}

pub(super) fn screens(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let folder = std::env::var_os("ONI_SHOTS").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let language = format!("{}{}", oni_i18n::current().key(), if crate::appearance::light() { "-light" } else { "" });
    let timer = Rc::new(Timer::default());
    let next = Cell::new(None::<usize>);
    let moved = Cell::new(false);
    let since = Cell::new(Instant::now());
    let written = RefCell::new(Vec::<String>::new());
    let done = RefCell::new(Some(done));
    let started = Instant::now();
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let Some(ctl) = me.upgrade() else { return held.stop() };
        let Some(w) = ctl.window() else { return };
        let finish = |text: String| {
            held.stop();
            if let Some(done) = done.borrow_mut().take() {
                done(text);
            }
        };
        // On the main screen from the start, so the shots take its scale whatever screen the hand works on.
        if !moved.replace(true) {
            w.window().set_position(slint::LogicalPosition::new(MAIN_SCREEN.0, MAIN_SCREEN.1));
        }
        let Some(at) = next.get() else {
            if ctl.state.borrow().renders() >= 1 && ctl.state.borrow().placed().is_some() {
                let (width, height) = crate::starter::asked_size().unwrap_or(SMALLEST);
                w.window().set_size(slint::LogicalSize::new(width, height));
                // `ONI_STOCK` picks a stock by its key in the open photo's menu, as a hand does.
                let key = std::env::var("ONI_STOCK").ok();
                if let Some(i) = oni_settings::film::stocks().iter().position(|k| Some(k.id) == key.as_deref()) {
                    w.global::<crate::Stocks>().invoke_picked(i32::try_from(i).unwrap_or_default());
                }
                SHOTS[0].show(&ctl, &w);
                next.set(Some(0));
                since.set(Instant::now());
            } else if started.elapsed() > LOADING {
                finish("screens: no frame rendered".into());
            }
            return;
        };
        // A shot waits on every load the status bar shows, full resolution included, for 20 s at most.
        let loading = ctl.state.borrow().load_bar().is_some() && since.get().elapsed() < Duration::from_secs(20);
        if since.get().elapsed() < SETTLE || loading {
            return;
        }
        let shot = SHOTS[at];
        let path = folder.join(format!("{language}-{}.jpg", shot.name()));
        let taken = w.window().take_snapshot().ok().and_then(|s| crate::thumbnails::jpeg(s.as_bytes(), s.width() as usize, s.height() as usize));
        match taken.map(|data| std::fs::write(&path, data)) {
            Some(Ok(())) => written.borrow_mut().push(shot.name().into()),
            _ => written.borrow_mut().push(format!("{} not taken", shot.name())),
        }
        if at + 1 == SHOTS.len() {
            return finish(format!("screens ({language}): {}", written.borrow().join(", ")));
        }
        SHOTS[at + 1].show(&ctl, &w);
        next.set(Some(at + 1));
        since.set(Instant::now());
    });
}

/// The window the film step is taken in, a laptop's, so the sidebar reads as the eye sees it.
const LAPTOP: (f32, f32) = (1440.0, 900.0);

/// `ONI_BENCH=film-step`: the gallery on the roll named, its first photo picked, Prepare's film step laid in the sidebar
/// on a DSLR scan, taken off the window into `ONI_SHOTS` as `<language>-gallery-film-step.jpg`.
pub(super) fn film_step(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let folder = std::env::var_os("ONI_SHOTS").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let language = format!("{}{}", oni_i18n::current().key(), if crate::appearance::light() { "-light" } else { "" });
    let timer = Rc::new(Timer::default());
    let phase = Cell::new(0);
    let since = Cell::new(Instant::now());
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
            return finish(format!("film-step: stuck at phase {}", phase.get()));
        }
        let p = w.global::<crate::Preparing>();
        match phase.get() {
            // The roll read, its first photo asked open: a roll never prepared keeps the gallery, a notice saying so.
            0 if ctl.state.borrow().read_done() => {
                w.window().set_size(slint::LogicalSize::new(LAPTOP.0, LAPTOP.1));
                phase.set(1);
            }
            1 if p.get_shown() => ctl.act(crate::Act::LeaveRoll),
            1 if !w.global::<crate::App>().get_gallery() => ctl.act(crate::Act::ToggleMode),
            1 => {
                if let Some(first) = w.global::<crate::Library>().get_tiles().iter().map(|t| t.index).min() {
                    w.global::<crate::Library>().invoke_tile_clicked(first, false, false);
                    phase.set(2);
                }
            }
            // A roll scanned with a camera: the step's every section shows; `ONI_FILM` names another film type by its
            // sidecar word (`digital`), `ONI_STOCK` a stock by its key.
            2 if p.get_staged() && ctl.state.borrow().prepare.read_whole() => {
                let named = std::env::var("ONI_FILM").ok();
                if let Some(i) = oni_settings::ConversionMode::ALL.iter().position(|m| Some(m.raw_value()) == named.as_deref()) {
                    p.invoke_film_picked(i32::try_from(i).unwrap_or_default());
                }
                let key = std::env::var("ONI_STOCK").ok();
                if let Some(i) = oni_settings::film::stocks().iter().position(|k| Some(k.id) == key.as_deref()) {
                    w.global::<crate::Library>().invoke_select_roll_type();
                    w.global::<crate::Stocks>().invoke_chosen(i32::try_from(i).unwrap_or_default());
                }
                // `ONI_CAPTURE` names what the roll was digitised with by its tab: 0 Scanner, 1 DSLR Scan, 2 RGB Passes.
                let capture = std::env::var("ONI_CAPTURE").ok().and_then(|c| c.parse().ok()).unwrap_or(1);
                p.set_capture(capture);
                p.invoke_capture_picked(capture);
                since.set(Instant::now());
                phase.set(3);
            }
            3 if since.get().elapsed() >= SETTLE => {
                let path = folder.join(format!("{language}-gallery-film-step.jpg"));
                let taken = w.window().take_snapshot().ok().and_then(|s| crate::thumbnails::jpeg(s.as_bytes(), s.width() as usize, s.height() as usize));
                let written = taken.map(|data| std::fs::write(&path, data));
                let told = format!("film-step ({language}): {}", if matches!(written, Some(Ok(()))) { "taken" } else { "not taken" });
                if std::env::var_os("ONI_PREPARE").is_none() {
                    return finish(told);
                }
                // `ONI_PREPARE` goes on as a hand does: PREPARE ROLL, the window's key, then Skip on the film base.
                p.invoke_prepare_roll();
                since.set(Instant::now());
                phase.set(4);
            }
            4 if since.get().elapsed() >= SETTLE && p.get_shown() && !p.get_measuring() && p.get_action_enabled() => {
                p.invoke_advance();
                since.set(Instant::now());
            }
            4 if since.get().elapsed() >= SETTLE && !p.get_shown() && !w.global::<crate::App>().get_gallery() => {
                since.set(Instant::now());
                phase.set(5);
            }
            // `ONI_BASE=<x>,<y>` picks the bare film there, in fractions of the picture, where a hand would rather than Skip.
            5 if since.get().elapsed() >= SETTLE * 2 => {
                let at = std::env::var("ONI_BASE").ok().and_then(|v| v.split_once(',').and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?))));
                if let Some((x, y)) = at {
                    let c = w.global::<crate::Canvas>();
                    w.global::<crate::PanelState>().invoke_base_arm_toggled();
                    c.invoke_base_picked(c.get_image_x() + c.get_image_width() * x, c.get_image_y() + c.get_image_height() * y);
                } else {
                    w.global::<crate::PanelState>().invoke_base_skipped();
                }
                since.set(Instant::now());
                phase.set(6);
            }
            6 if since.get().elapsed() >= SETTLE * 4 => finish("film-step: prepared".into()),
            _ => {}
        }
    });
}
