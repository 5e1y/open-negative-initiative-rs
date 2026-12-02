//! The clear film the scratches of a roll with no film base are measured against, picked on the photo in their own tool:
//! Colour's pick moves the blacks of every frame, this one no pixel.

use super::*;
use oni_settings::PipelineSettings;

impl Scratching {
    /// The pick let go; whether it was armed.
    pub(in crate::app) fn disarm(&mut self) -> bool {
        std::mem::take(&mut self.armed)
    }
}

impl Ctl {
    /// The key: armed, the photo's next click picks; pressed again, it lets go.
    pub(super) fn clear_film_toggled(self: &Rc<Self>) {
        {
            let mut s = self.state.borrow_mut();
            let asked = scratch::base::apart(s.store.settings());
            s.scratching.armed = asked && !s.scratching.armed;
        }
        self.publish_dedust();
        self.publish_film_base();
    }

    /// Whether the photo's next click picks the clear film; an undo that gives the roll its film base back ends it.
    pub(in crate::app) fn clear_film_armed(&self) -> bool {
        let armed = {
            let s = self.state.borrow();
            s.scratching.armed && scratch::base::apart(s.store.settings())
        };
        armed && self.scratching()
    }

    pub(super) fn publish_clear_film(&self, g: &crate::Scratches) {
        let s = self.state.borrow();
        let settings = s.store.settings();
        g.set_film_asked(scratch::base::apart(settings));
        g.set_film_picked(settings.clear_film.is_some());
        g.set_film_armed(s.scratching.armed);
    }

    /// The clear film `read` on the settings `start`: its light kept on every frame of the roll, one step.
    pub(in crate::app) fn clear_film_read(self: &Rc<Self>, path: &str, start: &PipelineSettings, read: Option<[f32; 3]>) {
        let title = tr("Pick the Clear Film");
        let light = read.and_then(|read| scratch::base::picked(start, read));
        let members: Vec<String> = {
            let mut s = self.state.borrow_mut();
            if s.open_path() != Some(path) {
                return;
            }
            match s.store.roll_key() {
                Some(key) => s.store.measured_with(key).into_iter().collect(),
                None => vec![path.to_string()],
            }
        };
        let Some(light) = light else {
            return self.told(title, tr("Nothing could be read there: click inside the photo, on clear film."));
        };
        self.gesture_as(title, &members, |store| store.lay_clear_film(light, title));
        self.publish_dedust();
    }
}
