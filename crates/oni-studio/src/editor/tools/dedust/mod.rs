//! De-dust's pane: Automatic, the Sensitivity with DETECT and REMOVE, then Dust & Scratches, the
//! brush and the patches laid, each block folding under its title.

pub mod auto;
pub mod corrections;

use crate::ds;
use crate::editor::tools::dedust::auto::SENSITIVITY;
use crate::ds::rail::{self, Rail};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, Div, IntoElement, MouseButton, MouseDownEvent, SharedString, div, prelude::*};
use crate::ds::theme::px;
use oni_i18n::tr;
use oni_params::{Disc, Mode, Tab};

/// The discs' rails, the studio's own values.
const BRUSH: &str = "dedust.brush";
const PICKER: &str = "base.picker";

impl Studio {
    pub fn dedust_pane(&self, cx: &Context<Self>) -> Div {
        let Some(m) = oni_params::mode::riding(Tab::Dedust) else { return div() };
        let auto = self.folding("Automatic", self.finder_block(m, cx).into_iter().map(IntoElement::into_any_element).collect(), cx);
        let dust = self.brush_row(m, cx).map(IntoElement::into_any_element).into_iter().chain(self.laid_list(m, cx).map(IntoElement::into_any_element));
        div().flex().flex_col().child(auto).child(self.folding(oni_i18n::marked("Dust & Scratches"), dust.collect(), cx))
    }

    /// A block of a pane: its title folding it, its help beside, its body while open.
    fn folding(&self, name: &'static str, body: Vec<AnyElement>, cx: &Context<Self>) -> Div {
        let open = !self.block_folded(name);
        let help = crate::help::notes::mark(format!("help-{name}"), name, Some("de-dust"));
        let head = ds::section_head(format!("block-{name}"), SharedString::from(tr(name).to_string()), Some(open)).children(help);
        let head = head.on_click(cx.listener(move |this, _e, _w, cx| this.fold(name, cx)));
        let body = div().flex().flex_col().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM)).children(body);
        div().flex().flex_col().p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR)).child(head).when(open, |d| d.child(body))
    }

    /// The disc's size on its rail, for a mode the hand sizes one for: a notch is four pixels of a brush, one of a picker.
    pub fn brush_row(&self, m: &'static dyn Mode, cx: &Context<Self>) -> Option<Div> {
        let disc = m.disc()?;
        let (least, most, _) = disc.sizes();
        let (id, notch) = if disc == Disc::Brush { (BRUSH, crate::studio::BRUSH_STEP) } else { (PICKER, 1.0) };
        let mut prefs = self.prefs;
        let radius = *disc.radius(&mut prefs);
        let at = ((radius - least) / (most - least)).clamp(0.0, 1.0) as f32;
        let key = |up: bool| {
            let by = if up { notch } else { -notch };
            rail::nudge(id, up).on_click(cx.listener(move |this, _e, _w, cx| this.resize_disc(disc, by, cx)))
        };
        let area = rail::rail(id, Rail { at, rest: Vec::new(), levels: Vec::new(), ground: None });
        let area = area.on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.press_track(id, e, cx)));
        let value = rail::value(id, format!("{radius:.0} px").into());
        Some(rail::row(id, SharedString::from(tr(disc.label())), value, key(false), area, key(true)))
    }

    /// A pane's own slider dragged to `at` of its rail.
    pub fn slide_pane(&mut self, id: &str, at: f32, cx: &mut Context<Self>) {
        match id {
            SENSITIVITY => self.sense(at, cx),
            crate::editor::panel::levels::TRACK => self.levels_slide(at, cx),
            crate::export::sheet::QUALITY_TRACK => self.quality_slide(at, cx),
            BRUSH | PICKER => {
                let disc = if id == BRUSH { Disc::Brush } else { Disc::Picker };
                let (least, most, _) = disc.sizes();
                let mut prefs = self.prefs;
                let radius = *disc.radius(&mut prefs);
                self.resize_disc(disc, least + f64::from(at) * (most - least) - radius, cx);
            }
            _ => {}
        }
    }
}
