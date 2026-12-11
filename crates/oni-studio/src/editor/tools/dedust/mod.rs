//! De-dust, a pane opened from its key in the bar: Automatic finds the specks and removes them, Dust & Scratches holds
//! the brush and the corrections laid; Done keeps them, Cancel puts back those it opened on.

pub mod auto;
pub mod brush;
pub mod corrections;

use crate::ds::theme::{self, px};
use crate::editor::disc::Disc;
use crate::studio::Studio;
use gpui::{Context, Div, div, prelude::*};

impl Studio {
    pub fn dedust_pane(&self, cx: &Context<Self>) -> Div {
        let auto = self.own_block(oni_i18n::marked("Automatic"), "de-dust", None, self.finder_block(cx), cx);
        let dust = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(self.disc_row(Disc::Brush, cx)).children(self.laid_list(cx));
        div().flex().flex_col().child(auto).child(self.own_block(oni_i18n::marked("Dust & Scratches"), "de-dust", None, dust, cx))
    }
}
