//! The person's Kit on The Lens DB, as the app's: signed in through the system browser, the token read from the vault
//! at the first use that needs it, the copy kept in the support folder, which an export's EXIF reads offline.

use crate::studio::Studio;
use gpui::{Context, Entity, Task};
use oni_engine::kit::{TldbSite, landing::landing, vault};
use oni_engine::{system, timing};
use oni_i18n::{tr, trn};
use oni_library::collection::{Collection, Gear};
use oni_tldb::{Client, Failure, Kept, Kind, Piece, Read, Service, oauth};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The token as this run knows it.
#[derive(Default)]
enum Token {
    #[default]
    Unread,
    /// Being read on the vault's thread; what waits on it runs once it lands.
    Reading(Vec<Waiting>),
    Known(Option<String>),
}

type Waiting = Box<dyn FnOnce(&mut Studio, Option<Client>, &mut Context<Studio>)>;

/// Where a piece of the catalogue stands against the Kit and the sheet's picks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Kept,
    Added,
    Free,
}

#[derive(Default)]
pub struct Kit {
    site: TldbSite,
    pub kept: Kept,
    /// The names typed in ONI and the default body and lens.
    pub collection: Collection,
    token: Token,
    /// The vault's own thread, none in a run that asks no service.
    vault: Option<vault::Worker>,
    /// While a sign-in waits for the browser's return: the flag that cancels it.
    signing: Option<Arc<AtomicBool>>,
    pub found: Vec<Piece>,
    pub searched: String,
    pub typed: String,
    /// The latest search's number, so a slower earlier answer never replaces it.
    pub asked: u64,
    pub searching: bool,
    /// What the search's sheet added, sent to the Kit at its Done.
    pub picks: Vec<Piece>,
    pub sending: bool,
    pub picking: bool,
    pub kind_filter: Option<Kind>,
    /// How many photos name each piece, counted when they may have changed.
    pub counts: Option<oni_library::index::GearCounts>,
    pub note: String,
    pub field: Option<Entity<crate::field::Field>>,
    /// The search asked once the hand rests, or once the service's wait is over.
    pub settle: Option<Task<()>>,
    /// A 429's Retry-After: no call before this instant.
    pub not_before: Option<Instant>,
    /// The sign-in's page, kept in a scripted run's browser's place.
    pub browsed: Option<String>,
}

impl Kit {
    /// The copy and the collection read, the service `ONI_TLDB` names: thelensdb.com by default, its token in the
    /// system's keychain, or a simulated one whose worthless token lies in the support folder.
    pub fn load(support: &Path) -> Kit {
        let site = TldbSite::launch(support);
        let vault: Option<Arc<dyn vault::Vault>> = match &site {
            TldbSite::None => None,
            TldbSite::Real => Some(Arc::new(vault::Keychain)),
            TldbSite::Simulated(_) => Some(Arc::new(vault::Folder(support.to_path_buf()))),
        };
        let (kept, collection) = (Kept::load(support), Collection::load(support));
        Kit { site, kept, collection, vault: vault.map(vault::Worker::new), ..Kit::default() }
    }

    /// The service the Kit asks, none when this run asks none.
    pub fn service(&self) -> Option<Service> {
        let site = match &self.site {
            TldbSite::None => return None,
            TldbSite::Real => oni_tldb::SITE,
            TldbSite::Simulated(site) => site.as_str(),
        };
        Some(Service::new(site, oni_engine::updates::version()))
    }

    /// Signed in as the interface shows it: the token once read, the copy's mark until then.
    pub fn linked(&self) -> bool {
        match &self.token {
            Token::Known(token) => token.is_some(),
            Token::Unread | Token::Reading(_) => self.vault.is_some() && self.kept.signed_in(),
        }
    }

    pub fn waiting(&self) -> bool {
        self.signing.is_some()
    }

    /// What is left of the wait the service asked, none once over.
    pub fn held(&self) -> Option<Duration> {
        self.not_before.and_then(|at| at.checked_duration_since(Instant::now())).filter(|left| !left.is_zero())
    }

    pub fn mark(&self, p: &Piece) -> Mark {
        let key = p.key();
        if self.kept.items.iter().any(|h| h.key() == key) {
            Mark::Kept
        } else if self.picks.iter().any(|h| h.key() == key) {
            Mark::Added
        } else {
            Mark::Free
        }
    }

    /// The default named by its card while the Kit holds it, so none fills a line unseen.
    pub fn default_of(&self, kind: Kind) -> Option<String> {
        let name = self.collection.default_of(gear(kind))?;
        self.kept.named(kind, name).map(|p| p.name.clone())
    }

    /// The sheet's words, answers, filters and picks forgotten, as a sheet opened again starts bare.
    pub fn clear_search(&mut self) {
        self.asked += 1;
        (self.found, self.picks, self.searching, self.settle) = (Vec::new(), Vec::new(), false, None);
        self.searched.clear();
        self.typed.clear();
        self.kind_filter = None;
    }
}

pub fn gear(kind: Kind) -> Gear {
    if kind == Kind::Camera { Gear::Body } else { Gear::Lens }
}

/// `work` on a thread of its own, its answer handed to `then` on the interface thread.
pub fn off<T: Send + 'static>(cx: &mut Context<Studio>, work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(&mut Studio, T, &mut Context<Studio>) + 'static) {
    let (tx, rx) = futures::channel::oneshot::channel();
    std::thread::spawn(move || drop(tx.send(work())));
    cx.spawn(async move |this, cx| {
        if let Ok(answer) = rx.await {
            let _ = this.update(cx, |s, cx| then(s, answer, cx));
        }
    })
    .detach();
}

impl Studio {
    /// The service's client, none until the token is read or when signed out.
    pub fn kit_client(&self) -> Option<Client> {
        let Token::Known(Some(token)) = &self.kit.token else { return None };
        Some(Client { service: self.kit.service()?, token: token.clone() })
    }

    /// `then` handed the client once the token is known, none when signed out: the vault is read once, at the first
    /// call, and the Kit read again once it lands.
    pub fn kit_with_client(&mut self, then: impl FnOnce(&mut Studio, Option<Client>, &mut Context<Studio>) + 'static, cx: &mut Context<Self>) {
        let kit = &mut self.kit;
        if matches!(kit.token, Token::Unread) {
            match kit.vault.as_ref().filter(|_| kit.kept.signed_in()) {
                Some(worker) => {
                    timing::line("tldb: the token is read from the vault at its first use");
                    let (tx, rx) = futures::channel::oneshot::channel();
                    worker.run(move |vault| drop(tx.send(vault.read())));
                    cx.spawn(async move |this, cx| {
                        let token = rx.await.ok().flatten();
                        let _ = this.update(cx, |s, cx| s.kit_unlocked(token, cx));
                    })
                    .detach();
                    kit.token = Token::Reading(Vec::new());
                }
                None => kit.token = Token::Known(None),
            }
        }
        if let Token::Reading(waiting) = &mut kit.token {
            return waiting.push(Box::new(then));
        }
        let client = self.kit_client();
        then(self, client, cx);
    }

    /// The vault's answer; a sign-in or a sign-out since stands over it. With no token, the copy says signed out.
    fn kit_unlocked(&mut self, token: Option<String>, cx: &mut Context<Self>) {
        let waiting = match std::mem::take(&mut self.kit.token) {
            Token::Reading(waiting) => waiting,
            other => return self.kit.token = other,
        };
        if token.is_none() {
            timing::line("tldb: no token in the vault, so the Kit is signed out");
            (self.kit.searching, self.kit.sending) = (false, false);
            self.kit.kept.signed = Some(false);
            self.kit_save();
        }
        self.kit.token = Token::Known(token);
        for then in waiting {
            let client = self.kit_client();
            then(self, client, cx);
        }
        self.kit_refresh(cx);
        cx.notify();
    }

    fn kit_save(&self) {
        if let Err(e) = self.kit.kept.save(&self.support) {
            timing::line(&format!("the Kit's copy is not kept: {:?}", e.kind()));
        }
    }

    /// The Kit read again once the token is known; an unchanged one costs the service no body.
    pub fn kit_refresh(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.kit_client() else { return };
        if self.kit.held().is_some() {
            return;
        }
        let etag = self.kit.kept.etag.clone();
        off(cx, move || client.kit(etag.as_deref()), Studio::kit_read);
    }

    fn kit_read(&mut self, read: Result<Read, Failure>, cx: &mut Context<Self>) {
        match read {
            Ok(Read::Fresh { kit, etag }) => self.kit_keep(kit, etag),
            Ok(Read::Same) => self.kit.note.clear(),
            Err(f) => self.kit_failed(f),
        }
        cx.notify();
    }

    /// The Kit as the service answered it replaces the copy whole, merged records included.
    pub fn kit_keep(&mut self, kit: oni_tldb::Kit, etag: Option<String>) {
        self.kit.kept = Kept { account: kit.account.display_name, items: kit.items, etag, signed: Some(true) };
        self.kit.note = match kit.not_found.len() {
            0 => String::new(),
            n => trn("A piece is no longer in the catalogue and was left out.", "{n} pieces are no longer in the catalogue and were left out.", n as u64),
        };
        self.kit_save();
    }

    pub fn failure_note(failure: &Failure) -> String {
        match failure {
            Failure::SignedOut => tr("The Lens DB signed ONI out: the Kit last read is still offered in the EXIF.").into(),
            Failure::Wait(s) => tr!("The Lens DB asks ONI to wait {s} s before asking again.", s = s),
            Failure::Down(e) => {
                timing::line(&format!("The Lens DB is not reached: {e}"));
                tr("The Lens DB cannot be reached: the Kit shown is the one last read.").into()
            }
            Failure::Refused(e) => {
                timing::line(&format!("The Lens DB refused a request: {e}"));
                tr("The Lens DB refused ONI's request.").into()
            }
        }
    }

    /// A token the service no longer knows signs ONI out, the copy kept as the contract asks; a wait holds every call.
    pub fn kit_failed(&mut self, failure: Failure) {
        self.kit.note = Self::failure_note(&failure);
        match failure {
            Failure::SignedOut => {
                self.kit_forget(false);
                self.kit.kept.signed = Some(false);
                self.kit_save();
            }
            Failure::Wait(seconds) => self.kit.not_before = Some(Instant::now() + Duration::from_secs(seconds)),
            Failure::Down(_) | Failure::Refused(_) => {}
        }
    }

    /// A sign-in's token, kept in the vault on its thread and marked on the copy.
    fn kit_keep_token(&mut self, token: String) {
        self.kit.token = Token::Known(Some(token.clone()));
        self.kit.kept.signed = Some(true);
        self.kit_save();
        if let Some(worker) = &self.kit.vault {
            worker.run(move |vault| {
                if let Err(e) = vault.write(&token) {
                    timing::line(&format!("the Kit's token is not kept: {e}"));
                }
            });
        }
    }

    /// The token forgotten and erased from the vault on its thread; `revoke`, the person's sign-out, also revokes it at
    /// the service, read from the vault first when this run never read it.
    fn kit_forget(&mut self, revoke: bool) {
        let known = match std::mem::replace(&mut self.kit.token, Token::Known(None)) {
            Token::Known(token) => Some(token),
            Token::Unread | Token::Reading(_) => None,
        };
        let (Some(worker), service) = (&self.kit.vault, self.kit.service()) else { return };
        worker.run(move |vault| {
            let token = if let Some(token) = known { token } else if revoke { vault.read() } else { None };
            vault.erase();
            if let (true, Some(token), Some(service)) = (revoke, token, service) {
                std::thread::spawn(move || {
                    if let Err(f) = service.revoke(&token) {
                        timing::line(&format!("the Kit's token is not revoked: {f:?}"));
                    }
                });
            }
        });
    }

    /// The sign-in through the system browser: the port opened, the page shown, the token kept once it returns.
    pub fn kit_connect(&mut self, signup: bool, cx: &mut Context<Self>) {
        if self.kit.signing.is_some() {
            return;
        }
        let Some(service) = self.kit.service() else {
            return timing::line("tldb: this run asks no The Lens DB, so Connect opens nothing");
        };
        let pending = match oauth::begin(&service, signup) {
            Ok(p) => p,
            Err(e) => {
                timing::line(&format!("the Kit's sign-in port is not opened: {:?}", e.kind()));
                self.kit.note = tr("ONI cannot listen for The Lens DB's answer on this computer.").into();
                return cx.notify();
            }
        };
        match std::env::var_os("ONI_STUDIO_STEPS") {
            Some(_) => self.kit.browsed = Some(pending.url.clone()),
            None => system::open_url(&pending.url),
        }
        let cancel = Arc::new(AtomicBool::new(false));
        (self.kit.signing, self.kit.note) = (Some(cancel.clone()), String::new());
        let (pages, flag) = ((landing(true), landing(false)), cancel.clone());
        let page = move |signed: bool| if signed { pages.0.clone() } else { pages.1.clone() };
        off(cx, move || pending.finish(&service, oauth::WAIT, &flag, &page), move |s, outcome, cx| s.kit_signed(&cancel, outcome, cx));
        cx.notify();
    }

    pub fn kit_cancel(&mut self, cx: &mut Context<Self>) {
        if let Some(flag) = self.kit.signing.take() {
            flag.store(true, Ordering::Release);
        }
        cx.notify();
    }

    /// A sign-in's outcome, `signing` its own flag: one cancelled, or replaced by a later Connect, lays nothing.
    fn kit_signed(&mut self, signing: &Arc<AtomicBool>, outcome: oauth::Outcome, cx: &mut Context<Self>) {
        if !self.kit.signing.as_ref().is_some_and(|current| Arc::ptr_eq(current, signing)) {
            return;
        }
        self.kit.note = match outcome {
            oauth::Outcome::Token(token) => {
                self.kit_keep_token(token);
                String::new()
            }
            oauth::Outcome::Refused => tr("ONI was not authorised on The Lens DB.").into(),
            oauth::Outcome::TimedOut => tr("The sign-in waited 15 minutes and stopped: connect again when you are ready.").into(),
            oauth::Outcome::Cancelled => String::new(),
            oauth::Outcome::Failed(f) => Self::failure_note(&f),
        };
        self.kit.signing = None;
        self.kit_refresh(cx);
        cx.notify();
    }

    /// Signed out at the person's word: the token revoked, the copy and the sheet's picks dropped.
    pub fn kit_disconnect(&mut self, cx: &mut Context<Self>) {
        self.kit_forget(true);
        self.kit.kept = Kept::default();
        self.kit.clear_search();
        (self.kit.picking, self.kit.field) = (false, None);
        self.kit.note.clear();
        let _ = std::fs::remove_file(Kept::file_path(&self.support));
        cx.notify();
    }

    /// A piece of the Kit made the default of its kind, or none when it was.
    pub fn kit_prefer(&mut self, kind: Kind, at: usize, cx: &mut Context<Self>) {
        let Some(name) = self.kit.kept.of(kind).nth(at).map(|p| p.name.clone()) else { return };
        self.kit.collection.toggle_default(gear(kind), &name);
        if let Err(e) = self.kit.collection.save(&self.support) {
            timing::line(&format!("the collection is not kept: {:?}", e.kind()));
        }
        cx.notify();
    }

    /// The body and the lens an export's line takes where the roll and the photo name none.
    pub fn kit_defaults(&self) -> oni_engine::export::Defaults {
        oni_engine::export::Defaults { body: self.kit.default_of(Kind::Camera), lens: self.kit.default_of(Kind::Lens) }
    }

    /// The photos naming each piece counted again off this thread, as the library index holds them.
    pub fn kit_recount(&mut self, cx: &mut Context<Self>) {
        let path = oni_library::index::LibraryIndex::default_path(&system::caches());
        let count = move || oni_library::index::LibraryIndex::open(&path).ok_or_else(|| "no index".to_string())?.gear_counts().map_err(|e| e.to_string());
        off(cx, count, |s, counted, cx| {
            s.kit.counts = counted.map_err(|e| timing::line(&format!("the gear's photos are not counted: {e}"))).ok();
            cx.notify();
        });
    }
}
