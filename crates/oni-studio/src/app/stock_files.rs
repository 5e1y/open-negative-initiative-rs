//! The person's stock and paper files in the support folder's `Stocks`, read before any photo renders and watched while
//! the studio runs (`oni_engine::stock_files`): each catalogue read again put in use, menus and canvas following.

use crate::studio::Studio;
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use gpui::Context;
use oni_engine::stock_files::{self, Watching};
use oni_pipeline::stocks::{Reloaded, Told};
use std::path::Path;

/// The folder's watch, what its first read refused, and the catalogues read again since.
pub struct Watch {
    watching: Watching,
    refused: Vec<Told>,
    reloads: UnboundedReceiver<Reloaded>,
}

impl Watch {
    /// The folder under `support` read, its catalogue put in use, then watched.
    pub fn start(support: &Path) -> Watch {
        let (tx, reloads) = unbounded();
        let (watching, refused) = stock_files::start(support, move |r| {
            let _ = tx.unbounded_send(r);
        });
        Watch { watching, refused, reloads }
    }

    /// The studio told what the first read refused, then each catalogue read again laid as it lands, for as long as
    /// the studio stands.
    pub fn listen(self, cx: &mut Context<Studio>) {
        let Watch { watching, refused, mut reloads } = self;
        cx.spawn(async move |studio, cx| {
            let _watching = watching;
            let _ = studio.update(cx, |s, cx| s.stocks_refused(&refused, cx));
            while let Some(r) = reloads.next().await {
                if studio.update(cx, |s, cx| s.stocks_changed(r, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }
}

impl Studio {
    /// A catalogue read from the person's files put in use: the menus laid again on it and the open photo shown again,
    /// every refusal told.
    fn stocks_changed(&mut self, reloaded: Reloaded, cx: &mut Context<Self>) {
        oni_settings::stocks::install(reloaded.catalogue);
        self.offer();
        self.stocks_refused(&reloaded.refused, cx);
        cx.notify();
    }

    /// Each file refused, told by its name.
    fn stocks_refused(&mut self, refused: &[Told], cx: &mut Context<Self>) {
        if refused.is_empty() {
            return;
        }
        self.notice.tell(oni_i18n::tr("Stock files"), refused.iter().map(stock_files::told).collect::<Vec<_>>().join("\n"));
        cx.notify();
    }
}
