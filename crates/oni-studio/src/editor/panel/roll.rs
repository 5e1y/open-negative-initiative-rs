//! The Roll tab's blocks past the parameters': Film Type and Film Stock, each a block that folds
//! as the parameters' do.

use crate::ds;
use crate::studio::Studio;
use crate::ds::theme::{self, px};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, prelude::*};
use oni_settings::ConversionMode;

/// The blocks the panel lays itself, past the parameters': a roll's identity, which Prepare chose.
pub const OWN: [&str; 2] = [oni_i18n::marked("Film Type"), "Film Stock"];

impl Studio {
    /// Film Type, then Film Stock but on a digital photo, between Prepared Roll and the parameters.
    pub fn roll_blocks(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let s = self.settings();
        let picked = |mode: ConversionMode| {
            let item = ds::segment(format!("film-type-{mode:?}"), crate::prepare::mode_name(mode), s.mode == mode);
            item.on_click(cx.listener(move |this, _e, _w, cx| this.film_type(mode, cx)))
        };
        let (live, taken) = (vec![true; ConversionMode::ALL.len()], ConversionMode::ALL.iter().position(|m| *m == s.mode));
        let types = self.keyed(ds::segmented().children(ConversionMode::ALL.map(picked)), "film-type-tabs", live, taken, |this, i, _w, cx| this.film_type(ConversionMode::ALL[i], cx), cx);
        let mut out = vec![self.own_block(oni_i18n::marked("Film Type"), "roll", None, types, cx)];
        let film = self.info_film().filter(|_| !s.mode.is_digital());
        let stock = |f| div().pb(px(theme::SPACE_XS)).child(self.roll_stock(&f, Some(s.mode), cx));
        out.extend(film.map(|f| self.own_block("Film Stock", "roll", None, stock(f), cx)));
        out
    }

    /// The open photo, or the gallery's selection, on another film type, one step.
    fn film_type(&mut self, mode: ConversionMode, cx: &mut Context<Self>) {
        let targets = self.targets();
        if self.settings().mode != mode && self.store.apply_mode(mode, &targets) > 0 {
            self.pasted(cx);
        }
    }

    /// A block the panel lays itself, folded as the person leaves it for every launch: its help on `page` of the manual
    /// and what `end` holds at its right.
    pub fn own_block(&self, name: &'static str, page: &'static str, end: Option<AnyElement>, body: impl IntoElement, cx: &Context<Self>) -> AnyElement {
        let fold = cx.listener(move |this, _e, _w, cx| this.fold(name, cx));
        super::block_frame(name, page, Some((!self.block_folded(name), fold)), end, body)
    }
}
