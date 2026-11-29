//! The keys no menu item carries: Escape out of the innermost thing open, Return on a sheet, the
//! rows', the grid's and the walk keys.

use super::*;

const SPACE: &str = " ";
const UP: &str = "\u{F700}";
const DOWN: &str = "\u{F701}";
const LEFT: &str = "\u{F702}";
const RIGHT: &str = "\u{F703}";

impl Ctl {
    /// `walkKeys`: beside a photo a bare arrow walks the open frame's group and a bare Space, outside De-dust, fits the
    /// picture to the window, once while held (owner's call).
    fn walk_key(self: &Rc<Self>, text: &str, bare: bool, repeat: bool) -> bool {
        let Some(w) = self.window() else { return false };
        if w.global::<App>().get_gallery() {
            return false;
        }
        let dedust = w.global::<PanelState>().get_tab() == crate::PanelTab::Dedust;
        match text {
            UP | LEFT if bare => self.walk(-1),
            DOWN | RIGHT if bare => self.walk(1),
            SPACE if bare && !repeat && !dedust => self.act(crate::Act::Fit),
            _ => return false,
        }
        true
    }

    /// The keys no menu item carries, ⌘= apart from the menu's ⌘+ included: Escape leaves the innermost
    /// sheet, typing, help card, surface or mode open, Return answers a sheet, then the walk keys.
    pub(super) fn key(self: &Rc<Self>, text: &str, command: bool, shift: bool, option: bool, bare: bool, repeat: bool) -> bool {
        // Tab and ⇧Tab are Slint's walk through the controls, a sheet's included: no branch takes them.
        if matches!(text, "\t" | "\u{19}") {
            return false;
        }
        let Some(w) = self.window() else { return false };
        let confirm = w.global::<Confirm>();
        if confirm.get_shown() {
            // Quitting's default is Cancel, so Return never discards unsaved work; a destructive key
            // takes no Return at all, so no stray key confirms it.
            match text {
                "\u{1b}" => self.answered(false),
                "\r" | "\n" if confirm.get_cancel_default() => self.answered(false),
                "\r" | "\n" if !confirm.get_destructive() => self.answered(true),
                _ => {}
            }
            return true;
        }
        let help = w.global::<crate::Help>();
        if help.get_report_shown() && text == "\u{1b}" {
            help.invoke_report_closed();
            return true;
        }
        if w.global::<crate::Stocks>().get_shown() {
            if text == "\u{1b}" {
                w.global::<crate::Stocks>().invoke_chosen(-1);
            }
            return true;
        }
        if w.global::<crate::Choice>().get_shown() {
            if text == "\u{1b}" {
                w.global::<crate::Choice>().invoke_chosen(-1);
            }
            return true;
        }
        if w.global::<crate::Advice>().get_shown() {
            if matches!(text, "\u{1b}" | "\r" | "\n") {
                self.advice_closed();
            }
            return true;
        }
        if self.mask_dialog_key(text) {
            return true;
        }
        if self.preset_form_key(text) {
            return true;
        }
        if text == "\u{1b}" && self.cancel_frame_drag() {
            return true;
        }
        if text == "\u{1b}" && self.base_disarmed() {
            return true;
        }
        if text == "\u{1b}" && w.global::<Pairing>().get_shown() {
            self.close_pairing();
            return true;
        }
        // A sheet is modal and answers its own Escape and Return: no key reaches behind it.
        if w.get_sheet_shown() {
            return true;
        }
        if text == "\u{1b}" && w.global::<crate::Told>().get_shown() {
            self.told_closed();
            return true;
        }
        // Escape from a field ends its typing, as a press elsewhere does, and nothing behind it; the key
        // monitor ends a control's hold before the key reaches here.
        if text == "\u{1b}" && !w.get_keys_held() {
            w.invoke_refocus();
            return true;
        }
        if text == "\u{1b}" && !w.global::<crate::Tip>().get_open().is_empty() {
            w.global::<crate::Tips>().invoke_close();
            return true;
        }
        // The export surface covers the editor and the gallery: Escape leaves it, no key reaches behind it.
        if self.export.borrow().shown {
            if text == "\u{1b}" {
                self.export_escape();
            }
            return text == "\u{1b}";
        }
        if self.state.borrow().prepare.shown {
            return self.prepare_key(text, command, shift, bare);
        }
        if text == "\u{1b}" {
            return !repeat && self.escape();
        }
        // Beside the crop the arrows move its frame rather than walk the photos.
        if self.nudge_frame(text, command, shift, option, bare) || self.walk_key(text, bare, repeat) || self.validate_key(text, bare, repeat) {
            return true;
        }
        // The menu's ⌘C and ⌘V copy and paste the settings; ⇧⌘C and ⇧⌘V, their keys before, still do.
        if command && shift && !option && matches!(text, "c" | "C" | "v" | "V") {
            let (live, copy) = (w.global::<Menus>().get_live(), matches!(text, "c" | "C"));
            if copy && live.copy_settings {
                self.act(crate::Act::Copy);
            } else if !copy && live.paste_settings {
                self.act(crate::Act::Paste);
            }
            return true;
        }
        if !w.global::<App>().get_gallery() && command && !shift && matches!(text, "a" | "A") {
            self.column_select_all();
            return true;
        }
        if w.global::<App>().get_gallery() && bare && !repeat && matches!(text, "\r" | "\n") && self.rename_ringed() {
            return true;
        }
        if w.global::<App>().get_gallery() && self.grid_key(text, command, shift, bare, repeat) {
            return true;
        }
        // `keyboardShortcut("+")` answers ⌘= too, the key that carries + unshifted.
        if command && !shift && text == "=" && w.global::<Menus>().get_live().larger {
            self.act(crate::Act::Larger);
            return true;
        }
        false
    }

    /// `columnKeys`' ⌘A beside a photograph: `column_whole`, shown together as a selection by ⌘ or ⇧
    /// is; no ring is passed, as the tree rings no folder.
    fn column_select_all(self: &Rc<Self>) {
        {
            let mut s = self.state.borrow_mut();
            s.picks.selection = column_whole(&s);
        }
        self.follow_selection();
        self.publish_tiles();
        self.publish_organising();
        self.publish_tree();
        self.publish_bar();
    }

    /// Whether the bar's contact-sheet key stands latched: every photo ⌘A picks is picked, the gallery's,
    /// or beside a photo the whole roll, shown together.
    pub(super) fn roll_whole(&self, gallery: bool) -> bool {
        if gallery {
            return self.grid_whole();
        }
        let s = self.state.borrow();
        s.picks.selection.len() > 1 && column_whole(&s) == s.picks.selection
    }

    /// The bar's contact-sheet key: the whole roll as ⌘A picks it; pressed on a roll picked whole
    /// already, the photo it was picked from alone again, the open one beside a photo (owner's call).
    pub(super) fn select_roll(self: &Rc<Self>) {
        let gallery = self.window().is_some_and(|w| w.global::<App>().get_gallery());
        if !self.roll_whole(gallery) {
            self.key("a", true, false, false, false, false);
            return;
        }
        let solo = {
            let s = self.state.borrow();
            if gallery { s.picks.cursor.clone().filter(|c| s.picks.selection.contains(c)).or_else(|| s.selected().first().cloned()) } else { s.open_path().map(str::to_string) }
        };
        let Some(path) = solo else { return };
        {
            let mut s = self.state.borrow_mut();
            s.picks.selection = HashSet::from([path.clone()]);
            s.picks.anchor = Some(path.clone());
            s.picks.cursor = Some(path);
        }
        if !gallery {
            self.follow_selection();
        }
        self.publish_tiles();
        self.publish_organising();
        self.publish_tree();
        self.publish_bar();
    }
}

/// What ⌘A beside a photograph picks: every photo of the folders the selection touches, else the
/// open photo's folder; under a rating filter, every photo it shows, as in the gallery.
fn column_whole(s: &State) -> HashSet<String> {
    if let Some(shown) = s.filter_shows() {
        return shown.into_iter().collect();
    }
    let groups: Vec<(String, Vec<String>)> = s
        .archive
        .as_ref()
        .map(|a| a.groups.iter().map(|g| g.entries.iter().map(|e| e.path.clone()).collect::<Vec<_>>()))
        .into_iter()
        .flatten()
        .filter_map(|paths| Some((oni_library::paths::parent(paths.first()?), paths)))
        .collect();
    crate::picking::column_select_all(&groups, &s.picks.selection, None, s.open_path())
}
