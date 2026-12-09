//! The window: the bar over the gallery or the editor, and the app that opens it on a roll.

use crate::canvas::{CanvasView, Folders, Renderer};
use crate::gallery::Drawer;
use crate::histogram::HistogramView;
use crate::studio::{self, Studio};
use crate::theme::{self, c};
use crate::{eyes, geom, steps};
use futures::StreamExt;
use gpui::{
    App, AppContext, Bounds, MouseButton, Context, IntoElement, Render, SharedString, StyleRefinement, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowOptions, div, point, prelude::*, px, size,
};
use oni_core::{Archive, Command, EditorStore};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The roll's photos, by name: every file but sidecars and hidden ones.
pub fn photos(roll: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(roll)
        .map(|d| d.filter_map(Result::ok).map(|e| e.path()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.is_file())
        .filter(|p| p.file_name().is_some_and(|n| !n.to_string_lossy().starts_with('.')))
        .filter(|p| p.extension().is_some_and(|e| !matches!(e.to_ascii_lowercase().to_str(), Some("json" | "log" | "xmp"))))
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|p| !crate::prepare_passes::is_pass(p))
        .collect();
    out.sort();
    out
}

/// A folder the environment names, else one of the editor's own under the system's temporary folder, so a run
/// never writes into the support or caches folders of the app a person uses.
fn folder(var: &str, own: &str) -> PathBuf {
    let dir = std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("oni-studio").join(own));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// GPUI's layer waits for the display on each present, so its main thread blocks in `nextDrawable` once the
/// compositor lags the display link; presented unsynced, the compositor takes the latest frame.
fn unsync_layer(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::AppKit(h) = handle.as_raw() else { return };
    let view = h.ns_view.as_ptr() as *const objc2_app_kit::NSView;
    // SAFETY: the handle is the window's live NSView, read on the main thread.
    unsafe {
        if let Some(layer) = (*view).layer() {
            let _: () = objc2::msg_send![&*layer, setDisplaySyncEnabled: false];
        }
    }
}

impl Studio {
    fn bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let key = |id: &'static str, glyph: &'static str| {
            div()
                .id(id)
                .h(px(26.0))
                .px(px(theme::SPACE_SM))
                .flex()
                .items_center()
                .rounded(theme::radius_badge())
                .bg(c(theme::KEYCAP))
                .text_color(c(theme::TEXT_SECONDARY))
                .cursor_pointer()
                .hover(|s| s.text_color(c(theme::TEXT)))
                .child(glyph)
        };
        let name = format!("{}   {} / {}", studio::name_of(self.path()), self.index + 1, self.paths.len());
        div()
            .id("bar")
            .h(px(44.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(theme::SPACE_SM))
            .pl(px(84.0))
            .pr(px(theme::SPACE_MD))
            .bg(c(theme::PANEL))
            .border_b_1()
            .border_color(c(theme::SEPARATOR))
            .on_mouse_down(gpui::MouseButton::Left, |e, window, _| {
                if e.click_count == 1 {
                    window.start_window_move();
                }
            })
            .child(div().text_size(px(theme::TITLE_SIZE)).font_weight(gpui::FontWeight::BOLD).child("ONI"))
            .child(div().flex_1().text_color(c(theme::TEXT_SECONDARY)).child(name))
            .children(self.notice.clone().map(|n| div().text_color(c(theme::TEXT_TERTIARY)).child(n)))
            .children(self.invite_view(cx))
            .children(self.exporting.clone().map(|stop| {
                key("export-stop", oni_i18n::tr("Stop")).on_click(move |_e, _w, _cx| stop.store(true, std::sync::atomic::Ordering::Relaxed))
            }))
            .child(key("export", oni_i18n::tr("Export")).on_click(cx.listener(|this, _e, _w, cx| this.toggle_export_sheet(cx))))
            .when(!self.editing, |bar| {
                bar.child(key("reset-roll", oni_i18n::tr("Reset the Roll…")).on_click(cx.listener(|this, _e, window, cx| this.ask_reset_roll(window, cx))))
                    .child(self.filter_key(cx))
                    .child(key("edit", oni_i18n::tr("Edit")).on_click(cx.listener(|this, _e, _w, cx| this.edit(cx))))
                    .children(Studio::wrapped_title().map(|t| key("wrapped", t).on_click(cx.listener(|this, _e, _w, cx| this.show_wrapped(cx)))))
            })
            .when(self.editing, |bar| {
                bar.child(key("gallery", oni_i18n::tr("Gallery")).on_click(cx.listener(|this, _e, _w, cx| this.back(cx))))
                    .child(key("reset", oni_i18n::tr("Reset")).on_click(cx.listener(|this, _e, _w, cx| this.reset_photo(cx))))
                    .child(
                        key("history", oni_i18n::tr("Edits"))
                            .when(self.history_shown, |k| k.text_color(c(theme::ACCENT)))
                            .on_click(cx.listener(|this, _e, _w, cx| this.toggle_history(cx))),
                    )
                    .child(
                        key("compare", oni_i18n::tr("Compare"))
                            .when(self.split.is_some(), |k| k.text_color(c(theme::ACCENT)))
                            .on_click(cx.listener(|this, _e, _w, cx| this.toggle_compare(cx))),
                    )
                    .child(key("undo", "↶").on_click(cx.listener(|this, _e, _w, cx| this.command(Command::Undo, cx))))
                    .child(key("redo", "↷").on_click(cx.listener(|this, _e, _w, cx| this.command(Command::Redo, cx))))
                    .child(key("before", "←").on_click(cx.listener(|this, _e, _w, cx| this.walk(-1, cx))))
                    .child(key("after", "→").on_click(cx.listener(|this, _e, _w, cx| this.walk(1, cx))))
            })
    }
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.lay_menus(cx);
        if !self.editing {
            self.lay_columns(window, cx);
        }
        self.lay_export(window, cx);
        let body = if self.editing { self.editor(cx).into_any_element() } else { self.gallery(window, cx).into_any_element() };
        let root = self.menu_actions(div(), cx);
        root.size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Studio::key))
            .font_family(SharedString::from(theme::FAMILY))
            .text_size(px(theme::BODY_SIZE))
            .text_color(c(theme::TEXT))
            .bg(c(theme::CANVAS))
            .relative()
            .child(self.bar(cx))
            .child(body)
            .children(self.sheets(window, cx))
            .children(self.welcome_view(window.viewport_size(), cx))
            .children(self.wrapped_view(window.viewport_size(), cx))
    }
}

impl Studio {
    /// The canvas and the panel.
    fn editor(&self, cx: &Context<Self>) -> impl IntoElement {
        let canvas = div()
            .id("canvas-area")
            .relative()
            .flex_1()
            .min_h_0()
            .when(self.armed.is_some(), |d| d.cursor_crosshair())
            .on_mouse_down(MouseButton::Left, cx.listener(Studio::canvas_down))
            .on_mouse_move(cx.listener(Studio::canvas_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Studio::canvas_up))
            .on_scroll(cx.listener(Studio::canvas_scroll))
            .on_pinch(cx.listener(Studio::canvas_pinch))
            .child(self.canvas.clone().cached(StyleRefinement::default().size_full()))
            .child(geom::probe("canvas"))
            .children(self.frame_marks(cx))
            .children(self.brush_marks(cx))
            .children(self.found_veil(cx))
            .children(self.found_rings(cx))
            .children(self.loupe(cx))
            .children(self.sheet_view())
            .on_hover(cx.listener(|this, over: &bool, _w, cx| {
                if !*over {
                    this.pointer = None;
                    cx.notify();
                }
            }));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(div().flex_1().h_full().flex().flex_col().child(canvas).children(self.shelf_strip(cx)))
            .when(!self.panel_hidden, |d| d.child(div().w(px(theme::PANEL_WIDTH)).flex_none().h_full().child(self.panel(cx))))
            .children(self.history_column(cx))
    }
}

impl Studio {
    /// The brush along the stroke under way and under the pointer, on the canvas.
    fn brush_marks(&self, cx: &Context<Self>) -> Vec<gpui::AnyElement> {
        let (Some(r), Some(origin)) = (self.brush_shown(cx), geom::get("canvas").map(|b| b.origin)) else { return Vec::new() };
        let disc = |at: gpui::Point<gpui::Pixels>| div().absolute().left(at.x - origin.x - r).top(at.y - origin.y - r).size(r * 2.0).rounded_full();
        let mut marks: Vec<gpui::AnyElement> = self.stroke.iter().map(|(at, _)| disc(*at).bg(theme::c(theme::BRUSH_FILL)).into_any_element()).collect();
        if let Some(at) = self.pointer {
            marks.push(disc(at).border_1().border_color(theme::c(theme::TEXT)).into_any_element());
        }
        marks
    }
}

/// The blocks folded as the app keeps them, those folded by default unless the hand opened them.
fn folds(preferences: &oni_engine::preferences::Preferences) -> std::collections::HashSet<&'static str> {
    let kept = |b: &str| preferences.string(&format!("{}{b}", oni_engine::folds::PREFIX));
    let all = oni_params::Tab::ALL.into_iter().flat_map(oni_params::blocks);
    all.filter(|b| oni_engine::folds::folded(kept(b), oni_params::FOLDED.contains(b))).collect()
}

pub fn run() {
    let roll = std::env::args_os().nth(1).map(PathBuf::from).expect("oni-studio <roll folder>");
    let paths = photos(&roll);
    let unprepared = crate::preparing::unprepared(&paths);
    assert!(!paths.is_empty(), "the folder holds no photo");
    let support = crate::diagnostic::logged(folder("ONI_SUPPORT", "support"));
    let patches = oni_engine::patches::instance(&folder("ONI_CACHES", "caches"), &support);
    oni_engine::measuring::set_folders(&support, Some(patches.clone()));
    let preferences = oni_engine::preferences::Preferences::load(&support);
    oni_engine::viewport::KEEP_ZOOM.store(preferences.bool(oni_engine::preferences::KEEP_ZOOM).unwrap_or(false), std::sync::atomic::Ordering::Relaxed);
    preferences.auto_modes().make_current();
    let whole = preferences.bool(oni_engine::preferences::FULL_DECODE).unwrap_or(false);
    oni_engine::render::FULL_DECODE.store(whole, std::sync::atomic::Ordering::Relaxed);
    oni_i18n::set(oni_engine::language::resolved(oni_engine::language::chosen(&preferences)));
    let stored = preferences.value(oni_measure::roll::BASE_RADIUS_KEY).and_then(|v| v.as_f64());
    let base_radius = oni_measure::pipette::radius(stored.unwrap_or(oni_measure::roll::BASE_RADIUS));
    let brush = preferences.value(oni_engine::preferences::BRUSH_RADIUS).and_then(|v| v.as_f64()).unwrap_or(oni_settings::frame::Correction::DEFAULT_RADIUS);
    let prefs = oni_params::Prefs { enlarger: preferences.filtration_cmy(), base_radius, brush };
    let folded = folds(&preferences);
    let background = std::env::var("ONI_BACKGROUND").is_ok_and(|v| v == "1");

    gpui_platform::application().run(move |cx: &mut App| {
        cx.text_system().add_fonts(crate::theme::fonts()).expect("ONI's faces");
        crate::menus::install(cx);
        crate::field::bind(cx);
        // One window: closing it ends the app.
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let (landed_tx, mut landed_rx) = futures::channel::mpsc::unbounded();
        let renderer = Renderer::start(Folders { support: support.clone(), patches, proof: crate::exporting::proof(&support) }, landed_tx);
        let (tiles_tx, mut tiles_rx) = futures::channel::mpsc::unbounded();
        let drawer = Drawer::start(renderer.engine.clone(), support.clone(), tiles_tx);
        let (sheet_tx, mut sheet_rx) = futures::channel::mpsc::unbounded();
        let sheet = crate::together::Sheet::start(renderer.engine.clone(), sheet_tx);
        for p in &paths {
            drawer.ask(p);
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds { origin: point(px(0.0), px(0.0)), size: size(px(1600.0), px(1000.0)) })),
            titlebar: Some(TitlebarOptions { title: Some("ONI".into()), appears_transparent: true, traffic_light_position: Some(point(px(18.0), px(16.0))) }),
            focus: !background,
            show: true,
            app_owns_titlebar_drag: true,
            inactive_frame_interval: None,
            window_background: WindowBackgroundAppearance::Opaque,
            use_display_p3: true,
            ..Default::default()
        };
        let window = cx.open_window(options, move |window, cx| {
            unsync_layer(window);
            cx.new(|cx: &mut Context<Studio>| {
                let size = Rc::new(Cell::new(((0, 0), 1.0)));
                let weak = cx.weak_entity();
                let resized: Rc<dyn Fn((u32, u32), &mut App)> = Rc::new(move |_, cx| {
                    let _ = weak.update(cx, |s, _| s.offer());
                });
                let canvas = cx.new(|_| CanvasView { shown: None, size: size.clone(), resized, landings: Vec::new(), split: None });
                let (shown, scripted) = (canvas.downgrade(), canvas.clone());
                let histogram = cx.new(|_| HistogramView::default());
                let counted = histogram.downgrade();
                cx.spawn(async move |_, cx| {
                    while let Some(l) = landed_rx.next().await {
                        match l {
                            Ok(l) => {
                                let Ok(h) = shown.update(cx, |c, cx| c.landed(l, cx)) else { break };
                                if let Some(h) = h {
                                    let _ = counted.update(cx, |v, cx| v.counted(h, cx));
                                }
                            }
                            Err(e) => eprintln!("render: {}", eyes::said(&e)),
                        }
                    }
                })
                .detach();
                cx.spawn(async move |studio, cx| {
                    while let Some(t) = tiles_rx.next().await {
                        if studio.update(cx, |s, cx| s.tile_landed(t, cx)).is_err() {
                            break;
                        }
                    }
                })
                .detach();
                cx.spawn(async move |studio, cx| {
                    while let Some(f) = sheet_rx.next().await {
                        if studio.update(cx, |s, cx| s.frame_landed(f, cx)).is_err() {
                            break;
                        }
                    }
                })
                .detach();
                let steps = steps::asked();
                if !steps.is_empty() {
                    cx.spawn(async move |studio, cx| steps::run(steps, studio, scripted, cx).await).detach();
                }
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                let store = EditorStore::new(Archive::new(paths.clone(), oni_decode::decodes_via_mosaic));
                let (medals, trashed) = crate::medals::read(&paths);
                let shelf = crate::shelf::Shelf::load(&support);
                let finder = crate::finding::Finder::load(&support);
                let mut studio = Studio {
                    store,
                    paths,
                    index: 0,
                    renderer,
                    canvas,
                    size,
                    focus,
                    tab: oni_params::Tab::Colour,
                    folded: folded.clone(),
                    photo_folds: Default::default(),
                    roll: None,
                    trashed,
                    trash_open: false,
                    settings_open: false,
                    export_sheet: Default::default(),
                    wrapped: Default::default(),
                    welcome: None,
                    marking: false,
                    panel_hidden: false,
                    split: None,
                    splitting: false,
                    history_shown: false,
                    chosen: Vec::new(),
                    menus_laid: None,
                    year_last: Default::default(),
                    drag: None,
                    listing: None,
                    reading: None,
                    notice: None,
                    unprepared: unprepared.clone(),
                    prepare: Default::default(),
                    prefs,
                    viewport: Default::default(),
                    grab: None,
                    histogram,
                    editing: false,
                    tiles: Default::default(),
                    drawer,
                    sheet,
                    sheet_frames: Default::default(),
                    sides: Default::default(),
                    columns: oni_engine::gallery::kept_columns(&preferences),
                    armed: None,
                    changes: 0,
                    stroke: Vec::new(),
                    painting: false,
                    pointer: None,
                    held: None,
                    support: support.clone(),
                    selected: std::collections::BTreeSet::from([0]),
                    exporting: None,
                    medals,
                    filter: None,
                    shelf,
                    finder,
                    apart: std::sync::Arc::default(),
                };
                // The open photo's last edits written as the window closes or the app quits.
                let me = cx.entity().downgrade();
                window.on_window_should_close(cx, move |_, cx| {
                    let _ = me.update(cx, |s, _| s.store.flush());
                    true
                });
                cx.on_app_quit(|s, _| {
                    s.store.flush();
                    async {}
                })
                .detach();
                studio.welcome_at_launch(cx);
                if std::env::var("ONI_STUDIO_EDIT").is_ok_and(|v| v == "1") {
                    studio.edit(cx);
                }
                studio
            })
        });
        cx.spawn(async move |cx| {
            if window.await.is_ok() && !background {
                cx.update(|cx| cx.activate(true));
            }
        })
        .detach();
    });
}
