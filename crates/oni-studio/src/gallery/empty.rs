//! The gallery when it shows no photo: what holds them back and how to show them, a key to the next step where one
//! leads there.

use crate::ds;
use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use gpui::{AnyElement, Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
use oni_i18n::tr;

/// The key under an empty gallery's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    OpenFolder,
    NewProject,
}

/// What a gallery showing no photo says, as a title, the words under it and the key to the next step: a filter hiding
/// every photo, an empty project or ONI Trash, no folder open, or a folder holding none.
fn said(f: &oni_engine::library::Filter, trash: bool, project: bool, folder: bool) -> (String, String, Option<Next>) {
    match f.medal {
        Some(m) if !trash && (project || (f.body.is_none() && f.lens.is_none())) => {
            let title = oni_i18n::tr!("No {medal} Photos", medal = oni_engine::medals::medal(m));
            (title, tr("Choose All Photos in the rating filter to show every photo.").into(), None)
        }
        _ if f.cuts() && !trash && !project => (tr("No Photos Match").into(), tr("Set Medals, Camera and Lens back to All to show every photo.").into(), None),
        _ if project => {
            let said = tr("Make a project here, then add photos to it in the Archive: Add to Project is in their right-click menu.");
            (tr("No Photos in a Project").into(), said.into(), Some(Next::NewProject))
        }
        _ if trash => (tr("ONI Trash Is Empty").into(), tr("A photo deleted in ONI waits here, its file untouched, until it is restored.").into(), None),
        _ if !folder => {
            let said = tr("Click a folder in the column to open it: every photo under it shows here. Nothing is copied or moved.");
            (tr("No Folder Open").into(), said.into(), Some(Next::OpenFolder))
        }
        _ => (tr("No Photos").into(), tr("No photo under this folder.").into(), Some(Next::OpenFolder)),
    }
}

impl Studio {
    /// Why the gallery shows nothing, as a title, the words under it and the key to the next step; none while it
    /// shows photos.
    pub fn emptiness(&self) -> Option<(String, String, Option<Next>)> {
        self.emptiness_among(&self.shown())
    }

    /// `emptiness` with the photos `shown`.
    fn emptiness_among(&self, shown: &[usize]) -> Option<(String, String, Option<Next>)> {
        // A folder out of reach says why under its banner; one being read has said nothing yet.
        if !shown.is_empty() || self.away_shown().is_some() || self.loading.reading.is_some() {
            return None;
        }
        Some(said(&self.gallery.filter, self.gallery.trash_open, self.projects.showing.is_some(), self.folder_shown().is_some()))
    }

    /// The empty gallery's words centred in the grid, its key under them.
    pub fn empty_grid(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let (title, said, next) = self.emptiness_among(&self.gallery.frame.shown)?;
        let key = next.map(|next| {
            let label = match next {
                Next::OpenFolder => tr("Open Folder…"),
                Next::NewProject => tr("New Project"),
            };
            ds::flat("empty-next", None, label, false, true).on_click(cx.listener(move |this, _e, window, cx| match next {
                Next::OpenFolder => this.ask_folder(window, cx),
                Next::NewProject => this.new_project_named(true, window, cx),
            }))
        });
        let words = div().flex().flex_col().items_center().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_LG)).text_center();
        let words = words.child(ds::heading(title)).child(div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(said));
        let words = words.children(key).child(crate::ds::geom::probe("empty-grid"));
        Some(div().absolute().inset_0().flex().items_center().justify_center().child(words).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gallery_with_no_folder_open_says_so_and_offers_one() {
        let none = oni_engine::library::Filter::default();
        let (title, _, next) = said(&none, false, false, false);
        assert_eq!((title.as_str(), next), ("No Folder Open", Some(Next::OpenFolder)));
        // Twins: a folder open that holds no photo, and the ONI Trash, say their own.
        assert_eq!(said(&none, false, false, true).0, "No Photos");
        assert_eq!(said(&none, true, false, false).0, "ONI Trash Is Empty");
    }
}
