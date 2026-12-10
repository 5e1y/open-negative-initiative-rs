//! The Roll tab's blocks past the parameters', as the app lays them: Film Type and Film Stock, each a block that folds
//! as the parameters' do.

use crate::ds;
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Stateful, Styled, div, prelude::*};
use crate::theme::px;
use oni_i18n::tr;
use oni_settings::ConversionMode;

/// The blocks the panel lays itself, past the parameters': a roll's identity, which Prepare chose.
pub const OWN: [&str; 2] = [oni_i18n::marked("Film Type"), "Film Stock"];

impl Studio {
    /// Film Type, then Film Stock but on a digital photo, between Prepared Roll and the parameters.
    pub fn roll_blocks(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let s = self.settings();
        let picked = |mode: ConversionMode| {
            let item = ds::segment(format!("film-type-{mode:?}"), crate::preparing::mode_name(mode), s.mode == mode);
            item.on_click(cx.listener(move |this, _e, _w, cx| this.film_type(mode, cx)))
        };
        let types = ds::segmented().children(ConversionMode::ALL.map(picked));
        let mut out = vec![self.own_block(oni_i18n::marked("Film Type"), None, types, cx)];
        let film = self.info_film().filter(|_| !s.mode.is_digital());
        let stock = |f| div().pb(px(theme::SPACE_XS)).child(self.roll_stock(&f, Some(s.mode), cx));
        out.extend(film.map(|f| self.own_block("Film Stock", None, stock(f), cx)));
        out
    }

    /// The open photo, or the gallery's selection, on another film type, one step.
    fn film_type(&mut self, mode: ConversionMode, cx: &mut Context<Self>) {
        let targets = self.targets();
        if self.settings().mode != mode && self.store.apply_mode(mode, &targets) > 0 {
            self.pasted(cx);
        }
    }

    /// A block the panel lays itself: its head folds it, its help mark and what `end` holds at its right.
    pub fn own_block(&self, name: &'static str, end: Option<Stateful<Div>>, body: impl IntoElement, cx: &Context<Self>) -> AnyElement {
        let open = !self.block_folded(name);
        let help = crate::helps::note(name).map(|n| ds::help_mark(format!("help-{name}"), n.into()));
        let head = ds::section_head(format!("block-{name}"), tr(name), Some(open)).children(help).child(div().flex_1()).children(end);
        let head = head.on_click(cx.listener(move |this, _e, _w, cx| this.fold(name, cx)));
        let block = div().flex().flex_col().p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR)).child(head);
        block.when(open, |d| d.child(div().pt(px(theme::SPACE_SM)).child(body))).into_any_element()
    }
}
