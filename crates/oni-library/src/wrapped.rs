//! The year on film, read off what this machine already keeps and never sent: the journal's gestures
//! (`darkroom`), the library's frames and their sidecars (`frames`), the thumbnails' colours (`palette`),
//! and the character they add up to (`persona`).

pub mod darkroom;
pub mod frames;
pub mod palette;
pub mod persona;

pub use darkroom::Darkroom;
pub use frames::{Frame, Frames, Picks};
pub use palette::Palette;
pub use persona::{Persona, Trait};

use crate::journal::epoch;
use chrono::{Datelike, Timelike};

/// A moment on this machine's calendar: the year, the month (1 to 12), the day of the month, the day of
/// the year (1 to 366) and the hour (0 to 23).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moment {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub ordinal: u32,
    pub hour: u32,
}

impl Moment {
    fn of<T: chrono::TimeZone>(unix: f64, zone: &T) -> Moment {
        let Some(at) = chrono::DateTime::from_timestamp(unix.floor() as i64, 0) else { return Moment::default() };
        let at = at.with_timezone(zone);
        Moment { year: at.year(), month: at.month(), day: at.day(), ordinal: at.ordinal(), hour: at.hour() }
    }

    /// The same moment read in UTC, as the checks read it.
    #[cfg(test)]
    pub(crate) fn utc(unix: f64) -> Moment {
        Moment::of(unix, &chrono::Utc)
    }

    /// A date's moment on this machine's clock.
    pub fn local(unix: f64) -> Moment {
        Moment::of(unix, &chrono::Local)
    }

    /// A journal record's time, seconds since the journal's epoch, as a Unix time.
    pub fn journal_unix(time: u32) -> f64 {
        epoch().unix_seconds() + f64::from(time)
    }
}

/// A bench's or a check's calendar: `ONI_TODAY=2026-12-20` is the day `day` gives, `2026-12` its month's first.
pub(crate) const TODAY: &str = "ONI_TODAY";

/// A day as `TODAY` writes it, the month's first when it names none; none for anything else.
fn dated(text: &str) -> Option<(i32, u32, u32)> {
    let mut parts = text.splitn(3, '-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok().filter(|m| (1..=12).contains(m))?;
    let day = parts.next().map_or(Some(1), |d| d.parse().ok().filter(|d| (1..=31).contains(d)))?;
    Some((year, month, day))
}

/// This machine's day now, which the December offer, the season and the development's pause read.
pub fn day() -> (i32, u32, u32) {
    if let Some(set) = std::env::var(TODAY).ok().as_deref().and_then(dated) {
        return set;
    }
    let now = chrono::Local::now();
    (now.year(), now.month(), now.day())
}

/// This machine's year and month now.
pub fn today() -> (i32, u32) {
    let (year, month, _) = day();
    (year, month)
}

/// The whole year: what the hands did, what the frames hold, their colours and the character.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Year {
    pub year: i32,
    pub darkroom: Darkroom,
    pub frames: Frames,
    pub palette: Palette,
    /// For each of the palette's swatches, the photo nearest it.
    pub colours: Vec<String>,
    pub persona: Persona,
}

impl Year {
    /// `read` names the photos the palette's tones were read off, in the tones' order.
    pub fn new(year: i32, darkroom: Darkroom, frames: Frames, palette: Palette, read: &[String]) -> Year {
        let persona = Persona::of(&darkroom, &frames);
        let colours = palette.picks.iter().filter_map(|i| read.get(*i).cloned()).collect();
        Year { year, darkroom, frames, palette, colours, persona }
    }

    /// Nothing worth telling: no frame dated in the year and no gesture made in it.
    pub fn is_empty(&self) -> bool {
        self.frames.count == 0 && self.darkroom.photos == 0 && self.darkroom.gestures == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checks_calendar_is_a_day_or_a_month_s_first() {
        assert_eq!((dated("2026-12-20"), dated("2027-1")), (Some((2026, 12, 20)), Some((2027, 1, 1))));
        // Twin: a month or a day no calendar holds, or no month at all, sets nothing.
        assert_eq!((dated("2026-13"), dated("2026-12-32"), dated("2026"), dated("december")), (None, None, None, None));
    }
}
