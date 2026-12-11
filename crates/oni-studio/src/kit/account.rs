//! The Kit's account: the sign-in through the system browser, its token kept in the vault, and the sign-out.

use super::{Token, off};
use crate::studio::Studio;
use gpui::Context;
use oni_engine::kit::landing::landing;
use oni_engine::{system, timing};
use oni_i18n::tr;
use oni_tldb::{Kept, oauth};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

impl Studio {
    /// A sign-in's token, kept in the vault on its thread and marked on the copy.
    pub(super) fn kit_keep_token(&mut self, token: String) {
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
    pub(super) fn kit_forget(&mut self, revoke: bool) {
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
}
