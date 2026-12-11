//! The editor's tools, each a feature whole in its own module: Sheet, Crop, De-dust and Compare from the bar. Crop and
//! De-dust are panes, opened from their keys and left by Done or Cancel; what a press on the photo serves is `Armed`.

pub mod compare;
pub mod crop;
pub mod dedust;
pub mod sheet;

use crate::editor::disc::Disc;
use crate::editor::navigate::Hold;
use crate::studio::Studio;
use gpui::Context;
use oni_core::Command;
use oni_params::Tab;
use oni_settings::cg::Point;

/// What a press on the photo serves, named as a check reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Armed {
    /// The film base's pick.
    FilmBase,
    /// The crop's frame, while Crop shows.
    Crop,
    /// The measuring window's frame, armed in Crop by Set Window.
    Window,
    /// De-dust's brush, while De-dust shows.
    Brush,
}

impl Armed {
    pub fn id(self) -> &'static str {
        match self {
            Armed::FilmBase => "film_base.pick",
            Armed::Crop => "crop.frame",
            Armed::Window => "crop.window",
            Armed::Brush => "dedust.paint",
        }
    }

    /// The disc drawn under the pointer, which the person sizes.
    pub fn disc(self) -> Option<Disc> {
        match self {
            Armed::FilmBase => Some(Disc::Picker),
            Armed::Brush => Some(Disc::Brush),
            Armed::Crop | Armed::Window => None,
        }
    }
}

impl Studio {
    /// The pane's frame or brush while it shows, else the film base's pick while armed.
    pub fn armed(&self) -> Option<Armed> {
        match self.editor.tab {
            Tab::Crop => Some(if self.editor.crop.window { Armed::Window } else { Armed::Crop }),
            Tab::Dedust => Some(Armed::Brush),
            _ => self.editor.film_base.armed.then_some(Armed::FilmBase),
        }
    }

    /// As a photo opens or a tab shows: the pick armed while the photo waits on its base, the window let go.
    pub fn arm_for_tab(&mut self) {
        self.editor.film_base.armed = crate::editor::film_base::awaited(self.settings());
        self.editor.crop.window = false;
        if matches!(self.editor.hold, Some(Hold::Stroke(_))) {
            self.editor.hold = None;
        }
    }

    /// What `id` names armed as its key arms it, unless it already is.
    pub fn arm_named(&mut self, id: &str, cx: &mut Context<Self>) {
        let all = [Armed::FilmBase, Armed::Crop, Armed::Window, Armed::Brush];
        let Some(want) = all.into_iter().find(|a| a.id() == id).filter(|a| self.armed() != Some(*a)) else { return };
        match want {
            Armed::FilmBase => self.toggle_pick(cx),
            Armed::Brush => self.tab_to(Tab::Dedust, cx),
            Armed::Crop | Armed::Window => {
                if self.editor.tab != Tab::Crop {
                    self.tab_to(Tab::Crop, cx);
                }
                if (want == Armed::Window) != self.editor.crop.window {
                    self.toggle_window(cx);
                }
            }
        }
    }

    /// Escape: the window gives the crop its frame back, a pane is left by its Cancel, the pick lets go. Whether Escape
    /// found anything here.
    pub fn disarm(&mut self, cx: &mut Context<Self>) -> bool {
        if self.editor.tab == Tab::Crop && self.editor.crop.window {
            self.editor.crop.window = false;
        } else if self.editor.tab.is_tool() {
            self.leave_tool(true, cx);
        } else if self.editor.film_base.armed {
            self.editor.film_base.armed = false;
        } else {
            return false;
        }
        cx.notify();
        true
    }

    /// A gesture on the photo, its points in fractions of the frame shown over a scan of `scan` pixels, those off the
    /// photo left out: a stroke of the brush, or a press of the pick.
    pub fn gestured(&mut self, framed: &[(f64, f64)], scan: (f64, f64), cx: &mut Context<Self>) {
        let placing = self.settings().placing(scan);
        let on = |p: &&(f64, f64)| (0.0..=1.0).contains(&p.0) && (0.0..=1.0).contains(&p.1);
        let points: Vec<Point> = framed.iter().filter(on).map(|p| placing.on_scan(Point::new(p.0, p.1))).collect();
        match (self.armed(), points.first().copied()) {
            (Some(Armed::Brush), Some(_)) => self.paint(points, scan, cx),
            (Some(Armed::FilmBase), Some(at)) => self.pick_base(at, cx),
            _ => {}
        }
    }

    /// The ink of the pane that shows, ringing the card.
    pub fn ring(&self) -> Option<u32> {
        match self.editor.tab {
            Tab::Crop => Some(crate::ds::theme::CROP),
            Tab::Dedust => Some(crate::ds::theme::DUST),
            _ => None,
        }
    }

    /// A pane left by Done, or by Cancel with what it moves on the open photo put back as it opened: Crop's framing,
    /// De-dust's corrections; then the tab it opened from.
    pub fn leave_tool(&mut self, cancel: bool, cx: &mut Context<Self>) {
        let entry = self.editor.tool_entry.take();
        if let Some((_, _, kept)) = entry.as_ref().filter(|(_, i, _)| cancel && *i == self.index) {
            match self.editor.tab {
                Tab::Crop => {
                    let mut next = self.settings().clone();
                    next.geometry = kept.geometry;
                    if next != *self.settings() {
                        self.command(Command::Write(Box::new(next)), cx);
                    }
                }
                _ => self.lay_corrections(kept.corrections.clone(), cx),
            }
        }
        self.tab_to(entry.map_or(Tab::Colour, |(from, _, _)| from), cx);
    }
}
