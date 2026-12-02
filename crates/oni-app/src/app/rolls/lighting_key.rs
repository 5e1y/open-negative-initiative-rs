//! Lighting's Auto key: each frame shown measured off the interface thread for its own White point, then laid as one
//! step, shown on its slider like any hand's; Exposure stays where it is.

use super::{Ctl, with_shell};
use crate::app::gestures::Aloft;
use crate::PanelState;
use oni_i18n::tr;
use slint::ComponentHandle;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

thread_local! {
    /// A measure under way, from its press to its landing, so a second press waits for it; the interface thread's alone.
    static RUNNING: Cell<bool> = const { Cell::new(false) };
}

/// The measures found, posted to their landing as the measuring thread lets them go, a panic included: the key is
/// never held for good.
struct Found(Aloft, HashMap<String, f32>);

impl Drop for Found {
    fn drop(&mut self) {
        let (aloft, found) = (self.0, std::mem::take(&mut self.1));
        with_shell(move |c| c.land_lighting(aloft, found));
    }
}

impl Ctl {
    /// The open frame, or the frames edited together, each measured on its own settings: the open one live, the
    /// others as their sidecars hold them.
    pub(in crate::app) fn auto_lighting(self: &Rc<Self>) {
        if RUNNING.get() || self.busy_said(tr("Auto")) {
            return;
        }
        let (paths, open) = {
            let s = self.state.borrow();
            let Some(open) = s.open_path().map(str::to_string) else { return };
            (self.together_paths().unwrap_or_else(|| vec![open.clone()]), (open, s.store.settings().clone()))
        };
        RUNNING.set(true);
        self.publish_lighting();
        let aloft = self.take_off();
        std::thread::spawn(move || {
            crate::decode_gate::in_background();
            let mut found = Found(aloft, HashMap::new());
            // The open frame on its live settings, the others on their own sidecars, read here as a card reads slowly.
            for path in paths {
                let settings = if path == open.0 {
                    open.1.clone()
                } else {
                    let mosaic = oni_decode::decodes_via_mosaic(Path::new(&path));
                    oni_settings::sidecar::read(Path::new(&path), mosaic).map(|l| l.settings).unwrap_or_default()
                };
                if let Some(white) = crate::measuring::white_point(&path, &settings) {
                    found.1.insert(path, white);
                }
            }
        });
    }

    /// The measures laid, one undo step, where their frames lie once no gesture on the disk runs; the key held until then.
    fn land_lighting(self: &Rc<Self>, aloft: Aloft, found: HashMap<String, f32>) {
        let found = self.moved_since(aloft).keyed(found);
        if self.landing_held() {
            return self.after_disk(move |c| c.land_lighting(aloft, found));
        }
        self.touched_down(aloft);
        RUNNING.set(false);
        self.publish_lighting();
        if found.is_empty() {
            return self.say(tr("Auto found nothing to read on this photo."));
        }
        let touched: Vec<String> = found.keys().cloned().collect();
        self.state.borrow_mut().last_change = Some(std::time::Instant::now());
        self.gesture_as(tr("Auto"), &touched, |store| store.auto_white_point(&found));
    }

    fn publish_lighting(&self) {
        if let Some(w) = self.window() {
            w.global::<PanelState>().set_lighting(RUNNING.get());
        }
    }
}
