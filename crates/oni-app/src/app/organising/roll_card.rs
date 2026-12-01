//! The info sidebar's roll card, beyond Swift: a folder of photos is a roll, its stock is written on every frame, and an
//! unmeasured roll says so.

use super::*;
use oni_settings::dyes::dye_set;
use oni_settings::{DyeSet, PipelineSettings};

/// What the roll card reads off its frames: whether one is measured.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct Frames {
    pub measured: bool,
}

impl Frames {
    fn read(mut settings: impl Iterator<Item = PipelineSettings>) -> Frames {
        Frames { measured: settings.any(|s| measured_or_slide(&s)) }
    }
}

impl State {
    /// What of the open photo the roll card reads, in memory: whether it is measured. A hand moving it moves its roll's.
    pub(in crate::app) fn open_bearing(&self) -> String {
        let s = self.store.settings();
        format!("{:?}", self.open_path().map(|p| (p, measured_or_slide(s))))
    }

    /// The photos a folder's marker gathers: every frame lying in it, passes and trashed photos aside.
    pub(in crate::app) fn folder_frames(&self, folder: &str) -> Vec<String> {
        self.rows()
            .iter()
            .filter(|e| e.pass_of.is_none() && e.trashed_at.is_none() && oni_library::paths::same(&oni_library::paths::parent(&e.path), folder))
            .map(|e| e.path.clone())
            .collect()
    }
}

/// The scanned stock a roll's stock names written on a frame; a black-and-white stock leaves it alone. A slide takes the
/// profiled reversal film it is projected as; a stock no sheet profiles takes a former one's key off, for the default
/// film, and leaves a negative's.
pub(in crate::app) fn dyed(settings: &mut PipelineSettings, stock: Option<&str>) {
    if settings.mode.is_slide() {
        let reversal = |set: DyeSet| oni_settings::VirtualStock::of(set.key()).is_known() && oni_settings::VirtualStock::of(set.key()).entry().reversal;
        match stock.and_then(oni_settings::dyes::slide_dyes) {
            Some(set) => settings.dye_set = set,
            None if reversal(settings.dye_set) => settings.dye_set = DyeSet::default(),
            None => {}
        }
    } else if let Some(set) = stock.and_then(dye_set) {
        settings.dye_set = set;
    }
}

impl Ctl {
    /// `setFilmStock`, and beyond Swift the stock it names on every frame of the roll: one gallery step with the
    /// marker.
    pub(in crate::app) fn set_roll_stock(self: &Rc<Self>, id: &str) {
        self.update_roll(tr("Set Film Stock"), |f| f.stock = Some(id.to_string()));
    }

    /// The stock of a roll New Roll just made is written on the frames moved in.
    pub(in crate::app) fn dyes_follow(self: &Rc<Self>, folder: &str, stock: &str) {
        if dye_set(stock).is_none() {
            return;
        }
        let members = self.state.borrow().folder_frames(folder);
        self.lay_dyes(&members, stock, tr("Set Film Stock"));
    }

    /// The scanned stock `stock` names written on `members` as one gallery step.
    fn lay_dyes(self: &Rc<Self>, members: &[String], stock: &str, label: &str) {
        self.gesture_as(label, members, |store| store.lay_roll(members, None, |s| dyed(s, Some(stock)), label));
    }

    /// A roll marker a gesture, an undo or a redo wrote: the folder's roll in the gallery and the navigator.
    pub(in crate::app) fn marker_landed(self: &Rc<Self>, folder: &str, film: Option<Film>) {
        let made = film.is_some();
        self.roll_written(folder, film);
        self.state.borrow_mut().nav.roll_edited(folder, made);
        self.lay_archive();
        self.publish_navigator();
    }

    /// What `roll`'s frames say, read off this thread once per roll and per bearing of the open
    /// photo, which counts by its settings in memory, and again once a write may have changed them;
    /// `None` while a first read runs. A slide is never measured, so a roll holding one asks for no measure.
    pub(super) fn roll_frames(&self, roll: &str, frames: &[String]) -> Option<Frames> {
        let (key, mosaic, open, last) = {
            let mut s = self.state.borrow_mut();
            let key = (roll.to_string(), s.open_bearing());
            if let Some((held, read)) = &s.org.frames
                && *held == key
                && !s.org.frames_due
            {
                return read.clone();
            }
            // The roll's last read stays on its card while the next runs, so a medal never blanks it.
            let last = s.org.frames.as_ref().filter(|(held, _)| held.0 == key.0).and_then(|(_, read)| read.clone());
            s.org.frames = Some((key.clone(), last.clone()));
            s.org.frames_due = false;
            let open = s.open_path().map(str::to_string).map(|p| (p, s.store.settings().clone()));
            (key, s.store.mosaic_rule(), open, last)
        };
        let frames = frames.to_vec();
        let _ = std::thread::Builder::new().name("reading a roll's frames".into()).spawn(move || {
            let settings = frames.iter().filter_map(|p| match &open {
                Some((at, settings)) if at == p => Some(settings.clone()),
                _ => {
                    let path = std::path::Path::new(p);
                    oni_settings::sidecar::read(path, mosaic(path)).ok().map(|l| l.settings)
                }
            });
            let read = Frames::read(settings);
            super::super::with_shell(move |c| c.frames_landed(&key, read));
        });
        last
    }

    fn frames_landed(&self, key: &(String, String), read: Frames) {
        {
            let mut s = self.state.borrow_mut();
            match &mut s.org.frames {
                Some((held, slot)) if held == key => *slot = Some(read),
                _ => return,
            }
        }
        self.publish_info();
    }
}

/// A frame the roll card counts as needing no measure: measured with its roll, a slide or a digital photo.
pub(crate) fn measured_or_slide(s: &oni_settings::PipelineSettings) -> bool {
    s.roll_reference.is_some() || !s.mode.is_measured()
}

/// Whether the frame at `path` needs no Prepare as the roll card counts it, read from its sidecar; an unread one does.
pub(in crate::app) fn prepared(path: &str) -> bool {
    let path = std::path::Path::new(path);
    oni_settings::sidecar::read(path, oni_decode::decodes_via_mosaic(path)).is_ok_and(|l| measured_or_slide(&l.settings))
}

/// Whether the photo at `path` opens in the editor: its roll prepared as the card counts it, a contact sheet, or a file
/// no write reaches, which no Prepare could mark; a file unread opens, and says why there.
pub(in crate::app) fn editable(path: &str) -> bool {
    let path = std::path::Path::new(path);
    oni_settings::sidecar::read(path, oni_decode::decodes_via_mosaic(path))
        .map_or(true, |l| !l.writable || measured_or_slide(&l.settings) || l.settings.sheet.is_some())
}

/// Whether a folder's roll asks for Prepare Roll as its card would say: a photo lies in it, out of
/// the ONI Trash, and none is measured or a slide. Reads the disk; a measured frame ends the look.
pub(in crate::app) fn unprepared(folder: &std::path::Path) -> bool {
    let Ok(listing) = std::fs::read_dir(folder) else { return false };
    let mut held = false;
    for path in listing.flatten().map(|e| e.path()) {
        let hidden = path.file_name().is_none_or(|n| n.to_string_lossy().starts_with('.'));
        if hidden || !oni_library::library::is_importable(&path) || !path.is_file() {
            continue;
        }
        let Ok(loaded) = oni_settings::sidecar::read(&path, oni_decode::decodes_via_mosaic(&path)) else { continue };
        if loaded.trashed_at.is_some() {
            continue;
        }
        if measured_or_slide(&loaded.settings) {
            return false;
        }
        held = true;
    }
    held
}

#[cfg(test)]
mod tests {
    use super::{Frames, measured_or_slide};
    use oni_settings::{ConversionMode, DyeSet, PipelineSettings};

    fn negative(set: DyeSet) -> PipelineSettings {
        PipelineSettings { dye_set: set, ..PipelineSettings::rest(ConversionMode::Negative, true) }
    }

    #[test]
    fn a_roll_holding_a_slide_or_a_measured_frame_asks_for_no_measure() {
        let slide = PipelineSettings::rest(ConversionMode::Positive, true);
        assert!(Frames::read([negative(DyeSet::of("kodak-gold-200")), slide].into_iter()).measured);
        // Twin: its negatives unmeasured, the roll is unmeasured.
        assert!(!Frames::read([negative(DyeSet::of("kodak-gold-200"))].into_iter()).measured);
    }

    #[test]
    fn a_stock_writes_its_measured_dyes_and_black_and_white_none() {
        let mut s = negative(DyeSet::of("kodak-gold-200"));
        super::dyed(&mut s, Some("fujifilm-superia"));
        assert_eq!(s.dye_set, DyeSet::of("fujifilm-xtra-400"));
        super::dyed(&mut s, Some("lucky-color200"));
        assert_eq!(s.dye_set, DyeSet::of("generic-c41"), "a stock no profile measures lays the generic set");
        // Twin: a black-and-white stock leaves the set as it was.
        let before = s.clone();
        super::dyed(&mut s, Some("ilford-hp5"));
        assert_eq!(s, before);
    }

    #[test]
    fn a_slide_takes_its_rolls_profiled_reversal_film_and_a_stock_no_sheet_profiles_the_default() {
        let mut s = PipelineSettings::rest(oni_settings::ConversionMode::Positive, true);
        super::dyed(&mut s, Some("fujifilm-velvia100"));
        assert_eq!(s.projector(), Some(oni_settings::VirtualStock::of("fujifilm-velvia-100")));
        super::dyed(&mut s, Some("kodak-kodachrome64"));
        assert_eq!((s.dye_set, s.projector()), (DyeSet::default(), Some(oni_settings::VirtualStock::SLIDE)));
        // Twin: a negative's key on a slide stays for its return to a negative.
        s.dye_set = DyeSet::of("kodak-portra-400");
        super::dyed(&mut s, Some("kodak-kodachrome64"));
        assert_eq!(s.dye_set, DyeSet::of("kodak-portra-400"));
    }

    #[test]
    fn a_slide_never_asks_its_roll_for_a_measure() {
        assert!(measured_or_slide(&PipelineSettings::rest(ConversionMode::Positive, true)));
        // Twin: an unmeasured negative still raises the banner.
        assert!(!measured_or_slide(&PipelineSettings::rest(ConversionMode::Negative, true)));
    }
}
