//! Film scanned on a Nikon Coolscan: the sheet's choices, the strip looked over, and the roll its
//! scans land in, open while they come.

use super::{Ctl, with_shell};
use crate::{ScanStage, Scanning};
use desk::{Desk, FILMS, FORMATS, desk, failure, guarded};
use oni_coolscan::file::Shot;
use oni_coolscan::{Area, Film, Metered, Scanners};
use oni_i18n::tr;
use oni_library::{paths, roll_folder};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

mod desk;
mod run;

impl Ctl {
    pub(in crate::app) fn wire_scanning(self: &Rc<Self>) {
        let Some(w) = self.window() else { return };
        let s = w.global::<Scanning>();
        let formats = std::iter::once(tr("As the holder says")).chain(FORMATS.iter().map(|f| f.1));
        s.set_formats(ModelRc::new(VecModel::from_iter(formats.map(Into::into))));
        let me = self.clone();
        s.on_refreshed(move || me.scanners_looked());
        let me = self.clone();
        s.on_scanner_picked(move |i| {
            // What an eject answered was the former scanner's.
            me.scan_said("", false);
            me.scan_set(|d| d.scanner = i.max(0) as usize);
        });
        let me = self.clone();
        s.on_named(move |name| {
            me.scan_set(|d| d.name = name.to_string());
            me.scan_joins();
        });
        let me = self.clone();
        s.on_choose_folder(move || me.scan_folder());
        let me = self.clone();
        s.on_film_picked(move |i| me.scan_set(|d| d.film = FILMS[(i.max(0) as usize).min(FILMS.len() - 1)]));
        let me = self.clone();
        s.on_metered_picked(move |i| me.scan_set(|d| d.metered = if i == 1 { Metered::Separately } else { Metered::Together }));
        let me = self.clone();
        s.on_area_picked(move |i| me.scan_set(|d| d.area = if i == 1 { Area::Frame } else { Area::Whole }));
        let me = self.clone();
        s.on_dust_toggled(move |on| me.scan_set(|d| d.keeps_dust = !on));
        let me = self.clone();
        s.on_format_picked(move |i| me.scan_set(|d| d.format = (i > 0).then(|| (i as usize - 1).min(FORMATS.len() - 1))));
        let me = self.clone();
        s.on_started(move || me.scan_started());
        let me = self.clone();
        s.on_frame_selected(move |i| {
            if let Some(w) = me.window() {
                w.global::<Scanning>().set_selected(i);
            }
        });
        let me = self.clone();
        s.on_frame_taken(move |i, taken| me.scan_frame(i, |f, _| f.taken = taken));
        let me = self.clone();
        s.on_frame_moved(move |i, by| me.scan_frame(i, |f, columns| f.move_to(f.moved + by, columns)));
        let me = self.clone();
        s.on_frame_pressed(move |i| me.scan_frame(i, |f, _| f.pressed = f.moved));
        let me = self.clone();
        s.on_frame_dragged(move |i, by| me.scan_frame(i, |f, columns| f.move_to(f.pressed + (by * columns as f32).round() as i32, columns)));
        let me = self.clone();
        s.on_reviewed(move || me.scan_reviewed());
        let me = self.clone();
        s.on_stopped(move || me.scan_stopped());
        let me = self.clone();
        s.on_ejected(move || me.scan_ejected());
        let me = self.clone();
        s.on_again(move || me.scan_again());
        let me = self.clone();
        s.on_closed(move || me.scan_closed());
        let me = self.clone();
        s.on_hidden(move || me.scan_hidden());
    }

    /// The sheet on a new roll, in the opened folder or, when that is a roll itself, beside it; on its own
    /// scan while one goes on behind the app, or ended there unseen.
    pub(in crate::app) fn scan_film(self: &Rc<Self>) {
        if desk(|d| std::mem::take(&mut d.away) || d.run.is_some()) {
            self.scan_shown();
            // Its end told by a notice is on the sheet itself.
            let told = self.state.borrow().org.told_opens == Some(super::gestures::Opens::Scan);
            if told {
                self.told_closed();
            }
            if let Some(w) = self.window() {
                w.global::<Scanning>().set_shown(true);
            }
            return;
        }
        let opened = self.state.borrow().opened().map(str::to_string);
        // A folder opened that is gone, as a roll that took no scan leaves, gives the one it lay in.
        let within = |o: &String| oni_library::folders::roll(o).is_some() || !Path::new(o).is_dir();
        let parent = opened.map(|o| if within(&o) { paths::parent(&o) } else { o });
        desk(|d| {
            *d = Desk { name: roll_folder::dated(oni_settings::Date::now()), parent: parent.map(PathBuf::from), ..Desk::default() };
        });
        self.scan_stage(ScanStage::Setup, "", -1.0);
        if let Some(w) = self.window() {
            w.global::<Scanning>().set_shown(true);
        }
        self.scan_shown();
        self.scan_joins();
        self.scanners_looked();
    }

    /// Whether the roll named is there already, looked at off this thread as its disk may hang.
    fn scan_joins(self: &Rc<Self>) {
        if let Some(w) = self.window() {
            w.global::<Scanning>().set_joins(false);
        }
        let Some(folder) = desk(|d| d.target().filter(|_| d.roll.is_none())) else { return };
        std::thread::spawn(move || {
            if folder.is_dir() {
                let shot = oni_coolscan::file::first_shot(&folder);
                with_shell(move |c| c.scan_joined(&folder, shot));
            }
        });
    }

    /// The roll named is there: the sheet says its scans are joined, and takes the film they were scanned as.
    fn scan_joined(&self, folder: &Path, shot: Option<Shot>) {
        let Some(w) = self.window().filter(|_| desk(|d| d.roll.is_none() && d.run.is_none() && d.target().as_deref() == Some(folder))) else { return };
        w.global::<Scanning>().set_joins(true);
        if let Some(shot) = shot {
            self.scan_set(|d| (d.film, d.metered) = (shot.film, shot.metered));
        }
    }

    /// The sheet's choices as the desk holds them.
    fn scan_shown(&self) {
        let Some(w) = self.window() else { return };
        let s = w.global::<Scanning>();
        desk(|d| {
            s.set_name(d.name.as_str().into());
            s.set_continuing(d.roll.is_some());
            let folder = d.roll.as_ref().or(d.parent.as_ref()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            s.set_folder(paths::name(&folder).into());
            s.set_folder_path(folder.into());
            s.set_scanner(d.scanner as i32);
            s.set_film(FILMS.iter().position(|f| *f == d.film).unwrap_or(0) as i32);
            s.set_metered(i32::from(d.metered == Metered::Separately));
            s.set_area(i32::from(d.area == Area::Frame));
            s.set_format(d.format.map_or(0, |i| i as i32 + 1));
            s.set_remove_dust(!d.keeps_dust);
            s.set_colour(d.film == Film::ColourNegative);
            s.set_cleans(d.film.cleans());
            s.set_ready(d.ready());
        });
    }

    fn scan_set(&self, change: impl FnOnce(&mut Desk)) {
        desk(change);
        self.scan_shown();
    }

    fn scanners(&self) -> Arc<dyn Scanners> {
        self.state.borrow().scanners.clone()
    }

    /// The scanners attached, asked off this thread, one look at a time: a later ask takes the answer of the one under way.
    fn scanners_looked(self: &Rc<Self>) {
        let Some(w) = self.window() else { return };
        let s = w.global::<Scanning>();
        self.scan_said("", false);
        s.set_missing("".into());
        if s.get_looking() {
            return;
        }
        s.set_looking(true);
        let scanners = self.scanners();
        std::thread::spawn(move || {
            // A driver that panics finds none: unanswered, the look would hold the sheet's keys for good.
            let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scanners.list())).unwrap_or_default();
            with_shell(move |c| c.scanners_found(found));
        });
    }

    fn scanners_found(&self, found: Vec<String>) {
        let Some(w) = self.window() else { return };
        let s = w.global::<Scanning>();
        let missing = match (found.is_empty(), cfg!(windows)) {
            (false, _) => "",
            (true, false) => tr("Connect a scanner and switch it on, quit any other scanning software, then look again."),
            (true, true) => tr("Connect a scanner and switch it on, quit any other scanning software, then look again. A USB scanner needs the WinUSB driver, which Zadig installs."),
        };
        s.set_looking(false);
        s.set_missing(missing.into());
        desk(|d| {
            d.scanners = found.len();
            d.scanner = d.scanner.min(found.len().saturating_sub(1));
        });
        let entries = found.iter().map(String::as_str).chain([tr("Look Again")]);
        s.set_scanner_entries(ModelRc::new(VecModel::from_iter(entries.map(Into::into))));
        s.set_scanners(ModelRc::new(VecModel::from_iter(found.into_iter().map(Into::into))));
        self.scan_shown();
    }

    fn scan_folder(self: &Rc<Self>) {
        // Taken out first: a modal panel runs a nested event loop, which may reach the state.
        let picker = std::mem::replace(&mut self.state.borrow_mut().picker, Box::new(|| None));
        let chosen = picker();
        self.state.borrow_mut().picker = picker;
        if let Some(folder) = chosen {
            // A roll chosen is the one to add to, never a place to make another inside it.
            let path = folder.to_string_lossy().into_owned();
            let roll = oni_library::folders::roll(&path).is_some();
            self.scan_set(|d| {
                if roll {
                    (d.parent, d.name) = (Some(PathBuf::from(paths::parent(&path))), paths::name(&path));
                } else {
                    d.parent = Some(folder);
                }
            });
            self.scan_joins();
        }
    }

    fn scan_stage(&self, stage: ScanStage, message: &str, fraction: f32) {
        let Some(w) = self.window() else { return };
        let s = w.global::<Scanning>();
        s.set_stage(stage);
        s.set_fraction(fraction);
        self.scan_said(message, false);
    }

    /// The sheet's message, `refused` when it says why an eject failed.
    fn scan_said(&self, message: &str, refused: bool) {
        if let Some(w) = self.window() {
            w.global::<Scanning>().set_message(message.into());
            w.global::<Scanning>().set_refused(refused);
        }
    }

    fn scan_ejected(self: &Rc<Self>) {
        let Some(w) = self.window().filter(|_| desk(|d| d.run.is_none())) else { return };
        w.global::<Scanning>().set_ejecting(true);
        self.scan_said(tr("Ejecting the film…"), false);
        let (scanners, scanner) = (self.scanners(), desk(|d| d.scanner));
        std::thread::spawn(move || {
            let ejected = guarded(|| scanners.eject(scanner));
            with_shell(move |c| {
                if let Some(w) = c.window() {
                    w.global::<Scanning>().set_ejecting(false);
                }
                match ejected {
                    Ok(true) => c.scan_said(tr("The film is out."), false),
                    Ok(false) => c.scan_said(tr("This holder is taken out by hand."), false),
                    Err(e) => c.scan_said(&failure(&e), true),
                }
            });
        });
    }

    fn scan_again(self: &Rc<Self>) {
        if desk(|d| d.run.is_some()) {
            return;
        }
        // A scan that failed may have lost its scanner, switched off and on since: it is looked for anew.
        let failed = self.window().is_some_and(|w| w.global::<Scanning>().get_stage() == ScanStage::Failed);
        self.scan_stage(ScanStage::Setup, "", -1.0);
        if failed {
            desk(|d| d.scanners = 0);
        }
        self.scan_shown();
        self.scan_joins();
        if failed {
            self.scanners_looked();
        }
    }

    fn scan_closed(&self) {
        if let Some(w) = self.window().filter(|_| desk(|d| d.run.is_none())) {
            let s = w.global::<Scanning>();
            s.set_shown(false);
            s.set_preview(slint::Image::default());
        }
    }

    /// The sheet leaves its scan to go on, the status bar showing it, once a scan is there to edit.
    fn scan_hidden(&self) {
        let Some(w) = self.window().filter(|_| desk(|d| d.run.is_some() && d.saved > 0)) else { return };
        desk(|d| d.away = true);
        w.global::<Scanning>().set_shown(false);
    }

    /// The scans saved and those asked, of a scan quitting now would cut short.
    pub(in crate::app) fn scan_under_way(&self) -> Option<(usize, usize)> {
        desk(|d| d.scanning())
    }

    /// Whether a scan holds the scanner, from its frames looked for to its last one saved.
    pub(in crate::app) fn scan_runs(&self) -> bool {
        desk(|d| d.run.is_some())
    }

    /// Whether a scan saves under `folder`, which then keeps its name to the scan's end.
    pub(in crate::app) fn scan_saves_under(&self, folder: &str) -> bool {
        desk(|d| d.saves_under(folder))
    }

    /// A folder moved between two strips: the next one is saved where the roll now is.
    pub(in crate::app) fn scan_follows(&self, old: &str, new: &str) {
        desk(|d| d.follow(old, new));
    }
}
