//! The window: the bar over the gallery or the editor, and the app that opens it on a roll.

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
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions, div, point, prelude::*, size,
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
        self.lay_menus(cx);
        self.lay_columns(window, cx);
        self.lay_export(window, cx);
        self.editors_fed(cx);
        self.sheet.spans = self.together_spans();
        let exporting = self.export_sheet.open;
        let body = match (exporting, self.editing) {
            (true, _) => self.export_mode(cx),
            (false, true) => self.editor(cx).into_any_element(),
            (false, false) => self.gallery(window, cx).into_any_element(),
        };
        let root = self.menu_actions(div(), cx);
        root.size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Studio::key))
            .font_family(SharedString::from(theme::FAMILY))
            .text_size(px(theme::BODY_SIZE))
            .text_color(c(theme::TEXT))
            .bg(c(theme::PANEL))
            .relative()
            .when(!exporting, |d| d.child(self.bar(window, cx)))
            .when(exporting, |d| d.child(div().h(px(theme::BAR_HEIGHT)).flex_none()))
            .child(body)
            .children(self.notice_view(cx))
            .children(self.sheets(window, cx))
            .children(self.welcome_view(window.viewport_size(), cx))
            .children(self.wrapped_view(window.viewport_size(), cx))
            .children(self.popup_view(cx))
            .children(crate::app::starter::view())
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
            .children(self.sheet_view())
            .children(self.failure_card(cx))
            .children(self.read_only_badge())
            .on_hover(cx.listener(|this, over: &bool, _w, cx| {
                if !*over {
                    this.pointer = None;
                    cx.notify();
                }
            }));
        // Crop lays no presets on its canvas.
        let presets = (self.tab != oni_params::Tab::Crop).then(|| self.presets_tab(cx)).into_iter().flatten();
        let card = crate::app::card::card().rounded_tr(px(0.0)).p(px(theme::CARD_PAD)).flex().child(canvas).child(self.canvas_band(cx)).children(presets);
        let card = card.when_some(self.ring(), |d, ink| d.border_2().border_color(c(ink)));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .when(!self.library_hidden, |d| d.children(self.nav_column(cx)))
            .child(div().flex_1().h_full().flex().flex_col().child(card).child(self.status_line(cx)))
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

/// The blocks folded, those folded by default unless the hand opened them.
fn folds(preferences: &oni_engine::preferences::Preferences) -> std::collections::HashSet<&'static str> {
    let kept = |b: &str| preferences.string(&format!("{}{b}", oni_engine::folds::PREFIX));
    let all = oni_params::Tab::ALL.into_iter().flat_map(oni_params::blocks);
    all.filter(|b| oni_engine::folds::folded(kept(b), oni_params::FOLDED.contains(b))).collect()
}

/// The folder a launch shows: the one it is handed, else the one opened last, while either lists a photo.
fn opened(preferences: &oni_engine::preferences::Preferences) -> Option<(PathBuf, crate::gallery::bands::Listed)> {
    let named = std::env::args_os().nth(1).map(PathBuf::from);
    let last = preferences.string(oni_engine::preferences::OPENED_FOLDER).map(PathBuf::from);
    named.into_iter().chain(last).map(|f| (f.clone(), crate::gallery::bands::listed(&f))).find(|(_, p)| !p.0.is_empty())
}

/// A folder picked in the system's panel, asked again while the one picked holds no photo; dismissed, the app ends.
fn ask_first(cx: &mut App, start: impl FnOnce(&mut App, PathBuf, crate::gallery::bands::Listed) + 'static) {
    let options = gpui::PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(oni_i18n::tr("Open").into()) };
    let picked = cx.prompt_for_paths(options);
    cx.spawn(async move |cx| {
        let folder = picked.await.ok().and_then(Result::ok).flatten().and_then(|p| p.into_iter().next());
        cx.update(|cx| match folder {
            None => cx.quit(),
            Some(f) => match crate::gallery::bands::listed(&f) {
                p if p.0.is_empty() => ask_first(cx, start),
                p => start(cx, f, p),
            },
        });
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
    let prefs = oni_params::Prefs { enlarger: preferences.filtration_cmy(), base_radius, brush, undeclared: None };
    let folded = folds(&preferences);
    let background = std::env::var("ONI_BACKGROUND").is_ok_and(|v| v == "1");
    let shown = opened(&preferences);

    let start = move |cx: &mut App, folder: PathBuf, (paths, bands): crate::gallery::bands::Listed| {
        let _ = oni_engine::preferences::Preferences::load(&support).set(oni_engine::preferences::OPENED_FOLDER, folder.to_string_lossy().into());
        let unprepared = crate::prepare::unprepared(&paths);
        let (landed_tx, mut landed_rx) = futures::channel::mpsc::unbounded();
        let renderer = Renderer::start(Folders { support: support.clone(), patches, proof: crate::export::proof(&support) }, landed_tx);
        let (tiles_tx, mut tiles_rx) = futures::channel::mpsc::unbounded();
        let drawer = Drawer::start(renderer.engine.clone(), support.clone(), tiles_tx);
        let (sheet_tx, mut sheet_rx) = futures::channel::mpsc::unbounded();
        let sheet = crate::editor::tools::sheet::Sheet::start(renderer.engine.clone(), sheet_tx);
        for p in &paths {
            drawer.ask(p);
        }
        let stock_files = crate::app::stock_files::Watch::start(&support);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds { origin: point(px(0.0), px(0.0)), size: size(px(1600.0), px(1000.0)) })),
            titlebar: Some(TitlebarOptions { title: Some(oni_i18n::marked("ONI").into()), appears_transparent: true, traffic_light_position: Some(point(px(18.0), px(16.0))) }),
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
                let canvas = cx.new(|_| CanvasView { shown: None, size: size.clone(), resized, landings: Vec::new(), split: None, standing: Default::default() });
                let (shown, scripted) = (canvas.downgrade(), canvas.clone());
                let histogram = cx.new(|_| HistogramView::new(crate::ds::theme::PANEL_WIDTH, crate::editor::histogram::HEIGHT));
                let counted = histogram.downgrade();
                cx.spawn(async move |failed, cx| {
                    while let Some(l) = landed_rx.next().await {
                        match l {
                            Ok(mut l) => {
                                let _ = failed.update(cx, |s, cx| s.landing(&mut l, cx));
                                let Ok(h) = shown.update(cx, |c, cx| c.landed(l, cx)) else { break };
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
                cx.spawn(async move |studio, cx| {
                    while let Some(f) = sheet_rx.next().await {
                        if studio.update(cx, |s, cx| s.frame_landed(f, cx)).is_err() {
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
                let store = EditorStore::new(Archive::new(paths.clone(), oni_decode::decodes_via_mosaic));
                let (medals, trashed, gear) = crate::gallery::medals::read(&paths);
                let shelf = crate::presets::shelf::Shelf::load(&support);
                let finder = crate::editor::tools::dedust::auto::Finder::load(&support);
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
                    settings_page: 0,
                    export_sheet: Default::default(),
                    wrapped: Default::default(),
                    welcome: None,
                    panel_hidden: false,
                    kit_asked: false,
            library_hidden: false,
                    strip_singles: false,
                    split: None,
                    splitting: false,
                    history_shown: false,
                    tool_entry: None,
                    channel_tab: 0,
                    window_board: None,
                    typing: None,
                    details: crate::editor::panel::details_band::DetailsBand::default(),
                    levels: crate::editor::panel::levels::LevelsState::new(cx),
                    editors: crate::editor::panel::plots::EditorsState::new(cx),
                    copying: Default::default(),
                    chosen: Vec::new(),
                    menus_laid: None,
                    year_last: Default::default(),
                    drag: None,
                    grip: Default::default(),
                    dial: None,
                    listing: None,
                    stock_search: None,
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
                    sides: crate::library::navigator::Sides { bands, ..Default::default() },
                    columns: oni_engine::gallery::kept_columns(&preferences),
                    armed: None,
                    changes: 0,
                    stroke: Vec::new(),
                    painting: false,
                    pointer: None,
                    held: None,
                    support: support.clone(),
                    selected: std::collections::BTreeSet::new(),
                    popup: None,
                    kept_press: None,
                    disk_busy: None,
                    exporting: None,
                    exported: (0, 0),
                    medals,
                    filter: Default::default(),
                    gear,
                    shelf,
                    finder,
                    apart: std::sync::Arc::default(),
                    updates: Default::default(),
                    report: Default::default(),
                    projects: Default::default(),
                    places_due: false,
                    migrating: Default::default(),
                    close_asked: None,
                    converting: Default::default(),
                    kit: crate::kit::Kit::load(&support),
                };
                // The open photo's last edits and the text typed in a field written as the window closes or the app quits,
                // a close that would lose work asked first.
                let me = cx.entity().downgrade();
                window.on_window_should_close(cx, move |window, cx| me.update(cx, |s, cx| s.may_close(window, cx)).unwrap_or(true));
                cx.on_app_quit(|s, cx| {
                    let _ = s.closing(cx);
                    async {}
                })
                .detach();
                studio.welcome_at_launch(cx);
                crate::app::clicks::load(&preferences);
                studio.lay_appearance(&preferences, window, cx);
                studio.start_updates(window, cx);
                studio.brought(brought, cx);
                studio.load_projects(cx);
                studio.dng_folder_read(cx);
                studio.resume_draft(cx);
                studio.kit_recount(cx);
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
    };
    gpui_platform::application().with_assets(crate::ds::icons::Icons).run(move |cx: &mut App| {
        if std::env::var_os("ONI_STUDIO_STEPS").is_some() {
            crate::app::launch::unseen();
        }
        cx.text_system().add_fonts(crate::ds::theme::fonts()).expect("ONI's faces");
        crate::app::menus::install(cx);
        crate::ds::text_field::bind(cx);
        // One window: closing it ends the app.
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        match shown {
            Some((folder, paths)) => start(cx, folder, paths),
            None => ask_first(cx, start),
        }
    });
}
