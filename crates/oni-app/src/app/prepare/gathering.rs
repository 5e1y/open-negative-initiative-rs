//! The frames a roll gesture gathers: the picked frame's folder kept to its own roll, the rest of the folder left out.

use super::*;

impl Ctl {
    /// `roll(of:)`: the frame's gallery group read off this thread, kept to its own roll; a project's
    /// band, which lays every roll in one run, gives the photos of the frame's folder alone.
    pub(in crate::app) fn roll_of(self: &Rc<Self>, targets: Vec<String>, then: impl FnOnce(&Rc<Ctl>, Vec<String>, usize) + Send + 'static) {
        let gather = self.gathering(targets);
        std::thread::spawn(move || {
            let (paths, left) = gather();
            with_shell(move |c| then(c, paths, left));
        });
    }

    /// The frames `roll_of` gathers and how many of the folder it leaves out, read on whatever thread calls it.
    pub(super) fn gathering(&self, targets: Vec<String>) -> impl FnOnce() -> (Vec<String>, usize) + Send + 'static {
        let folder: Option<Vec<String>> = {
            let s = self.state.borrow();
            match targets.as_slice() {
                [picked] => s.org.bands.iter().find(|b| b.entries.iter().any(|e| &e.path == picked)).map(|b| {
                    let roll = oni_library::paths::parent(picked);
                    let kept = |e: &&oni_library::Entry| !s.org.projects_surface || oni_library::paths::parent(&e.path) == roll;
                    b.entries.iter().filter(kept).map(|e| e.path.clone()).collect()
                }),
                _ => None,
            }
        };
        move || match folder {
            Some(folder) => {
                let own = own_roll(&targets[0], &folder, roll_membership::reference);
                let left = folder.len() - own.len();
                (own, left)
            }
            None => (targets, 0),
        }
    }
}
