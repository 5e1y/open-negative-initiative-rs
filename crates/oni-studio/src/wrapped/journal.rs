//! The year's journal: the photo opened, each settings row a rest moved, a paste's and a measure's
//! counts, a balance pressed and each file exported, which Wrapped and the launch's last photo read.

use crate::studio::Studio;
use oni_library::journal::{Journal, Kind};
use std::sync::Arc;

impl Studio {
    fn journal(&self) -> Arc<Journal> {
        Journal::in_support(&self.support)
    }

    pub fn journal_note(&self, kind: Kind, subject: Option<&str>, detail: u16, value: u32) {
        self.journal().note(kind, subject, detail, value, None, oni_settings::Date::now());
    }

    /// A gesture naming something, a preset laid on `path`.
    pub fn journal_named(&self, kind: Kind, path: &str, name: &str) {
        self.journal().note(kind, Some(path), 0, 0, Some(name), oni_settings::Date::now());
    }

    /// The photo opened, its settings the ground its first edit is read against.
    pub fn journal_opened(&mut self) {
        let path = self.path().to_string();
        self.journal_note(Kind::Opened, Some(&path), 0, 0);
        self.wrapped.year_last.insert(path, self.settings().clone());
    }

    /// One record per settings row the rest moved since the last, never one per notch.
    pub fn journal_settled(&mut self) {
        let (path, settings) = (self.path().to_string(), self.settings().clone());
        if let Some(before) = self.wrapped.year_last.get(&path).filter(|b| **b != settings) {
            for (rank, row) in oni_core::parameters::all().iter().enumerate() {
                let mut probe = before.clone();
                (row.carry)(&settings, &mut probe);
                if probe != *before {
                    self.journal_note(Kind::Edited, Some(&path), rank as u16, 0);
                }
            }
        }
        self.wrapped.year_last.insert(path, settings);
    }
}
