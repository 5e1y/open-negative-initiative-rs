//! The window: the bar over the gallery or the editor, and the app that opens it on a roll.

use crate::app::{chrome, mode_rings};
use crate::editor::canvas::{CanvasView, Folders, Renderer};
use crate::gallery::Drawer;
use crate::editor::histogram::HistogramView;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use crate::editor::reader;
use crate::ds::geom;
use crate::scripting::steps;
use futures::StreamExt;
use gpui::{
    App, AppContext, Bounds, MouseButton, Context, IntoElement, Render, SharedString, StyleRefinement,
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions, div, prelude::*, size,
};
use crate::ds::theme::px;
use oni_core::{Archive, EditorStore};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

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

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::scripting::records::rec("build", 0);
        crate::ds::geom::frame();
        crate::help::notes::follow(self);
        self.lay_listing();
        self.lay_chrome(window);
        self.lay_menus(cx);
        self.lay_columns(window, cx);
        self.lay_files(cx);
        self.lay_floating();
        self.lay_panel();
        self.lay_export(window, cx);
        self.lay_load_bar(cx);
        self.editors_fed(cx);
        let exporting = self.export.sheet.open;
        let body = match (exporting, self.editing) {
            (true, _) => self.export_mode(cx),
            (false, true) => self.editor_screen(cx).into_any_element(),
            (false, false) => self.gallery_screen(window, cx).into_any_element(),
        };
        let root = self.menu_actions(div(), window, cx);
        root.size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Studio::key))
            .on_key_up(cx.listener(Studio::key_up))
            .on_drag_move(cx.listener(Studio::finder_carried))
            .child(self.finder_drops(cx))
            .font_family(SharedString::from(theme::FAMILY))
            .text_size(px(theme::BODY_SIZE))
            .text_color(c(theme::TEXT))
            .bg(c(theme::PANEL))
            .relative()
            .child(self.bar_room(window, cx))
            .child(body)
            .children(self.flight_view(cx))
            .children(self.rings_view())
            .children(self.notice_view(cx))
            .children(self.sheets(window, cx))
            .children(crate::ds::scrim_fade())
            .children(self.welcome_view(window.viewport_size(), cx))
            .children(self.wrapped_view(window.viewport_size(), cx))
            .children(self.popup_view(cx))
            .children(crate::help::card::layer(window))
            .children(crate::ds::tip::layer(window))
            .children(crate::app::starter::view())
    }
}

impl Studio {
    /// The canvas and the panel.
    fn editor_screen(&self, cx: &Context<Self>) -> impl IntoElement {
        let canvas = div()
            .id("canvas-area")
            .relative()
            .flex_1()
            .min_h_0()
            .when(self.armed().is_some(), |d| d.cursor_crosshair())
            .on_mouse_down(MouseButton::Left, cx.listener(Studio::canvas_down)).on_mouse_down(MouseButton::Right, cx.listener(Studio::canvas_menu))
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
            .children(self.failure_card(cx))
            .children(self.read_only_badge())
            .children(self.held(cx))
            .on_hover(cx.listener(|this, over: &bool, _w, cx| {
                if !*over {
                    this.editor.pointer = None;
                    cx.notify();
                }
            }));
        // Crop lays no presets on its canvas.
        let presets = (self.editor.tab != oni_params::Tab::Crop).then(|| self.presets_tab(cx)).into_iter().flatten();
        let card = crate::app::card::card().rounded_tr(px(0.0)).p(px(theme::CARD_PAD)).flex().child(canvas).child(self.canvas_band(cx)).children(presets);
        // The card squares its corners where no column stands beside it, and its rings with it.
        let (left, right) = (self.editor.library_hidden, self.editor.panel.hidden);
        let card = card.when(left, |d| d.rounded_l(px(0.0))).when(right, |d| d.rounded_br(px(0.0))).child(mode_rings::mark(mode_rings::CARD));
        let card = card.children(self.floating(cx));
        // Back from the export, the columns travel in from the window's sides as the bar comes down.
        let away = self.travel();
        let nav = (!left).then(|| self.nav_column(cx)).flatten().map(|n| div().relative().left(px((-away * theme::LIBRARY_WIDTH).round())).child(n));
        let panel = (!right).then(|| div().relative().left(px((away * theme::PANEL_WIDTH).round())).w(px(theme::PANEL_WIDTH)).flex_none().h_full().child(self.panel(cx)));
        let area = self.card_area(div().id("card-area").flex_1().h_full().flex().flex_col().child(card).child(self.status_line(cx)), cx);
        div().flex_1().min_h_0().flex().children(nav).child(area).children(panel).children(self.history_column(cx))
    }
}

impl Studio {
    /// The brush along the stroke under way and under the pointer, on the canvas.
    fn brush_marks(&self, cx: &Context<Self>) -> Vec<gpui::AnyElement> {
        let (Some(r), Some(origin)) = (self.brush_shown(cx), geom::get("canvas").map(|b| b.origin)) else { return Vec::new() };
        let disc = |at: gpui::Point<gpui::Pixels>| div().absolute().left(at.x - origin.x - r).top(at.y - origin.y - r).size(r * 2.0).rounded_full();
        let stroke = match &self.editor.hold {
            Some(crate::editor::navigate::Hold::Stroke(points)) => points.as_slice(),
            _ => &[],
        };
        let mut marks: Vec<gpui::AnyElement> = stroke.iter().map(|(at, _)| disc(*at).bg(theme::c(theme::BRUSH_FILL)).into_any_element()).collect();
        if let Some(at) = self.editor.pointer {
            marks.push(disc(at).border_1().border_color(theme::c(theme::TEXT)).into_any_element());
        }
        marks
    }
}

/// The blocks folded, those folded by default unless the hand opened them.
fn folds(preferences: &oni_engine::preferences::Preferences) -> std::collections::HashSet<&'static str> {
    let kept = |b: &str| preferences.string(&format!("{}{b}", oni_engine::folds::PREFIX));
    let all = oni_params::Tab::ALL.into_iter().flat_map(oni_params::blocks);
    all.filter(|b| oni_engine::folds::folded(kept(b), oni_params::FOLDED.contains(b))).collect()
}

/// A folder picked in the system's panel; dismissed, the window opens on none, its gallery saying how to open one.
fn ask_first(cx: &mut App, start: impl FnOnce(&mut App, Option<PathBuf>) + 'static) {
    let options = gpui::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(oni_i18n::tr("Open").into()) };
    let picked = cx.prompt_for_paths(options);
    cx.spawn(async move |cx| {
        let folder = picked.await.ok().and_then(Result::ok).flatten().and_then(|p| p.into_iter().next());
        cx.update(|cx| start(cx, folder));
    })
    .detach();
}

pub fn run() {
    let Some((support, caches, _instance, brought)) = crate::app::launch::folders() else { std::process::exit(2) };
    let patches = oni_engine::patches::instance(&caches, &support);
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
    let prefs = oni_params::Prefs { enlarger: preferences.filtration_cmy(), base_radius, brush, undeclared: None, proofing_paper: false };
    let folded = folds(&preferences);
    let background = std::env::var("ONI_BACKGROUND").is_ok_and(|v| v == "1");
    let shown = crate::app::launch::shown(&support, &preferences);

    // The window opens on no photo, its folder, if any, read off this thread as any folder opened is.
    let start = move |cx: &mut App, folder: Option<PathBuf>| {
        let paths: Vec<String> = Vec::new();
        let (landed_tx, mut landed_rx) = futures::channel::mpsc::unbounded();
        let renderer = Renderer::start(Folders { support: support.clone(), patches, proof: crate::export::proof(&support) }, landed_tx);
        let (tiles_tx, mut tiles_rx) = futures::channel::mpsc::unbounded();
        let drawer = Drawer::start(renderer.engine.clone(), support.clone(), tiles_tx);
        let stock_files = crate::app::stock_files::Watch::start(&support);
        // A launch a person makes opens on the starter's size and grows to the app's as the starter gives way.
        let small = std::env::var_os("ONI_STUDIO_STEPS").is_none();
        let (w, h) = if small { chrome::starter_size() } else { chrome::app_size() };
        let least = if small { (w, h) } else { theme::WINDOW_MIN };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(w), px(h)), cx))),
            window_min_size: Some(size(px(least.0), px(least.1))),
            titlebar: Some(TitlebarOptions { title: Some(oni_i18n::marked("Open Negative Initiative").into()), appears_transparent: true, traffic_light_position: None }),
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
            let lights = chrome::lay_lights(window);
            cx.new(|cx: &mut Context<Studio>| {
                let size = Rc::new(Cell::new(((0, 0), 1.0)));
                let weak = cx.weak_entity();
                let resized: crate::editor::canvas::Resized = Rc::new(move |size, cx| weak.update(cx, |s, cx| s.canvas_resized(size, cx)).ok().flatten());
                let canvas = cx.new(|_| CanvasView::new(size.clone(), resized));
                crate::editor::previews::drain(cx);
                let scripted = canvas.clone();
                let histogram = cx.new(|_| HistogramView::new(crate::ds::theme::PANEL_WIDTH, crate::editor::histogram::HEIGHT));
                let counted = histogram.downgrade();
                cx.spawn(async move |failed, cx| {
                    while let Some(l) = landed_rx.next().await {
                        match l {
                            Ok(mut l) => {
                                // A render of a photo no longer open, landing late, is dropped before anything reads it.
                                let Ok(open) = failed.update(cx, |s, _| s.editing && s.path() == l.path) else { break };
                                if !open {
                                    continue;
                                }
                                let _ = failed.update(cx, |s, cx| s.landing(&mut l, cx));
                                let Ok(h) = failed.update(cx, |s, cx| s.canvas_landed(l, cx)) else { break };
                                if let Some(h) = h {
                                    let _ = failed.update(cx, |s, cx| s.editors_counted(h.clone(), cx));
                                    let _ = counted.update(cx, |v, cx| v.counted(h, cx));
                                }
                            }
                            Err((path, e)) => {
                                eprintln!("render: {}", reader::said(&e));
                                let _ = failed.update(cx, |s, cx| s.decode_failed(path, &e, cx));
                            }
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
                stock_files.listen(cx);
                let steps = steps::asked();
                if !steps.is_empty() {
                    cx.spawn(async move |studio, cx| steps::run(steps, studio, scripted, cx).await).detach();
                }
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                let mut store = EditorStore::new(Archive::new(paths.clone(), oni_decode::decodes_via_mosaic));
                crate::app::answered::attach(&mut store, cx);
                let shelf = crate::presets::shelf::Shelf::load(&support);
                let gallery = crate::gallery::Gallery::new(drawer, None, oni_engine::gallery::kept_columns(&preferences));
                let mut studio = Studio {
                    store,
                    paths,
                    index: 0,
                    renderer,
                    canvas,
                    size,
                    focus,
                    roll: None,
                    settings_sheet: Default::default(),
                    export: Default::default(),
                    wrapped: Default::default(),
                    welcome: None,
                    menus_laid: None,
                    listing: None,
                    notice: Default::default(),
                    prepare: Default::default(),
                    prefs,
                    editing: false,
                    changes: 0,
                    support: support.clone(),
                    selected: std::collections::BTreeSet::new(),
                    popup: None,
                    scope: None,
                    disk_busy: None,
                    after_disk: Vec::new(),
                    shelf,
                    updates: Default::default(),
                    report: Default::default(),
                    projects: Default::default(),
                    migrating: Default::default(),
                    close_asked: None,
                    ask: None,
                    converting: Default::default(),
                    kit: crate::kit::Kit::load(&support),
                    editor: crate::editor::Editor::new(folded.clone(), histogram, crate::editor::tools::dedust::auto::Finder::load(&support), cx),
                    gallery,
                    chrome: chrome::Chrome { lights, ..chrome::Chrome::new(small) },
                    loading: Default::default(),
                };
                // The open photo's last edits and the text typed in a field written as the window closes or the app quits,
                // a close that would lose work asked first; a quit waits for every write but those of a disk not answering.
                let me = cx.entity().downgrade();
                window.on_window_should_close(cx, move |_window, cx| me.update(cx, |s, cx| s.may_close(cx)).unwrap_or(true));
                cx.on_app_quit(|s, cx| {
                    let _ = s.closing(cx);
                    if let Some(writer) = s.store.writer() {
                        writer.drain(crate::app::quitting::UNANSWERED);
                    }
                    async {}
                })
                .detach();
                studio.welcome_at_launch(cx);
                crate::app::clicks::load(&preferences);
                studio.lay_appearance(&preferences, window, cx);
                studio.watch_returns(window, cx);
                studio.start_updates(window, cx);
                studio.brought(brought, cx);
                studio.load_projects(cx);
                studio.kit_recount(cx);
                if let Some(folder) = &folder {
                    studio.open_folder(folder, cx);
                }
                if std::env::var("ONI_STUDIO_EDIT").is_ok_and(|v| v == "1") {
                    studio.gallery.opening = Some(Default::default());
                }
                studio
            })
        });
        cx.spawn(async move |cx| {
            let Ok(window) = window.await else { return };
            cx.update(|cx| {
                if let Ok(studio) = window.entity(cx) {
                    crate::app::watchdog::watch(&studio, cx);
                }
                crate::app::watchdog::start();
                if !background {
                    cx.activate(true);
                }
            });
        })
        .detach();
    };
    gpui_platform::application().with_assets(crate::ds::icons::Icons).run(move |cx: &mut App| {
        if std::env::var_os("ONI_STUDIO_STEPS").is_some() {
            crate::app::launch::unseen();
        }
        cx.text_system().add_fonts(crate::ds::theme::fonts()).expect("ONI's faces");
        chrome::untabbed();
        chrome::dock_icon();
        crate::app::menus::install(cx);
        crate::ds::text_field::bind(cx);
        // The main window closing ends the app: the manual's and the log's stand only beside it.
        cx.on_window_closed(|cx, _| {
            if cx.windows().iter().all(|w| crate::help::beside(*w)) {
                cx.quit();
            }
        })
        .detach();
        match shown {
            Some(folder) => start(cx, Some(folder)),
            None => ask_first(cx, start),
        }
    });
}
