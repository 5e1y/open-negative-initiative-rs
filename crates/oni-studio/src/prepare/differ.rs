//! The film step's caution when frames of the roll were digitised with other settings than most of it: their exposure is
//! evened out to the roll's, and the light panel's aperture is the one choice left to the hand.

use crate::studio::Studio;
use gpui::{AnyElement, Context, IntoElement, Styled, canvas};
use oni_i18n::tr;
use oni_library::capture::CaptureExposure;
use oni_settings::ConversionMode;
use std::collections::HashMap;

/// Each roll file's capture: absent until asked, `None` while it is read, then what its EXIF says.
pub type Exposures = HashMap<String, Option<Option<CaptureExposure>>>;

/// What the caution says, none while the roll's frames share one capture.
pub fn differ_text(captures: &[Option<CaptureExposure>]) -> Option<String> {
    let common = CaptureExposure::common(captures)?;
    let apart = captures.iter().flatten().filter(|c| **c != common).count();
    let (count, capture) = (captures.len(), common.label());
    if apart == 0 {
        return None;
    }
    // The verb follows the frames apart, which `{n}` counts.
    let opened = captures.iter().flatten().any(|c| c.aperture.is_some_and(|a| common.aperture.is_some_and(|b| a != b)));
    let aperture = common.f_number().filter(|_| opened);
    let said = match aperture {
        None => oni_i18n::trn(
            "{n} of {count} frames was digitised with other settings than the roll's {capture}. Its exposure is evened out to it: nothing to do.",
            "{n} of {count} frames were digitised with other settings than the roll's {capture}. Their exposure is evened out to it: nothing to do.",
            apart as u64,
        ),
        Some(_) => oni_i18n::trn(
            "{n} of {count} frames was digitised with other settings than the roll's {capture}. Its exposure is evened out to it. Shoot the \
                light panel at {aperture}, as most of the roll; a frame at another aperture may keep slightly uneven corners.",
            "{n} of {count} frames were digitised with other settings than the roll's {capture}. Their exposure is evened out to it. Shoot the \
                light panel at {aperture}, as most of the roll; a frame at another aperture may keep slightly uneven corners.",
            apart as u64,
        ),
    };
    Some(said.replace("{count}", &count.to_string()).replace("{capture}", &capture).replace("{aperture}", &aperture.unwrap_or_default()))
}

impl Studio {
    /// What the film step still reads of the roll, asked as the column is drawn once the drawing is over: the frames
    /// another roll holds, then a film roll's captures.
    pub(crate) fn roll_read(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let read: fn(&mut Studio, &mut Context<Studio>) = match self.others_asked() {
            None => Studio::read_others,
            Some(true) if self.prepare.film != ConversionMode::Digital && self.exposures().is_none() => Studio::read_exposures,
            _ => return None,
        };
        let me = cx.entity().downgrade();
        let laid = move |_, window: &mut gpui::Window, cx: &mut gpui::App| window.defer(cx, move |_, cx| drop(me.update(cx, read)));
        Some(canvas(laid, |_, _, _, _| {}).size_0().into_any_element())
    }

    /// The caution once the roll's frames and their captures are read.
    pub(crate) fn differ_caution(&self) -> Option<AnyElement> {
        let read: Vec<_> = self.exposures()?.into_iter().collect::<Option<_>>()?;
        let text = differ_text(&read)?;
        Some(super::passes::caution(tr("Settings differ across the roll"), text).into_any_element())
    }

    /// Each roll file's capture as far as it is asked, none while a file was never asked for.
    fn exposures(&self) -> Option<Vec<Option<Option<CaptureExposure>>>> {
        self.others_asked().filter(|read| *read)?;
        self.roll_files().iter().map(|f| self.prepare.exposures.get(f).copied()).collect()
    }

    /// The captures of the roll's files never asked for, read off this thread.
    pub(crate) fn read_exposures(&mut self, cx: &mut Context<Self>) {
        let files: Vec<String> = self.roll_files().into_iter().filter(|f| !self.prepare.exposures.contains_key(f)).collect();
        if files.is_empty() {
            return;
        }
        self.prepare.exposures.extend(files.iter().map(|f| (f.clone(), None)));
        let read = cx.background_executor().spawn(async move {
            files.into_iter().map(|f| (oni_engine::prepare::captures::read(&f), f)).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| {
                this.prepare.exposures.extend(read.into_iter().map(|(c, f)| (f, Some(c))));
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(shutter: f64, aperture: f64) -> Option<CaptureExposure> {
        Some(CaptureExposure { shutter, aperture: Some(aperture), iso: 100.0, reach: 1.0 })
    }

    #[test]
    fn the_caution_counts_the_frames_shot_apart_and_names_the_aperture_only_when_it_differs() {
        let shutter = [at(0.02, 5.6), at(0.02, 5.6), at(0.04, 5.6)];
        let said = differ_text(&shutter).unwrap();
        assert!(said.starts_with("1 of 3 frames was") && said.contains("1/50 s, f/5.6, ISO 100") && said.ends_with("nothing to do."), "{said}");
        let two = differ_text(&[at(0.02, 5.6), at(0.02, 5.6), at(0.02, 5.6), at(0.04, 5.6), at(0.08, 5.6)]).unwrap();
        assert!(two.starts_with("2 of 5 frames were") && !two.contains("{"), "twin: two frames apart take the plural: {two}");
        let aperture = differ_text(&[at(0.02, 5.6), at(0.02, 5.6), at(0.02, 8.0)]).unwrap();
        assert!(aperture.contains("Shoot the light panel at f/5.6"), "{aperture}");
        assert_eq!(differ_text(&[at(0.02, 5.6), None, at(0.02, 5.6)]), None, "twin: a roll shot alike, a frame unread aside, says nothing");
    }
}
