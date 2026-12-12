//! Where a folder out of reach seems to be now, by the volume and file id the library keeps of each of its folders:
//! read off the interface thread as the library changes, looked for as the folder shown, its state or the disks change.

use crate::studio::Studio;
use gpui::{Context, Window};
use oni_library::navigator::Computer;
use oni_library::paths;
use oni_library::places::{self, Lead, Places};
use oni_library::presence::{Away, Presence};

/// The folder last looked for with its state, the disks mounted and the library's place holding it, the lead found,
/// the library's folders whose identities were last read, and the checks of a place asked, the latest alone answering.
#[derive(Default)]
pub struct Leads {
    looked: Option<(String, Presence, Option<Vec<String>>, Option<places::Place>)>,
    lead: Option<Lead>,
    looks: u64,
    noted: Vec<String>,
    checks: u64,
}

impl Leads {
    /// A check of a place asked, its turn returned: an answer acts only while its turn is the latest.
    pub(crate) fn check(&mut self) -> u64 {
        self.checks += 1;
        self.checks
    }

    pub(crate) fn latest(&self, turn: u64) -> bool {
        self.checks == turn
    }
}


/// The banner's words on a lead: the volume renamed, or the folder found under another name or place.
pub fn lead_words(lead: &Lead) -> String {
    let (from, to) = (paths::name(&lead.from), paths::name(&lead.to));
    let (from, to) = (from.trim_end_matches(['/', '\\']), to.trim_end_matches(['/', '\\']));
    if lead.volume {
        oni_i18n::tr!("“{from}” seems to have become “{to}”.", from = oni_i18n::named(from), to = oni_i18n::named(to))
    } else if from != to {
        oni_i18n::tr!("It seems to have become “{place}”.", place = oni_i18n::named(to))
    } else {
        oni_i18n::tr!("It seems to be in “{place}” now.", place = oni_i18n::named(&paths::name(&paths::parent(&lead.to))))
    }
}

/// `work` run on a thread of its own, as a disk asleep may hold it, its answer handed to `then` on the studio.
pub(crate) fn aside<T: Send + 'static>(name: &str, work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(&mut Studio, T, &mut Context<Studio>) + 'static, cx: &mut Context<Studio>) {
    let (tx, rx) = futures::channel::oneshot::channel();
    if std::thread::Builder::new().name(name.into()).spawn(move || drop(tx.send(work()))).is_err() {
        return;
    }
    cx.spawn(async move |this, cx| {
        let Ok(answer) = rx.await else { return };
        let _ = this.update(cx, |this, cx| then(this, answer, cx));
    })
    .detach();
}

impl Studio {
    /// Where the folder out of reach shown seems to be now, once looked for.
    pub fn lead(&self) -> Option<&Lead> {
        let (folder, presence) = self.away_shown()?;
        let leads = &self.gallery.leads;
        leads.looked.as_ref().filter(|l| l.0 == *folder && l.1 == *presence).and(leads.lead.as_ref())
    }

    /// The library's identities and the lead of the folder shown brought up to date; reads no disk on this thread.
    pub fn lay_leads(&mut self, cx: &mut Context<Self>) {
        self.note_places(cx);
        self.look_for_lead(cx);
    }

    /// Each library folder's volume and file id read again once the library lists other folders, written where the
    /// library was read from a file and one changed.
    fn note_places(&mut self, cx: &mut Context<Self>) {
        let Some(nav) = self.gallery.sides.nav.as_ref().filter(|n| n.kept) else { return };
        let listed: Vec<String> = nav.library.places.iter().map(|p| p.path.clone()).collect();
        if listed == self.gallery.leads.noted {
            return;
        }
        self.gallery.leads.noted = listed;
        let (library, identify) = (nav.library.clone(), places::system());
        aside("places", move || library.noted(|p| places::place(p, &identify)), |this, noted: Places, cx| {
            let support = this.support.clone();
            // A support folder removed meanwhile, a check's own, is not made again.
            let Some(nav) = this.gallery.sides.nav.as_mut().filter(|n| n.kept && support.is_dir()) else { return };
            if nav.library.take_identities(&noted) && let Err(e) = nav.library.save(&support) {
                this.notice.tell(oni_i18n::tr("Something Went Wrong"), oni_i18n::tr!("The library cannot be saved: {error}", error = e));
                cx.notify();
            }
        }, cx);
    }

    /// The folder out of reach shown looked for by the library's identities, each time it, its state or the disks
    /// mounted change; a folder there, or one refused, has none.
    fn look_for_lead(&mut self, cx: &mut Context<Self>) {
        let Some(library) = self.gallery.sides.nav.as_ref().map(|n| n.library.clone()) else { return };
        // A lead reads the place's identity, so one forgotten or newly noted is looked for anew.
        let held = |f: &str| library.holding(f).and_then(|h| library.places.iter().find(|p| p.path == h)).cloned();
        let key = self.away_shown().map(|(f, p)| (f.clone(), *p, self.gallery.sides.mounted.clone(), held(f)));
        let leads = &mut self.gallery.leads;
        if leads.looked == key {
            return;
        }
        (leads.looked, leads.lead, leads.looks) = (key.clone(), None, leads.looks + 1);
        let Some((folder, _, mounted, _)) = key.filter(|(_, p, _, _)| matches!(p, Presence::Missing | Presence::Offline(Away::Disconnected))) else {
            return;
        };
        let (turn, identify) = (leads.looks, places::system());
        let look = move || library.lead(&folder, &Computer::system(), &mounted.unwrap_or_default(), &identify);
        aside("leads", look, move |this, lead, cx| {
            if this.gallery.leads.looks == turn && this.gallery.leads.lead != lead {
                this.gallery.leads.lead = lead;
                cx.notify();
            }
        }, cx);
    }

    /// The banner's Follow: the lead checked by its photos as a folder picked by hand would be.
    pub fn follow_lead(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(lead) = self.lead().cloned() {
            self.check_moved(lead.from, lead.to, lead.volume, window, cx);
        }
    }

    /// A folder followed from `from` to `to`: the folder shown under it read again where it went, looked for anew.
    pub(crate) fn shown_followed(&mut self, from: &str, to: &str, cx: &mut Context<Self>) {
        (self.gallery.leads.looked, self.gallery.leads.lead) = (None, None);
        if let Some((shown, _)) = self.gallery.unreached.clone().filter(|(f, _)| paths::holds(from, f)) {
            self.open_folder(std::path::Path::new(&paths::moved(&shown, from, to)), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn of_two_checks_asked_only_the_latest_answers() {
        let mut leads = super::Leads::default();
        let (first, second) = (leads.check(), leads.check());
        assert!(leads.latest(second), "the last asked answers");
        assert!(!leads.latest(first), "twin: an earlier check's answer is left unheard, so a double press follows once");
    }
}
