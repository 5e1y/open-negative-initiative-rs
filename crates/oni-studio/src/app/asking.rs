//! The questions the app asks over the window, each on ONI's own sheet: its answer runs once a key, Cancel or Escape
//! gives it; Return presses the confirm alone, and the sheet swallows every other key while it stands.

use crate::ds::ask::{self, Role};
use crate::studio::Studio;
use gpui::{AnyElement, Context, IntoElement, Keystroke, Window};
use oni_i18n::tr;

type Answer = Box<dyn FnOnce(&mut Studio, Option<usize>, &mut Context<Studio>)>;

/// A question standing over the window, and what its answer does: the key's place, none for Cancel and Escape.
pub struct Ask {
    pub title: String,
    pub message: String,
    pub cancel: Option<String>,
    pub keys: Vec<(String, Role)>,
    pub wide: bool,
    answer: Option<Answer>,
    /// The keys taken from a field behind the sheet, once, so its Return and typing reach the sheet.
    held: bool,
}

impl Ask {
    fn new(title: impl Into<String>, message: impl Into<String>, cancel: Option<String>, keys: Vec<(String, Role)>) -> Ask {
        Ask { title: title.into(), message: message.into(), cancel, keys, wide: false, answer: None, held: false }
    }

    /// Cancel, then the one key that goes ahead, a confirm or a destructive one.
    pub fn confirm(title: impl Into<String>, message: impl Into<String>, key: &str, role: Role) -> Ask {
        Ask::new(title, message, Some(tr("Cancel").into()), vec![(key.into(), role)])
    }

    /// What a gesture tells once it is over, closed by its one OK.
    pub fn advice(title: impl Into<String>, message: impl Into<String>) -> Ask {
        Ask::new(title, message, None, vec![(tr("OK").into(), Role::Confirm)])
    }

    /// Cancel, then one option per way of going ahead, on a wide card: no choice is made by Return.
    pub fn choice(title: impl Into<String>, message: impl Into<String>, keys: &[&str]) -> Ask {
        let keys = keys.iter().map(|k| (k.to_string(), Role::Option)).collect();
        Ask { wide: true, ..Ask::new(title, message, Some(tr("Cancel").into()), keys) }
    }

    /// Quitting's question: the key going ahead first, Cancel last as the default, so a stray Return discards nothing.
    pub fn cancel_default(title: impl Into<String>, message: impl Into<String>, key: &str) -> Ask {
        Ask::new(title, message, None, vec![(key.into(), Role::Option), (tr("Cancel").into(), Role::Confirm)])
    }
}

impl Studio {
    /// `q` asked over the window, a question standing before it dropped unanswered.
    pub fn ask(&mut self, q: Ask, answer: impl FnOnce(&mut Studio, Option<usize>, &mut Context<Studio>) + 'static, cx: &mut Context<Self>) {
        self.ask = Some(Ask { answer: Some(Box::new(answer)), ..q });
        cx.notify();
    }

    /// The question answered with the key at `at`, none for Cancel: the sheet goes, then its answer runs.
    pub fn answer(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let Some(answer) = self.ask.take().and_then(|a| a.answer) else { return };
        answer(self, at, cx);
        cx.notify();
    }

    /// A key while the question stands: Escape is Cancel, Return the confirm, once however long it is held; every other
    /// key, a chord included, is swallowed.
    pub fn ask_key(&mut self, k: &Keystroke, held: bool, cx: &mut Context<Self>) {
        let plain = !(k.modifiers.platform || k.modifiers.control || k.modifiers.alt);
        match k.key.as_str() {
            "escape" if plain => self.answer(None, cx),
            "enter" if plain && !held => {
                if let Some(at) = self.ask.as_ref().and_then(|a| ask::default_key(&a.keys)) {
                    self.answer(Some(at), cx);
                }
            }
            _ => {}
        }
    }

    /// The question's sheet, laid over every other; the keys taken from a field behind it as it opens.
    pub fn ask_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let a = self.ask.as_mut()?;
        if !a.held {
            a.held = true;
            window.focus(&self.focus, cx);
        }
        // A name the log masks is shown bare.
        let (title, message) = (oni_i18n::spoken(&a.title), oni_i18n::spoken(&a.message));
        let q = ask::Question { title: &title, message: &message, cancel: a.cancel.as_deref(), keys: &a.keys, wide: a.wide };
        let me = cx.entity().downgrade();
        let answered: ask::Answered = std::rc::Rc::new(move |at, _w, cx| drop(me.update(cx, |s, cx| s.answer(at, cx))));
        Some(ask::sheet(&q, answered).into_any_element())
    }

    /// What a check reads of the question standing: its title and its keys.
    pub fn ask_state(&self) -> serde_json::Value {
        let keys = |a: &Ask| a.cancel.iter().cloned().chain(a.keys.iter().map(|(k, _)| k.clone())).collect::<Vec<_>>();
        self.ask.as_ref().map_or(serde_json::Value::Null, |a| serde_json::json!({ "title": oni_i18n::spoken(&a.title), "keys": keys(a) }))
    }
}
