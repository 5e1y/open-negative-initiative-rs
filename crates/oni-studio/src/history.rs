//! The history column beside the panel: the pin keeping the state shown as a version, the photo's versions, then its
//! edits newest on top; a key pressed lays the photo on its state, ⌘ added compares the two, as the app's column does.

use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, App, ClickEvent, Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use oni_core::versions::{letters, next_name, stands_on};
use oni_i18n::tr;
use oni_settings::{Date, PipelineSettings, Version};

/// A state of the photo a key of the column names: a version it keeps, or the state a step left it in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Version(usize),
    Step(u64),
}

/// The column's width, in points.
const WIDTH: f32 = 52.0;

/// A step's name as the menus and the column read it.
fn step_name(step: &oni_library::history::Step, path: &str) -> String {
    oni_engine::history::step_name(step, Some(path)).unwrap_or_else(|| tr("Edits").to_owned())
}

/// A key's name under the pointer.
struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tip = div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).rounded(theme::radius_badge()).bg(c(theme::KEYCAP));
        tip.text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT)).child(self.0.clone())
    }
}

/// One key of the column: its letters, lit when its state is shown, greyed when an undo left it.
fn key(id: SharedString, letters: String, name: String, marked: bool, standing: bool) -> gpui::Stateful<gpui::Div> {
    let name = SharedString::from(name);
    let key = div().id(id).w(px(34.0)).h(px(24.0)).flex().items_center().justify_center().rounded(theme::radius_badge()).cursor_pointer();
    let key = key.text_size(px(theme::CAPTION_SIZE)).child(letters).tooltip(move |_w, cx: &mut App| cx.new(|_| Tip(name.clone())).into());
    let key = match marked {
        true => key.bg(c(theme::KEYCAP)).text_color(c(theme::ACCENT)),
        false => key.text_color(c(theme::TEXT_SECONDARY)).hover(|s| s.text_color(c(theme::TEXT))),
    };
    if standing { key } else { key.opacity(0.4) }
}

impl Studio {
    pub fn toggle_history(&mut self, cx: &mut Context<Self>) {
        self.history_shown = !self.history_shown;
        cx.notify();
    }

    /// The state `choice` names, its name and its settings.
    fn chosen_state(&self, choice: Choice) -> Option<(String, PipelineSettings)> {
        match choice {
            Choice::Version(at) => self.store.versions().get(at).map(|v| (v.name.clone(), v.settings.clone())),
            Choice::Step(mark) => {
                let step = self.store.history().step(mark)?;
                Some((step_name(step, self.path()), step.after.get(self.path())?.clone()))
            }
        }
    }

    /// Compare's before while two keys are chosen: the earlier one's state, on the framing shown.
    pub fn versus(&self, live: &PipelineSettings) -> Option<PipelineSettings> {
        let [before, _] = self.chosen[..] else { return None };
        Some(oni_core::compare::against(&self.chosen_state(before)?.1, live))
    }

    /// The pin: the state shown kept as a new version, the one chosen, or the version it stands on forgotten.
    pub fn keep_version(&mut self, cx: &mut Context<Self>) {
        if !self.store.takes_hands() {
            return;
        }
        let settings = self.settings().clone();
        let mut versions = self.store.versions().to_vec();
        let chosen = match versions.iter().position(|v| stands_on(&v.settings, &settings)) {
            Some(at) => {
                versions.remove(at);
                Vec::new()
            }
            None => {
                versions.push(Version { name: next_name(&versions), kept_at: Date::now(), settings });
                vec![Choice::Version(versions.len() - 1)]
            }
        };
        self.store.set_versions(versions);
        self.write_at_rest(cx);
        self.choose_states(|c| *c = chosen, cx);
    }

    /// A version's cross: it is forgotten, the others chosen staying chosen.
    pub fn forget_version(&mut self, at: usize, cx: &mut Context<Self>) {
        let mut versions = self.store.versions().to_vec();
        if !self.store.takes_hands() || at >= versions.len() {
            return;
        }
        versions.remove(at);
        self.store.set_versions(versions);
        self.write_at_rest(cx);
        let after = |c: &Choice| match *c {
            Choice::Version(v) if v > at => Choice::Version(v - 1),
            c => c,
        };
        self.choose_states(|chosen| *chosen = chosen.iter().filter(|c| **c != Choice::Version(at)).map(after).collect(), cx);
    }

    /// A version pressed: the photo laid on it, one step.
    pub fn version_chosen(&mut self, at: usize, adding: bool, cx: &mut Context<Self>) {
        let Some(v) = self.store.versions().get(at).cloned() else { return };
        let path = self.path().to_string();
        self.pressed(Choice::Version(at), adding, cx, move |this, cx| {
            this.store.lay_version(&path, v.settings, v.name);
            this.parked_off(cx);
        });
    }

    /// A step pressed: every photo it wrote laid back on the state it left, one step the keys take back.
    pub fn step_chosen(&mut self, mark: u64, adding: bool, cx: &mut Context<Self>) {
        let Some(step) = self.store.history().step(mark) else { return };
        let label = tr!("Back to {setting}", setting = step_name(step, self.path()));
        self.pressed(Choice::Step(mark), adding, cx, move |this, cx| {
            this.store.defer_rewrites(true);
            this.store.back_to(mark, label);
            this.store.defer_rewrites(false);
            this.parked_off(cx);
        });
    }

    /// A key pressed, `lay` laying the photo on its state: the one chosen; added with ⌘ to the one chosen, the two
    /// compared, the earlier on the before; added again, let go.
    fn pressed(&mut self, choice: Choice, adding: bool, cx: &mut Context<Self>, lay: impl FnOnce(&mut Self, &mut Context<Self>)) {
        let chosen = self.chosen.clone();
        if adding && chosen.contains(&choice) {
            return self.choose_states(|c| c.retain(|c| *c != choice), cx);
        }
        lay(self, cx);
        let last = chosen.last().copied().filter(|_| adding);
        self.choose_states(|c| *c = last.into_iter().chain([choice]).collect(), cx);
    }

    /// The keys chosen as `change` leaves them, Compare with them: on as two are chosen, off as two no longer are.
    pub fn choose_states(&mut self, change: impl FnOnce(&mut Vec<Choice>), cx: &mut Context<Self>) {
        let was = self.chosen.len() == 2;
        change(&mut self.chosen);
        match (was, self.chosen.len() == 2, self.split) {
            (_, true, None) => self.lay_split(Some(0.5), cx),
            (true, false, Some(_)) => self.lay_split(None, cx),
            _ => {}
        }
        self.offer();
        cx.notify();
    }

    /// The column: the pin, the versions, then the edits newest on top, those an undo left greyed.
    pub fn history_column(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.history_shown {
            return None;
        }
        let (path, settings, versions) = (self.path(), self.settings(), self.store.versions());
        let before = match self.chosen[..] {
            [b, _] if self.split.is_some() => Some(b),
            _ => None,
        };
        let kept = versions.iter().any(|v| stands_on(&v.settings, settings));
        let pin = key("history-pin".into(), (if kept { "◆" } else { "◇" }).into(), tr(if kept { "Unpin This Version" } else { "Pin This Version" }).into(), kept, true);
        let column = div().w(px(WIDTH)).flex_none().flex().flex_col().items_center().gap(px(theme::SPACE_XS)).py(px(theme::SPACE_SM));
        let mut column = column.bg(c(theme::PANEL)).border_l_1().border_color(c(theme::SEPARATOR));
        column = column.child(pin.on_click(cx.listener(|this, _e, _w, cx| this.keep_version(cx))));
        for (at, v) in versions.iter().enumerate() {
            let shown = before == Some(Choice::Version(at)) || stands_on(&v.settings, settings);
            let pick = cx.listener(move |this, e: &ClickEvent, _w, cx| this.version_chosen(at, e.modifiers().platform, cx));
            let version = key(format!("version-{at}").into(), letters(&v.name), v.name.clone(), shown, true).on_click(pick);
            // The cross shows under the hand alone, as the app's corner cross does.
            let cross = div().id(SharedString::from(format!("forget-{at}"))).text_size(px(theme::CAPTION_SIZE)).text_color(gpui::transparent_black());
            let cross = cross.group_hover("version", |s| s.text_color(c(theme::TEXT_TERTIARY))).cursor_pointer().child("×");
            let cross = cross.on_click(cx.listener(move |this, _e, _w, cx| this.forget_version(at, cx)));
            column = column.child(div().group("version").flex().items_center().child(version).child(cross));
        }
        column = column.child(div().w(px(WIDTH - 2.0 * theme::SPACE_SM)).h(px(1.0)).bg(c(theme::SEPARATOR)));
        let shown = self.store.history().shown(path);
        let current = shown.standing.checked_sub(1);
        let names: Vec<&str> = versions.iter().map(|v| v.name.as_str()).collect();
        let mut steps = div().id("history-steps").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().items_center().gap(px(theme::SPACE_XS));
        for (at, entry) in shown.steps.iter().enumerate().rev() {
            let name = step_name(entry.step, path);
            // A version laid reads as the version's own key does.
            let short = if names.contains(&name.as_str()) { letters(&name) } else { name.chars().take(3).collect() };
            let several = entry.step.after.len();
            let named = if several > 1 { tr!("{setting}, {n} photos", setting = name, n = several) } else { name };
            let (mark, marked) = (entry.mark, Some(at) == current || before == Some(Choice::Step(entry.mark)));
            let pick = cx.listener(move |this, e: &ClickEvent, _w, cx| this.step_chosen(mark, e.modifiers().platform, cx));
            steps = steps.child(key(format!("step-{mark}").into(), short, named, marked, at < shown.standing).on_click(pick));
        }
        Some(column.child(steps).into_any_element())
    }
}

impl Studio {
    /// The column's `i`th step key from the top pressed, ⌘ added or not, for the scripts.
    pub fn step_key(&mut self, i: usize, adding: bool, cx: &mut Context<Self>) {
        let marks: Vec<u64> = self.store.history().shown(self.path()).steps.iter().rev().map(|e| e.mark).collect();
        if let Some(&mark) = marks.get(i) {
            self.step_chosen(mark, adding, cx);
        }
    }
}
