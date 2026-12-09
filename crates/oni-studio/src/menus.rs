//! The menu bar, as the app's: each item a gesture the studio already has, its shortcut bound to the same action so
//! the key and the item take one path; a key with no modifier (a medal, the brush) stays the window's own.

use crate::studio::{BRUSH_STEP, Studio};
use gpui::{App, AsyncApp, Context, Div, InteractiveElement, KeyBinding, Keystroke, Menu, MenuItem, WeakEntity, actions};
use oni_core::Command;
use oni_i18n::tr;
use oni_params::Tab;

actions!(
    studio,
    [
        Quit, Hide, OpenFolder, Refresh, Reveal, Export, Undo, Redo, ResetSettings, ZoomOut, ZoomIn, ZoomToFit, Crop, BiggerBrush, SmallerBrush, NoMedal, Gold,
        Silver, Bronze, Filter, PrepareRoll, ResetRoll, CopySettings, PasteSettings, SelectAll
    ]
);

fn item(title: impl ToString, action: impl gpui::Action) -> MenuItem {
    MenuItem::action(title.to_string(), action)
}

fn menu(title: impl ToString, items: Vec<MenuItem>) -> Menu {
    Menu { name: title.to_string().into(), items, disabled: false }
}

/// The menus and their shortcuts, laid once the app runs.
pub fn install(cx: &mut App) {
    lay(cx, None);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-o", OpenFolder, None),
        KeyBinding::new("cmd-r", Refresh, None),
        KeyBinding::new("cmd-e", Export, None),
        KeyBinding::new("cmd-z", Undo, None),
        KeyBinding::new("cmd-shift-z", Redo, None),
        KeyBinding::new("cmd-shift-r", ResetSettings, None),
        KeyBinding::new("cmd--", ZoomOut, None),
        KeyBinding::new("cmd-=", ZoomIn, None),
        KeyBinding::new("cmd-0", ZoomToFit, None),
        KeyBinding::new("cmd-k", Crop, None),
        KeyBinding::new("cmd-l", Filter, None),
        KeyBinding::new("cmd-c", CopySettings, None),
        KeyBinding::new("cmd-v", PasteSettings, None),
        KeyBinding::new("cmd-a", SelectAll, None),
    ]);
}

/// The menus laid again, the filter's item naming what the gallery keeps.
pub fn lay(cx: &App, filter: Option<oni_settings::Medal>) {
    let filtered = filter.map_or(tr("Filter: All Photos").to_string(), |m| oni_i18n::tr!("Filter: {medal}", medal = oni_app::library::medal(m)));
    let sep = MenuItem::separator;
    cx.set_menus([
        Menu { name: "ONI".into(), items: vec![item(tr("Hide ONI"), Hide), sep(), item(tr("Quit ONI"), Quit)], disabled: false },
        menu(tr("File"), vec![
            item(tr("Open Folder…"), OpenFolder),
            item(tr("Export…"), Export),
            sep(),
            item(tr("Refresh"), Refresh),
            item(tr("Show the Selected Photo"), Reveal),
        ]),
        menu(tr("Edit"), vec![item(tr("Undo"), Undo), item(tr("Redo"), Redo), sep(), item(tr("Select All"), SelectAll), sep(), item(tr("Reset Settings"), ResetSettings)]),
        menu(tr("View"), vec![
            item(tr("Zoom Out"), ZoomOut),
            item(tr("Zoom In"), ZoomIn),
            item(tr("Zoom to Fit"), ZoomToFit),
            sep(),
            item(tr("Crop and Straighten"), Crop),
            item(tr("Bigger Brush"), BiggerBrush),
            item(tr("Smaller Brush"), SmallerBrush),
        ]),
        menu(tr("Labels"), vec![item(tr("None"), NoMedal), item(tr("Gold"), Gold), item(tr("Silver"), Silver), item(tr("Bronze"), Bronze), sep(), MenuItem::action(filtered, Filter)]),
        menu(tr("Rolls"), vec![item(tr("Prepare the Roll…"), PrepareRoll), item(tr("Reset the Roll…"), ResetRoll)]),
        menu(tr("Settings"), vec![item(tr("Copy Settings…"), CopySettings), item(tr("Paste Settings"), PasteSettings)]),
    ]);
}

impl Studio {
    /// The root's listeners for every menu item the window answers.
    pub fn menu_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        let medal = |key: &'static str| move |this: &mut Studio, cx: &mut Context<Studio>| this.lay_medal(crate::medals::of_key(key).unwrap_or_default(), cx);
        let (none, gold, silver, bronze) = (medal("0"), medal("1"), medal("2"), medal("3"));
        root.on_action(cx.listener(|this, _: &OpenFolder, _w, cx| this.ask_folder(cx)))
            .on_action(cx.listener(|this, _: &Refresh, _w, cx| this.refresh(cx)))
            .on_action(cx.listener(|this, _: &Reveal, _w, _cx| this.reveal_selected()))
            .on_action(cx.listener(|this, _: &Export, window, cx| this.export(window, cx)))
            .on_action(cx.listener(|this, _: &Undo, _w, cx| this.history_step(true, cx)))
            .on_action(cx.listener(|this, _: &Redo, _w, cx| this.history_step(false, cx)))
            .on_action(cx.listener(|this, _: &ResetSettings, _w, cx| if this.editing { this.reset_photo(cx) }))
            .on_action(cx.listener(|this, _: &ZoomOut, _w, cx| this.zoom_step(-1, cx)))
            .on_action(cx.listener(|this, _: &ZoomIn, _w, cx| this.zoom_step(1, cx)))
            .on_action(cx.listener(|this, _: &ZoomToFit, _w, cx| this.zoom_fit(cx)))
            .on_action(cx.listener(|this, _: &Crop, _w, cx| if this.editing { this.tab_to(Tab::Crop, cx) }))
            .on_action(cx.listener(|this, _: &BiggerBrush, _w, cx| if this.editing { this.resize_brush(BRUSH_STEP, cx) }))
            .on_action(cx.listener(|this, _: &SmallerBrush, _w, cx| if this.editing { this.resize_brush(-BRUSH_STEP, cx) }))
            .on_action(cx.listener(move |this, _: &NoMedal, _w, cx| none(this, cx)))
            .on_action(cx.listener(move |this, _: &Gold, _w, cx| gold(this, cx)))
            .on_action(cx.listener(move |this, _: &Silver, _w, cx| silver(this, cx)))
            .on_action(cx.listener(move |this, _: &Bronze, _w, cx| bronze(this, cx)))
            .on_action(cx.listener(|this, _: &Filter, _w, cx| if !this.editing { this.cycle_filter(cx) }))
            .on_action(cx.listener(|this, _: &PrepareRoll, _w, cx| this.ask_prepare(cx)))
            .on_action(cx.listener(|this, _: &ResetRoll, window, cx| this.ask_reset_roll(window, cx)))
            .on_action(cx.listener(|this, _: &CopySettings, _w, _cx| this.copy_settings()))
            .on_action(cx.listener(|this, _: &PasteSettings, window, cx| this.paste_settings(window, cx)))
            .on_action(cx.listener(|this, _: &SelectAll, _w, cx| if !this.editing { this.select_all(cx) }))
    }

    /// ⌘Z and ⇧⌘Z: the open photo's step in the editor, the gallery's in the gallery.
    fn history_step(&mut self, undo: bool, cx: &mut Context<Self>) {
        match self.editing {
            true => self.command(if undo { Command::Undo } else { Command::Redo }, cx),
            false => self.gallery_step(undo, cx),
        }
    }

    fn select_all(&mut self, cx: &mut Context<Self>) {
        self.selected = self.shown().into_iter().collect();
        cx.notify();
    }

    /// Prepare the Roll…: the gallery's column on the film step, for the roll the selection or the open photo brings.
    pub fn ask_prepare(&mut self, cx: &mut Context<Self>) {
        self.back(cx);
        self.prepare.asked = true;
        cx.notify();
    }
}

/// A step's shortcut, pressed as a hand would: on the studio's focus, through the bindings and then the window's keys.
pub fn press(keys: &str, studio: &WeakEntity<Studio>, cx: &mut AsyncApp) {
    // GPUI's parser holds its source for good; a run's few strokes live as long as the run.
    let keys: &'static str = Box::leak(keys.to_string().into_boxed_str());
    let (Ok(focus), Some(stroke)) = (studio.update(cx, |s, _| s.focus.clone()), Keystroke::parse(keys).ok()) else { return };
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            window.focus(&focus, cx);
            window.dispatch_keystroke(stroke, cx);
        });
    });
}
