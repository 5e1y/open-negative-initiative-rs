//! The body and the lens the Kit names by default: picked in a card's menu, laid under every export's line where the
//! roll and the frame name none, and kept by a roll whose frames are written with its body.

use super::*;
use oni_library::collection::Gear;
use oni_settings::Film;
use std::collections::HashMap;

fn gear(kind: Kind) -> Gear {
    if kind == Kind::Camera { Gear::Body } else { Gear::Lens }
}

impl Ctl {
    /// A piece of the Kit made the default of its kind, or none when it was.
    pub(super) fn kit_prefer(&self, kind: GearKind, at: usize) {
        let kind = if kind == GearKind::Body { Kind::Camera } else { Kind::Lens };
        {
            let mut s = self.state.borrow_mut();
            let Some(name) = s.org.kit.kept.of(kind).nth(at).map(|p| p.name.clone()) else { return };
            s.org.collection.toggle_default(gear(kind), &name);
        }
        self.keep_gear();
        self.publish_kit();
    }

    /// The default named by its card while the Kit holds it, so none fills a line unseen.
    pub(super) fn kit_default(&self, kind: Kind) -> Option<String> {
        let s = self.state.borrow();
        let name = s.org.collection.default_of(gear(kind))?;
        s.org.kit.kept.named(kind, name).map(|p| p.name.clone())
    }

    pub(in crate::app) fn kit_defaults(&self) -> crate::export::Defaults {
        crate::export::Defaults { body: self.kit_default(Kind::Camera), lens: self.kit_default(Kind::Lens) }
    }

    /// Each roll whose lines show the default body, its own body empty, takes it; the rolls that did, by their film. A
    /// folder's roll keeps it in its marker; the rolls their frames alone name take it in one gesture, each its own body.
    pub(in crate::app) fn roll_default_bodies(self: &Rc<Self>, defaulted: Vec<(String, Film, String)>) -> Vec<oni_settings::Id> {
        let mut taken = Vec::new();
        if self.state.borrow().org.disk_busy.is_some() {
            return taken;
        }
        let mut rolls: Vec<(Roll, String)> = Vec::new();
        for (path, film, body) in defaulted {
            let roll = self.state.borrow().roll_at(&path).filter(|r| r.film.id == film.id && r.film.camera_body.as_deref().is_none_or(str::is_empty));
            if let Some(roll) = roll.filter(|r| !rolls.iter().any(|(o, _)| o.key() == r.key())) {
                rolls.push((roll, body));
            }
        }
        let shows = |c: &Rc<Ctl>, roll: &Roll, body: &str| {
            let first = roll.paths.first().map(String::as_str).unwrap_or_default();
            c.state.borrow().roll_at(first).is_some_and(|r| r.film.camera_body.as_deref() == Some(body) && r.marker == roll.marker)
        };
        let (marked, loose): (Vec<_>, Vec<_>) = rolls.into_iter().partition(|(r, _)| r.marker.is_some());
        for (roll, body) in marked {
            self.update_roll_of(roll.clone(), tr("Set Camera Body"), |f| f.camera_body = Some(body.clone()));
            if shows(self, &roll, &body) {
                taken.push(roll.film.id);
            }
        }
        if loose.is_empty() {
            return taken;
        }
        let bodies: HashMap<oni_settings::Id, String> = loose.iter().map(|(r, b)| (r.film.id, b.clone())).collect();
        let frames: Vec<String> = loose.iter().flat_map(|(r, _)| r.paths.clone()).collect();
        let label = tr("Set Camera Body");
        self.gesture_as(label, &frames, |store| store.lay_roll(&frames, None, move |s| bodied(s, &bodies), label));
        // Laid, or being laid by the gesture now on the disk.
        let laying = self.state.borrow().org.disk_busy.is_some();
        taken.extend(loose.iter().filter(|(r, b)| laying || shows(self, r, b)).map(|(r, _)| r.film.id));
        taken
    }
}

/// A frame's roll named by `bodies` takes its body, where it names none.
fn bodied(s: &mut oni_settings::PipelineSettings, bodies: &HashMap<oni_settings::Id, String>) {
    if let Some(film) = s.film.as_mut()
        && film.camera_body.as_deref().is_none_or(str::is_empty)
        && let Some(body) = bodies.get(&film.id)
    {
        film.camera_body = Some(body.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One gesture lays each roll's own default body: a frame takes its roll's, a frame of another roll none. Twin: a
    /// frame whose roll names a body keeps it.
    #[test]
    fn each_roll_takes_its_own_body_in_one_lay() {
        let (a, b) = (Film::new("A"), Film::new("B"));
        let bodies = HashMap::from([(a.id, "Nikon FM2".to_string())]);
        let on = |film: &Film| oni_settings::PipelineSettings { film: Some(film.clone()), ..Default::default() };
        let (mut on_a, mut on_b) = (on(&a), on(&b));
        bodied(&mut on_a, &bodies);
        bodied(&mut on_b, &bodies);
        assert_eq!(on_a.film.unwrap().camera_body.as_deref(), Some("Nikon FM2"));
        assert_eq!(on_b.film.unwrap().camera_body, None);
        let mut named = on(&Film { camera_body: Some("Leica M6".into()), ..a });
        bodied(&mut named, &bodies);
        assert_eq!(named.film.unwrap().camera_body.as_deref(), Some("Leica M6"));
    }
}
