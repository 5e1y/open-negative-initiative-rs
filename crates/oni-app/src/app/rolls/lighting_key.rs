//! Lighting's Auto key: each frame shown measured off the interface thread for its own White point, then laid as one
//! step, shown on its slider like any hand's; Exposure stays where it is.

use super::{Ctl, with_shell};
use crate::PanelState;
use oni_i18n::tr;
use oni_settings::PipelineSettings;
use slint::ComponentHandle;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

thread_local! {
    /// A measure under way, so a second press waits for it; the interface thread's alone.
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}

impl Ctl {
    /// The open frame, or the frames edited together, each measured on its own settings: the open one live, the
    /// others as their sidecars hold them.
    pub(in crate::app) fn auto_lighting(self: &Rc<Self>) {
        if RUNNING.get() || self.busy_said(tr("Auto")) {
            return;
        }
        let frames: Vec<(String, PipelineSettings)> = {
            let s = self.state.borrow();
            let Some(open) = s.open_path().map(str::to_string) else { return };
            self.together_paths()
                .unwrap_or_else(|| vec![open.clone()])
                .into_iter()
                .map(|path| {
                    let settings = if path == open {
                        s.store.settings().clone()
                    } else {
                        let mosaic = oni_decode::decodes_via_mosaic(Path::new(&path));
                        oni_settings::sidecar::read(Path::new(&path), mosaic).map(|l| l.settings).unwrap_or_default()
                    };
                    (path, settings)
                })
                .collect()
        };
        RUNNING.set(true);
        self.publish_lighting();
        std::thread::spawn(move || {
            crate::decode_gate::in_background();
            let found: HashMap<String, f32> =
                frames.iter().filter_map(|(path, s)| crate::measuring::white_point(path, s).map(|white| (path.clone(), white))).collect();
            with_shell(move |c| {
                RUNNING.set(false);
                c.land_lighting(&found);
            });
        });
    }

    /// The measures laid, one undo step; none while a gesture moving files runs.
    fn land_lighting(self: &Rc<Self>, found: &HashMap<String, f32>) {
        self.publish_lighting();
        if found.is_empty() {
            return self.say(tr("Auto found nothing to read on this photo."));
        }
        if self.busy_said(tr("Auto")) {
            return;
        }
        let touched: Vec<String> = found.keys().cloned().collect();
        {
            let mut s = self.state.borrow_mut();
            s.store.auto_white_point(found);
            s.last_change = Some(std::time::Instant::now());
        }
        self.landed(&touched);
    }

    fn publish_lighting(&self) {
        if let Some(w) = self.window() {
            w.global::<PanelState>().set_lighting(RUNNING.get());
        }
    }
}
