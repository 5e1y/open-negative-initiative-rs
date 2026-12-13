//! The history column beside the panel: the pin keeping the state shown as a version, the photo's versions, then its
//! edits newest on top; a key pressed lays the photo on its state, ⌘ added compares the two.

use crate::ds::geom::probe;
use crate::ds::Told;
use crate::ds::icons::icon;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, IntoElement, SharedString, Stateful, div, prelude::*};
use crate::ds::theme::px;
use oni_core::versions::{letters, next_name, stands_on};
use oni_i18n::tr;
use oni_settings::{Date, PipelineSettings, Version};

/// A state of the photo a key of the column names: a version it keeps, or the state a step left it in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Version(usize),
    Step(u64),
}

/// The history column: shown or not, and the states its keys chose, two of them compared.
#[derive(Default)]
pub struct Column {
    pub shown: bool,
    pub chosen: Vec<Choice>,
}

/// A step's name as the column reads it.
fn step_name(step: &oni_library::history::Step, path: &str) -> String {
    named(step, Some(path)).unwrap_or_else(|| tr("Edits").to_owned())
}

/// A step's name: its gesture's own, else the one slider an edit moved, as the panel names it, read on the open frame
/// when the step wrote it; an edit that moved several values keeps none.
pub(crate) fn named(step: &oni_library::history::Step, open: Option<&str>) -> Option<String> {
    if !step.label.is_empty() {
        return Some(step.label.clone());
    }
    let ends = |p: &str| Some((step.before.get(p)?, step.after.get(p)?));
    let (before, after) = open.and_then(ends).or_else(|| step.before.keys().find_map(|p| ends(p)))?;
    // The panel at rest shows Temperature and Tint, of which C, M and Y are a reading: the step is named by the two it writes.
    let every = oni_params::Prefs { proofing_paper: true, ..Default::default() };
    let shown = oni_params::all().iter().filter(|p| (p.shown)(after, every));
    let mut moved = shown.filter_map(|p| Some((p, p.slider()?.knob))).filter(|(_, k)| k.get(before) != k.get(after));
    let (one, knob) = moved.next()?;
    match moved.any(|(_, k)| k != knob) {
        false => Some(tr(one.label_on(after)).to_owned()),
        true => None,
    }
}

/// A key's help: the state it names, then how to compare it with another.
fn compares(name: &str) -> String {
    let command = oni_engine::platform::keys(oni_engine::platform::Platform::THIS).command;
    tr("{}: {}click another key to compare the two").replacen("{}", name, 1).replacen("{}", command, 1)
}

/// A square key of the column on no face, the hand's veil under the pointer: its ink tertiary, the text's under the hand
/// and while `marked`, which also lays the column's tab at its left edge.
fn square(id: SharedString, face: impl IntoElement, marked: bool, enabled: bool) -> Stateful<Div> {
    let ink = if marked { theme::TEXT } else { theme::TEXT_TERTIARY };
    let key = div().id(id.clone()).size(px(theme::STEP_KEY)).flex().items_center().justify_center().rounded(px(theme::TAG_RADIUS));
    let key = key.text_size(px(theme::LABEL_SIZE)).font_weight(FontWeight::NORMAL).text_color(c(ink)).whitespace_nowrap();
    let key = key.when(enabled, |k| k.cursor_pointer().hover(|s| s.bg(c(theme::HAND)).text_color(c(theme::TEXT))));
    let face = div().flex().items_center().when(!enabled, |d| d.opacity(theme::DISABLED)).child(face);
    let tab = marked.then(|| div().absolute().left_0().top_0().h(px(theme::STEP_KEY)).w(px(theme::RING_TAB)).rounded_r(px((theme::RING_TAB / 2.0).round())).bg(c(theme::TEXT)));
    let row = div().relative().w_full().flex().justify_center().children(tab);
    row.id(SharedString::from(format!("{id}-row"))).child(key.relative().child(face).child(probe(id.to_string())))
}

/// The cross on a version's corner, shown while the hand is on the key or on it: it forgets the version.
fn corner_cross(id: SharedString, group: SharedString, help: String) -> Stateful<Div> {
    let left = (theme::HISTORY_WIDTH - theme::RULE + theme::STEP_KEY) / 2.0 - theme::CROSS_DISC / 2.0 - theme::SPACE_XXS;
    let cross = div().id(id.clone()).absolute().left(px(left)).top(px(theme::SPACE_XXS - theme::CROSS_DISC / 2.0)).size(px(theme::CROSS_DISC));
    let cross = cross.flex().items_center().justify_center().rounded_full().bg(c(theme::KEYCAP)).border_1().border_color(c(theme::SEPARATOR));
    let glyph = icon("cross", theme::CROSS_GLYPH, theme::TEXT_SECONDARY).group_hover(id.clone(), |s| s.text_color(c(theme::DESTRUCTIVE)));
    let cross = cross.group(id.clone()).cursor_pointer().opacity(0.0).group_hover(group, |s| s.opacity(1.0)).hover(|s| s.opacity(1.0));
    cross.child(glyph).child(probe(id.to_string())).told(help)
}

impl Studio {
    pub fn toggle_history(&mut self, cx: &mut Context<Self>) {
        self.editor.history.shown = !self.editor.history.shown;
        cx.notify();
    }

    /// The state `choice` names, its name and its settings.
    fn chosen_state(&self, choice: Choice) -> Option<(String, PipelineSettings)> {
        self.chosen_on(choice, self.path())
    }

    /// A key's state for the photo at `path`: a version's, or what a step left it on.
    fn chosen_on(&self, choice: Choice, path: &str) -> Option<(String, PipelineSettings)> {
        match choice {
            Choice::Version(at) => self.store.versions().get(at).map(|v| (v.name.clone(), v.settings.clone())),
            Choice::Step(mark) => {
                let step = self.store.history().step(mark)?;
                Some((step_name(step, path), step.after.get(path)?.clone()))
            }
        }
    }

    /// Compare's before of the photo at `path` showing `live` while two keys are chosen: the earlier one's state, on
    /// the framing shown.
    pub fn versus(&self, path: &str, live: &PipelineSettings) -> Option<PipelineSettings> {
        let [before, _] = self.editor.history.chosen[..] else { return None };
        Some(oni_core::compare::against(&self.chosen_on(before, path)?.1, live))
    }

    /// The split's sides named: two states compared by their names, the after's only while the photo stands on it,
    /// else Before and After.
    pub fn split_names(&self) -> (String, String) {
        let compared = match self.editor.history.chosen[..] {
            [before, after] if self.editor.split.is_some() => self.chosen_state(before).zip(self.chosen_state(after)),
            _ => None,
        };
        let (before, after) = compared.map_or((None, None), |((before, _), (after, laid))| (Some(before), stands_on(&laid, self.settings()).then_some(after)));
        (before.unwrap_or_else(|| tr("Before").to_owned()), after.unwrap_or_else(|| tr("After").to_owned()))
    }

    /// The pin: the state shown kept as a new version, the one chosen, or the version it stands on forgotten.
    pub fn keep_version(&mut self, cx: &mut Context<Self>) {
        if !self.versioned() {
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
        if !self.versioned() || at >= versions.len() {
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
        let Some(v) = self.store.versions().get(at).cloned().filter(|_| !self.together()) else { return };
        let path = self.path().to_string();
        self.pressed(Choice::Version(at), adding, cx, move |this, cx| {
            this.store.lay_version(&path, v.settings, v.name);
            this.parked_off(vec![path], cx);
        });
    }

    /// A step pressed: every photo it wrote laid back on the state it left, one step the keys take back.
    pub fn step_chosen(&mut self, mark: u64, adding: bool, cx: &mut Context<Self>) {
        let Some(step) = self.store.history().step(mark) else { return };
        let label = tr!("Back to {setting}", setting = step_name(step, self.path()));
        let photos = step.paths().into_iter().collect();
        self.pressed(Choice::Step(mark), adding, cx, move |this, cx| {
            this.store.defer_rewrites(true);
            this.store.back_to(mark, label);
            this.store.defer_rewrites(false);
            this.parked_off(photos, cx);
        });
    }

    /// A key pressed, `lay` laying the photo on its state: the one chosen; added with ⌘ to the one chosen, the two
    /// compared, the earlier on the before; added again, let go.
    fn pressed(&mut self, choice: Choice, adding: bool, cx: &mut Context<Self>, lay: impl FnOnce(&mut Self, &mut Context<Self>)) {
        let chosen = self.editor.history.chosen.clone();
        if adding && chosen.contains(&choice) {
            return self.choose_states(|c| c.retain(|c| *c != choice), cx);
        }
        lay(self, cx);
        let last = chosen.last().copied().filter(|_| adding);
        self.choose_states(|c| *c = last.into_iter().chain([choice]).collect(), cx);
    }

    /// The keys chosen as `change` leaves them, Compare with them: on as two are chosen, off as two no longer are.
    pub fn choose_states(&mut self, change: impl FnOnce(&mut Vec<Choice>), cx: &mut Context<Self>) {
        let was = self.editor.history.chosen.len() == 2;
        change(&mut self.editor.history.chosen);
        match (was, self.editor.history.chosen.len() == 2, self.editor.split) {
            (_, true, None) => self.lay_split(Some(0.5), cx),
            (true, false, Some(_)) => self.lay_split(None, cx),
            _ => {}
        }
        self.offer();
        cx.notify();
    }

    /// The column: the pin, the versions, then the edits newest on top, those an undo left greyed.
    pub fn history_column(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.editor.history.shown {
            return None;
        }
        let (path, settings, versions) = (self.path(), self.settings(), self.store.versions());
        let before = match self.editor.history.chosen[..] {
            [b, _] if self.editor.split.is_some() => Some(b),
            _ => None,
        };
        let (kept, keeps, alone) = (versions.iter().any(|v| stands_on(&v.settings, settings)), self.versioned(), !self.together());
        let apart = tr("Select one photo to pin or lay its versions");
        let help = match (alone, kept) {
            (false, _) => apart,
            (true, true) => tr("Unpin This Version"),
            (true, false) => tr("Pin This Version"),
        };
        let pin = square("history-pin".into(), icon("pin", theme::ICON, if kept { theme::TEXT } else { theme::TEXT_TERTIARY }), kept, keeps).told(help);
        let column = div().w(px(theme::HISTORY_WIDTH - theme::RULE)).h_full().flex().flex_col().gap(px(theme::SPACE_XS)).py(px(theme::SPACE_SM));
        let mut column = column.child(pin.when(keeps, |p| p.on_click(cx.listener(|this, _e, _w, cx| this.keep_version(cx)))));
        for (at, v) in versions.iter().enumerate() {
            let shown = before == Some(Choice::Version(at)) || stands_on(&v.settings, settings);
            let pick = cx.listener(move |this, e: &ClickEvent, _w, cx| this.version_chosen(at, e.modifiers().platform, cx));
            let group = SharedString::from(format!("version-{at}-row"));
            let version = square(format!("version-{at}").into(), letters(&v.name), shown, alone).told(if alone { compares(&v.name) } else { apart.to_string() });
            let version = version.when(alone, |v| v.on_click(pick)).group(group.clone());
            let cross = keeps.then(|| {
                let forget = cx.listener(move |this, _e, _w, cx| this.forget_version(at, cx));
                corner_cross(format!("forget-{at}").into(), group, tr("Delete {}").replacen("{}", &v.name, 1)).on_click(forget)
            });
            column = column.child(version.children(cross));
        }
        column = column.child(div().px(px(theme::SPACE_SM)).child(div().h(px(theme::RULE)).bg(c(theme::SEPARATOR))));
        let shown = self.store.history().shown(path);
        let current = shown.standing.checked_sub(1);
        let names: Vec<&str> = versions.iter().map(|v| v.name.as_str()).collect();
        let mut steps = div().flex().flex_col().gap(px(theme::SPACE_XS));
        for (at, entry) in shown.steps.iter().enumerate().rev() {
            let name = step_name(entry.step, path);
            // A version laid reads as the version's own key does.
            let short = if names.contains(&name.as_str()) { letters(&name) } else { name.chars().take(3).collect() };
            let several = entry.step.after.len();
            let named = if several > 1 { tr!("{setting}, {n} photos", setting = name, n = several) } else { name };
            let (mark, marked) = (entry.mark, Some(at) == current || before == Some(Choice::Step(entry.mark)));
            let pick = cx.listener(move |this, e: &ClickEvent, _w, cx| this.step_chosen(mark, e.modifiers().platform, cx));
            // Past the state shown, an edit a new one would drop: faded, still a key that brings it back.
            let step = square(format!("step-{mark}").into(), short, marked, true).told(compares(&named)).on_click(pick);
            steps = steps.child(step.when(at >= shown.standing, |s| s.opacity(theme::DISABLED)));
        }
        let ruled = div().flex_none().h_full().flex().bg(c(theme::PANEL)).border_t_1().border_l_1().border_color(c(theme::SEPARATOR));
        // Its knob in the column's right inset, off the keys.
        let steps = crate::ds::scroller::reaching("history-steps", steps, theme::SPACE_SM).flex_1().min_h_0();
        Some(ruled.child(column.child(steps)).into_any_element())
    }
}

impl Studio {
    /// Whether versions are kept and forgotten now: a version is one photo's, so photos open together keep none.
    fn versioned(&self) -> bool {
        self.store.takes_hands() && !self.together()
    }

    /// The column's `i`th step key from the top pressed, ⌘ added or not, for the scripts.
    pub fn step_key(&mut self, i: usize, adding: bool, cx: &mut Context<Self>) {
        let marks: Vec<u64> = self.store.history().shown(self.path()).steps.iter().rev().map(|e| e.mark).collect();
        if let Some(&mark) = marks.get(i) {
            self.step_chosen(mark, adding, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::named;
    use oni_core::knob::{Channel, Knob};
    use oni_library::history::{Settings, Step};
    use oni_settings::PipelineSettings;

    fn step(label: &str, moved: &[(Knob, f32)]) -> Step {
        let before = PipelineSettings::default();
        let after = moved.iter().fold(before.clone(), |s, (k, by)| k.set(&s, k.get(&s) + by));
        let one = |s: PipelineSettings| Settings::from([("a".to_owned(), s)]);
        Step { before: one(before), after: one(after), label: label.into(), ..Step::default() }
    }

    #[test]
    fn an_edit_is_named_by_the_one_slider_it_moved() {
        assert_eq!(named(&step("", &[(Knob::Exposure, 0.5)]), Some("a")).as_deref(), Some("Exposure"));
        assert_eq!(named(&step("", &[(Knob::Temperature, 0.3)]), None).as_deref(), Some("Temperature"), "read off its one frame");
        assert_eq!(named(&step("Reset 2 photos", &[(Knob::Exposure, 0.5)]), Some("a")).as_deref(), Some("Reset 2 photos"));
        // Twins: an edit that moved two values, or none, keeps no name.
        assert_eq!(named(&step("", &[(Knob::Exposure, 0.5), (Knob::Contrast, 0.2)]), Some("a")), None);
        assert_eq!(named(&step("", &[]), Some("a")), None);
    }

    #[test]
    fn a_proof_gain_is_named_whatever_space_proofs_the_picture() {
        assert_eq!(named(&step("", &[(Knob::Paper(Channel::Red), 0.2)]), Some("a")).as_deref(), Some("Red"));
        // Twin: two gains moved keep no name.
        assert_eq!(named(&step("", &[(Knob::Paper(Channel::Red), 0.2), (Knob::Paper(Channel::Blue), 0.1)]), Some("a")), None);
    }
}
