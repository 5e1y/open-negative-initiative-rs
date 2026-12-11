//! The corrections as a grid of the dust each covers, its number under it: as many tiles a row as the pane holds,
//! widened to fill it; the hand on one shows that correction alone on the canvas and the key that takes it away.

use crate::ds::theme::{self, c, px};
use crate::ds::tip::Told;
use crate::studio::Studio;
use gpui::{AnyElement, Context, ObjectFit, SharedString, div, img, prelude::*};
use oni_i18n::tr;
use oni_settings::id::Id;

/// The pane's room inside a block.
const ROOM: f32 = theme::PANEL_WIDTH - 2.0 * theme::SPACE_MD;
/// The remove key's glyph.
const GLYPH: f32 = 12.0;

/// A row of `width` points: as many tiles as it holds at their least side a gap apart, and their side widened to fill
/// it, in whole points.
pub(crate) fn grid(width: f32) -> (usize, f32) {
    let gap = theme::SPACE_XS;
    let columns = (((width + gap) / (theme::DUST_ORIGINAL + gap)).floor() as usize).max(1);
    (columns, ((width - (columns - 1) as f32 * gap) / columns as f32).floor())
}

impl Studio {
    /// Every correction of the photo as its tile, none when it holds none; the dust they lack asked as they show.
    pub fn dust_tiles(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let corrections = &self.settings().corrections;
        if corrections.is_empty() {
            return None;
        }
        self.ask_reminders(cx);
        let numbers = self.dust_numbers();
        let pending = self.dust_pending();
        let (columns, side) = grid(ROOM);
        let tiles: Vec<AnyElement> =
            corrections.iter().enumerate().map(|(at, k)| self.dust_tile(at, k.id, numbers[at], side, pending.contains(&at), cx)).collect();
        let mut tiles = tiles.into_iter();
        let rows = (0..corrections.len().div_ceil(columns)).map(|_| div().flex().gap(px(theme::SPACE_XS)).children(tiles.by_ref().take(columns)));
        Some(div().id("dust-tiles").flex().flex_col().gap(px(theme::SPACE_XS)).children(rows.collect::<Vec<_>>()).into_any_element())
    }

    /// Correction `at`'s tile: its dust, faded while its patch is coming, its number, warned and told where the patch
    /// is a plain tile shifted beside the stroke, and under the hand its key.
    fn dust_tile(&self, at: usize, id: Id, number: usize, side: f32, pending: bool, cx: &Context<Self>) -> AnyElement {
        let under = self.editor.dust.hovered == Some(id);
        let dust = self.editor.dust.reminder(id).map(|i| img(i).size_full().object_fit(ObjectFit::Cover));
        let well = div().size(px(side)).rounded(px(theme::DUST_RADIUS)).overflow_hidden().bg(c(theme::CONTRAST_EDGE)).children(dust);
        let well = well.when(pending, |d| d.opacity(theme::DISABLED));
        let remove = crate::ds::mini(format!("dust-remove-{at}"), None, None, true).child(crate::ds::icons::icon("cross", GLYPH, theme::DESTRUCTIVE));
        let remove = remove.opacity(if under { 1.0 } else { 0.0 }).told(tr("Remove This Correction"));
        let remove = remove.on_click(cx.listener(move |this, _e, _w, cx| {
            this.editor.dust.hovered = None;
            this.unlay(at, cx);
        }));
        let fallback = self.copied(id).is_some_and(|k| k.fallback);
        let ink = if fallback { theme::WARNING } else { theme::TEXT_SECONDARY };
        let number = div().flex_1().text_size(px(theme::CAPTION_SIZE)).text_color(c(ink)).child(number.to_string());
        let foot = div().h(px(theme::DUST_UNDER)).flex().items_center().child(number).child(remove);
        let tile = div().id(SharedString::from(format!("dust-tile-{at}"))).relative().w(px(side)).flex().flex_col().gap(px(theme::SPACE_XXS));
        let tile = tile.child(well).child(foot).child(crate::ds::geom::probe(format!("dust-tile-{at}")));
        let tile = tile.when(fallback, |t| t.told(tr("No good match was found nearby — this patch is a plain shifted tile, not a real structural match.")));
        tile.on_hover(cx.listener(move |this, over: &bool, _w, cx| this.hover_dust(id, *over, cx))).into_any_element()
    }

    /// The hand on correction `id`'s tile, or leaving it.
    fn hover_dust(&mut self, id: Id, over: bool, cx: &mut Context<Self>) {
        let hovered = &mut self.editor.dust.hovered;
        match (over, *hovered == Some(id)) {
            (true, _) => *hovered = Some(id),
            (false, true) => *hovered = None,
            (false, false) => return,
        }
        cx.notify();
    }

    /// The corrections whose patch is still coming: neither on disk nor failed.
    pub(crate) fn dust_pending(&self) -> Vec<usize> {
        oni_engine::heal::pending(&oni_engine::patches::caches(), self.settings(), &Default::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tiles_fill_the_pane_at_their_least_side_or_more() {
        for width in [60.0, 230.0, 308.0, 600.0] {
            let (columns, side) = grid(width);
            let row = columns as f32 * side + (columns - 1) as f32 * theme::SPACE_XS;
            assert!(side >= theme::DUST_ORIGINAL.min(width) && side == side.round() && row <= width && width - row < columns as f32, "{width}: {columns} of {side}");
        }
        assert_eq!(grid(308.0), (5, 58.0));
        // A row counted on the least side alone, its gaps left out, squeezes the tiles under it.
        let wrong = |w: f32| (w / theme::DUST_ORIGINAL).floor();
        assert!((230.0 - (wrong(230.0) - 1.0) * theme::SPACE_XS) / wrong(230.0) < theme::DUST_ORIGINAL, "twin: the gaps must count");
    }
}
