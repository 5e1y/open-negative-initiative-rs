//! The person's stock and paper files in the support folder's `Stocks`, read before any photo renders and then watched
//! (`oni_engine::stock_files`): each catalogue read again put in use on the interface thread, menus, heroes and canvas following.

use super::*;
use oni_pipeline::stocks::{Reloaded, Told};

/// The watching thread's handle; dropping it ends the thread and the watch.
pub(in crate::app) use oni_engine::stock_files::Watching;

/// The folder read and its catalogue put in use, then watched; what it refuses is told once the shell stands.
pub(in crate::app) fn start(support: &Path) -> Watching {
    let (watching, refused) = oni_engine::stock_files::start(support, |reloaded| with_shell(move |c| c.stocks_changed(reloaded)));
    if !refused.is_empty() {
        with_shell(move |c| c.stocks_refused(&refused));
    }
    watching
}

impl Ctl {
    /// A catalogue read from the person's files put in use: the menus laid again on it, any lit stock let go, the open
    /// photo, its heroes and the roll's shown again on it, every refusal told.
    pub(in crate::app) fn stocks_changed(self: &Rc<Self>, reloaded: Reloaded) {
        oni_settings::stocks::install(reloaded.catalogue);
        {
            let mut s = self.state.borrow_mut();
            s.lit = None;
            s.render_anew();
        }
        self.lay_stock_menu("");
        self.lay_paper_menu();
        self.stock_picker_again();
        self.publish_roll_tab();
        self.publish_info();
        self.request_render();
        self.stocks_refused(&reloaded.refused);
    }

    /// Each file refused, told by its name, which the log masks.
    pub(in crate::app) fn stocks_refused(&self, refused: &[Told]) {
        for told in refused {
            self.told(&oni_engine::stock_files::title(), &oni_engine::stock_files::told(told));
        }
    }
}
