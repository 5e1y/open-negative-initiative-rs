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

impl Studio {
    /// Why the gallery shows nothing, as a title, the words under it and the key to the next step; none while it
    /// shows photos.
    pub fn emptiness(&self) -> Option<(String, String, Option<Next>)> {
        // A folder out of reach says why under its banner; one being read has said nothing yet.
        if !self.shown().is_empty() || self.away_shown().is_some() || self.loading.reading.is_some() {
            return None;
        }
        let f = &self.gallery.filter;
        let project = self.projects.showing.is_some();
        Some(match f.medal {
            Some(m) if !self.gallery.trash_open && (project || (f.body.is_none() && f.lens.is_none())) => {
                let title = oni_i18n::tr!("No {medal} Photos", medal = oni_engine::medals::medal(m));
                (title, tr("Choose All Photos in the rating filter to show every photo.").into(), None)
            }
            _ if f.cuts() && !self.gallery.trash_open && !project => {
                (tr("No Photos Match").into(), tr("Set Medals, Camera and Lens back to All to show every photo.").into(), None)
            }
            _ if project => {
                let said = tr("Make a project here, then add photos to it in the Archive: Add to Project is in their right-click menu.");
                (tr("No Photos in a Project").into(), said.into(), Some(Next::NewProject))
            }
            _ if self.gallery.trash_open => {
                (tr("ONI Trash Is Empty").into(), tr("A photo deleted in ONI waits here, its file untouched, until it is restored.").into(), None)
            }
            _ => (tr("No Photos").into(), tr("No photo under this folder.").into(), Some(Next::OpenFolder)),
        })
    }

    /// The empty gallery's words centred in the grid, its key under them.
    pub fn empty_grid(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let (title, said, next) = self.emptiness()?;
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
