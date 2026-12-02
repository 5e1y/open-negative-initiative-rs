//! The Zone System's overlay: the print's zones outlined on the photo with their numerals, and each zone's share of the
//! frame under the histogram, laid in the same turn as the render they were measured on.

use super::*;
use crate::fields::{Unit, number};
use crate::zones::{self, NUMERALS, ZONES, Zoned};
use crate::{ZoneLabel, ZoneSlot, Zones};

/// The overlay's switch, kept between launches, and the zones the canvas shows.
#[derive(Default)]
pub(super) struct Overlay {
    pub(super) on: bool,
    shown: Option<Arc<Zoned>>,
}

impl Overlay {
    pub(super) fn opened(preferences: &Preferences) -> Overlay {
        Overlay { on: preferences.bool(preferences::ZONES).unwrap_or(false), shown: None }
    }
}

impl State {
    /// The zones on the canvas, as the last render laid them.
    pub fn zones_shown(&self) -> Option<Arc<Zoned>> {
        self.zones.shown.clone()
    }
}

impl Ctl {
    /// The overlay on or off, kept for the next launch: on, the open photo renders again for its zones; off, they go.
    pub(in crate::app) fn toggle_zones(self: &Rc<Self>) {
        let on = {
            let mut s = self.state.borrow_mut();
            s.zones.on = !s.zones.on;
            s.render_anew();
            s.zones.on
        };
        self.remember(preferences::ZONES, on.into());
        if !on {
            self.lay_zones(None);
        }
        self.publish_zones_switch();
        self.request_render();
        self.publish_menus();
    }

    /// The screen a render measures its zones on, while the overlay may show: one photo in the editor and no tool,
    /// Prepare or export over it. None else, and the render measures nothing.
    pub(in crate::app) fn zones_asked(&self) -> Option<Screen> {
        let picking = self.window().is_some_and(|w| w.global::<Canvas>().get_picking_base());
        let covered = self.cropping() || self.scratching() || self.painting() || picking || self.together_shown() || self.export.borrow().shown;
        let s = self.state.borrow();
        (s.zones.on && !covered && !s.prepare.shown).then_some(s.screen)
    }

    /// The switch on its key and its readout, and why no zones show while several photos share the canvas.
    pub(in crate::app) fn publish_zones_switch(&self) {
        let Some(w) = self.window() else { return };
        let z = w.global::<Zones>();
        z.set_on(self.state.borrow().zones.on);
        let note: String = if self.together_shown() { tr("Zones show on one photo at a time").into() } else { String::new() };
        z.set_note(note.into());
        if self.state.borrow().zones.shown.is_none() {
            z.set_slots(ModelRc::new(VecModel::from(slots(None))));
            z.set_summary(tr("Zones: none measured").into());
        }
    }

    /// The zones a render landed with on the canvas and the strip; none empties both. The same zones again, as a pan
    /// lays them, change nothing.
    pub(in crate::app) fn lay_zones(&self, zoned: Option<Arc<Zoned>>) {
        let Some(w) = self.window() else { return };
        {
            let mut s = self.state.borrow_mut();
            let same = match (&s.zones.shown, &zoned) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            };
            if same {
                return;
            }
            s.zones.shown = zoned.clone();
        }
        let z = w.global::<Zones>();
        let Some(zoned) = zoned else {
            z.set_laid(false);
            z.set_lines("".into());
            z.set_labels(ModelRc::default());
            z.set_slots(ModelRc::new(VecModel::from(slots(None))));
            z.set_summary(tr("Zones: none measured").into());
            return;
        };
        let map = &zoned.map;
        let labels: Vec<ZoneLabel> =
            zones::labels(map).iter().map(|l| ZoneLabel { x: l.x, y: l.y, text: NUMERALS[usize::from(l.zone)].into(), room: l.room as f32 }).collect();
        z.set_columns(map.grid[0] as f32);
        z.set_rows(map.grid[1] as f32);
        z.set_lines(zones::outline(map).into());
        z.set_labels(ModelRc::new(VecModel::from(labels)));
        z.set_slots(ModelRc::new(VecModel::from(slots(Some(&zoned)))));
        z.set_summary(summary(&zoned).into());
        z.set_laid(true);
    }
}

/// Zones 0 to X as the strip shows them: each one's share, and whether the print reaches it; none measured, every
/// share nought and every zone in reach.
fn slots(zoned: Option<&Zoned>) -> Vec<ZoneSlot> {
    (0..ZONES)
        .map(|z| {
            let share = zoned.map_or(0.0, |zoned| zoned.map.shares[z]);
            ZoneSlot { numeral: NUMERALS[z].into(), share, percent: number(f64::from(share) * 100.0, 0, false, Unit::Percent).into(), reach: zoned.is_none_or(|zoned| zoned.reach[z]) }
        })
        .collect()
}

/// The strip read as one line: each zone the frame holds and its share, then the zones out of the print's reach.
fn summary(zoned: &Zoned) -> String {
    let held: Vec<String> = (0..ZONES)
        .filter(|&z| zoned.map.shares[z] > 0.0)
        .map(|z| format!("{} {}", NUMERALS[z], number(f64::from(zoned.map.shares[z]) * 100.0, 0, false, Unit::Percent)))
        .collect();
    let out: Vec<&str> = (0..ZONES).filter(|&z| !zoned.reach[z]).map(|z| NUMERALS[z]).collect();
    let line = tr!("Zones: {shares}", shares = held.join(", "));
    if out.is_empty() { line } else { format!("{line}. {}", tr!("Out of the print’s reach: {zones}", zones = out.join(", "))) }
}
