//! The steps `script` reads, run in turn on the window's studio and canvas.

mod pointer;

use crate::editor::canvas::CanvasView;
use crate::scripting::shot;
use crate::studio::Studio;
pub use crate::scripting::script::{Step, asked};
use gpui::{AsyncApp, Entity, Focusable, WeakEntity};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// The window drawn as it stands before a step reads or presses it: gpui stops drawing a window others hide,
/// and draws before a key for the same reason (`Window::dispatch_key_event`).
fn drawn(cx: &mut AsyncApp) {
    cx.update(|cx| {
        if let Some(w) = cx.windows().first().copied() {
            let _ = w.update(cx, |_, window, cx| window.draw(cx).clear(cx));
        }
    });
}

/// Files dropped from the Finder at the window's middle: entered, then let go, as the system tells a drop.
fn dropped_in(paths: Vec<std::path::PathBuf>, cx: &mut AsyncApp) {
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| {
            let position = gpui::point(window.viewport_size().width / 2.0, window.viewport_size().height / 2.0);
            let paths = gpui::ExternalPaths(paths.into_iter().collect());
            for e in [gpui::FileDropEvent::Entered { position, paths }, gpui::FileDropEvent::Submit { position }] {
                window.dispatch_event(gpui::PlatformInput::FileDrop(e), cx);
            }
        });
    });
}

/// The wheel turned once over the middle of the element probed as `name`, its content moved `by` points down.
fn scrolled(name: &str, by: f32, cx: &mut AsyncApp) {
    let Some(b) = crate::ds::geom::get(name) else { return };
    let delta = gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(-by)));
    let e = gpui::PlatformInput::Scroll(gpui::ScrollEvent { position: b.center(), delta, ..Default::default() });
    cx.update(|cx| {
        let Some(w) = cx.windows().first().copied() else { return };
        let _ = w.update(cx, |_, window, cx| window.dispatch_event(e, cx));
    });
}

/// The steps run in turn on the window's studio and canvas.
pub async fn run(steps: Vec<Step>, studio: WeakEntity<Studio>, canvas: Entity<CanvasView>, cx: &mut AsyncApp) {
    let pause = |ms: u64, cx: &mut AsyncApp| cx.background_executor().timer(Duration::from_millis(ms));
    // The steps act on what the launch's folder read lands, as a hand acts on the photos it sees.
    while !studio.update(cx, |s, cx| s.reached("read", cx)).unwrap_or(true) {
        pause(20, cx).await;
    }
    for (i, step) in steps.into_iter().enumerate() {
        drawn(cx);
        crate::scripting::records::rec("step", i as u64);
        match step {
            Step::Wait(ms) => pause(ms, cx).await,
            Step::Pick(id, key) => drop(studio.update(cx, |s, cx| s.choose(&id, key.as_deref(), cx))),
            Step::Until(what, ms) => {
                let start = std::time::Instant::now();
                while !studio.update(cx, |s, cx| s.reached(&what, cx)).unwrap_or(true) {
                    if start.elapsed() > Duration::from_millis(ms) {
                        eprintln!("until {what}: not reached in {ms} ms");
                        break;
                    }
                    pause(50, cx).await;
                }
            }
            Step::Edit => {
                let _ = studio.update(cx, |s, cx| s.edit(cx));
            }
            Step::Back => {
                let _ = studio.update(cx, |s, cx| s.back(cx));
            }
            Step::Hundred => {
                let _ = studio.update(cx, |s, cx| s.hundred(cx));
            }
            Step::Walk(n) => {
                let _ = studio.update(cx, |s, cx| s.walk(n, cx));
            }
            Step::Set(id, v) => {
                let _ = studio.update(cx, |s, cx| s.set(&id, v, cx));
            }
            Step::Sweep(id, from, to, notches) => sweep(&studio, &canvas, (&id, from, to, notches), cx).await,
            Step::Export(to) => {
                let _ = studio.update(cx, |s, cx| s.export_to(&to, cx));
            }
            Step::Select(picked) => {
                // As a hand picks: in the gallery the photos alone, the first anchored; beside a photo, a sheet with it.
                let _ = studio.update(cx, |s, cx| {
                    let set: BTreeSet<usize> = picked.iter().copied().filter(|&i| i < s.paths.len()).collect();
                    match set.first().copied() {
                        Some(_) if s.editing => s.join_selection(set, cx),
                        Some(first) => s.select(set, Some(first), first, crate::gallery::Moves::NONE),
                        None => {}
                    }
                    cx.notify();
                });
            }
            Step::Tab(tab) => {
                let _ = studio.update(cx, |s, cx| s.tab_to(tab, cx));
            }
            Step::Frame(h, dx, dy) => {
                let _ = studio.update(cx, |s, cx| {
                    let Some(at) = oni_settings::geometry::handles::Handle::from_index(h).and_then(|h| s.handle_point(h, cx)) else { return };
                    if let Some(held) = s.grab_frame(at, cx) {
                        for k in 1..=10 {
                            let t = k as f32 / 10.0;
                            s.drag_frame(held, gpui::point(at.x + gpui::px(dx * t), at.y + gpui::px(dy * t)), cx);
                        }
                        s.release_frame(cx);
                    }
                });
            }
            Step::WindowDrag(h, dx, dy) => {
                let _ = studio.update(cx, |s, cx| {
                    let Some(at) = oni_settings::geometry::handles::Handle::from_index(h).and_then(|h| s.window_handle_point(h)) else { return };
                    s.grab_window(at);
                    for k in 1..=10 {
                        let t = k as f32 / 10.0;
                        s.drag_window(gpui::point(at.x + gpui::px(dx * t), at.y + gpui::px(dy * t)), cx);
                    }
                    s.release_window(cx);
                });
            }
            Step::Preset(card, press) => {
                let _ = studio.update(cx, |s, cx| match (card, press) {
                    (None, true) => s.save_preset(cx),
                    (Some(i), true) => s.apply_preset(i, cx),
                    (card, false) => s.hover_preset(card, cx),
                });
            }
            Step::Flat(what) => {
                let _ = studio.update(cx, |s, cx| {
                    s.prepare_on_roll(cx);
                    match what.as_str() {
                        "scanner" => s.prepare.digitised.capture = Some(oni_engine::prepare::Capture::Scanner),
                        "camera" => s.prepare.digitised.capture = Some(oni_engine::prepare::Capture::Camera),
                        "passes" | "shift" => {
                            s.prepare.digitised.capture = Some(oni_engine::prepare::Capture::RgbPasses);
                            s.prepare.digitised.offset = (s.prepare.digitised.offset + usize::from(what == "shift")) % 3;
                            s.read_pass_order(cx);
                        }
                        "on" | "off" => s.prepare.digitised.flat = Some(oni_engine::masks::toggled(&s.flat(), what == "on")),
                        _ => s.take_mask(cx),
                    }
                    s.save_draft(cx);
                });
            }
            Step::PhotoFlat(what) => drop(studio.update(cx, |s, cx| s.photo_flat(&what, cx))),
            Step::ResetRoll => drop(studio.update(cx, |s, cx| {
                let reach = oni_library::roll_membership::reset_reach(&s.reach(), &s.paths);
                s.reset_roll(&reach, cx);
            })),
            Step::JoinRoll => drop(studio.update(cx, |s, cx| s.join_roll(cx))),
            Step::NewRoll => drop(studio.update(cx, |s, cx| s.new_roll_unasked(cx))),
            Step::TrashView => drop(studio.update(cx, |s, cx| s.toggle_trash(cx))),
            Step::Tap(i, held) => drop(studio.update(cx, |s, cx| s.pick(i, 1, held, cx))),
            Step::RestoreAll => drop(studio.update(cx, |s, cx| s.restore_all(cx))),
            Step::SlowDrive(ms) => oni_settings::atomic::SLOW_DRIVE_MS.store(ms, std::sync::atomic::Ordering::Relaxed),
            Step::Compare => drop(studio.update(cx, |s, cx| s.toggle_compare(cx))),
            Step::HistoryColumn => drop(studio.update(cx, |s, cx| s.toggle_history(cx))),
            Step::FocusInfo(which) => {
                let focus = studio.update(cx, |s, cx| s.info_field(&which).map(|f| f.read(cx).focus_handle(cx))).ok().flatten();
                crate::app::menus::stroke("", focus, cx);
            }
            Step::Mouse(from, to) => crate::app::menus::drag(from, to, cx),
            Step::Click(name, at, n, held) => crate::app::menus::click_on(&name, at, n, held, cx),
            Step::DragOn(name, from, to) => crate::app::menus::drag_on(&name, from, to, cx),
            Step::HoldOn(name, from, to) => pointer::held(&name, from, to, cx),
            Step::LetGo => pointer::let_go(cx),
            Step::Hover(name, at) => crate::app::menus::hover_on(&name, at, cx),
            Step::Viewport => drop(studio.update(cx, |s, _| eprintln!("viewport {:?}", s.editor.viewport))),
            Step::Size(w, h) => cx.update(|cx| {
                if let Some(window) = cx.windows().first().copied() {
                    let _ = window.update(cx, |_, window, _| window.resize(gpui::size(gpui::px(w), gpui::px(h))));
                }
            }),
            Step::Nav(name, fold) => drop(studio.update(cx, |s, cx| s.nav_step(&name, fold, cx))),
            Step::ExportSheet => drop(studio.update(cx, |s, cx| s.toggle_export_sheet(cx))),
            Step::Wrapped(0) => drop(studio.update(cx, |s, cx| s.show_wrapped(cx))),
            Step::Wrapped(by) => drop(studio.update(cx, |s, cx| s.wrapped_step(by, cx))),
            Step::WrappedClock(ms) => drop(studio.update(cx, |s, cx| s.wrapped_clock(ms.map(Duration::from_millis), cx))),
            Step::Welcome => drop(studio.update(cx, |s, cx| s.open_welcome(true, cx))),
            Step::Starter => drop(studio.update(cx, |s, cx| s.show_starter(|_, _| {}, cx))),
            Step::Presets => drop(studio.update(cx, |s, cx| s.open_presets_editor(cx))),
            Step::Log => drop(studio.update(cx, |s, cx| s.show_log(cx))),
            Step::PresetName(name) => drop(studio.update(cx, |s, cx| s.type_preset_name(&name, cx))),
            Step::ExportSet(name, value) => drop(studio.update(cx, |s, cx| s.export_setting(&name, &value, cx))),
            Step::Stroke(key, n) => crate::app::menus::strokes(&key, n, cx),
            Step::Type(words) => crate::ds::text_field::type_in(&words, cx),
            Step::Hit(key) => crate::ds::keycap::focus::hit(&key, cx),
            Step::Live(name) => crate::app::menus::live(&name, cx),
            Step::Info(which, text) => drop(studio.update(cx, |s, cx| s.type_info(&which, &text, cx))),
            Step::Slide(id, by, alt) => crate::editor::panel::sliding::slide(&id, by, alt, cx).await,
            Step::ScrollOn(id, along, precise) => crate::editor::panel::sliding::scroll_on(&id, along, precise, cx),
            Step::Scroll(name, by) => scrolled(&name, by, cx),
            Step::Pin => drop(studio.update(cx, |s, cx| s.keep_version(cx))),
            Step::VersionKey(i, add) => drop(studio.update(cx, |s, cx| s.version_chosen(i, add, cx))),
            Step::EditKey(i, add) => drop(studio.update(cx, |s, cx| s.step_key(i, add, cx))),
            Step::FlatApply => drop(studio.update(cx, |s, cx| s.apply_flat(cx))),
            Step::Auto(id) => drop(studio.update(cx, |s, cx| {
                if let Some(a) = oni_params::automations().find(|a| a.id() == id) {
                    s.automate(a, cx);
                }
            })),
            Step::Balance(auto, strategy) => drop(studio.update(cx, |s, cx| s.balance_unasked(&auto, strategy, cx))),
            Step::Split(f) => drop(studio.update(cx, |s, cx| s.lay_split(Some(f), cx))),
            Step::Settings => drop(studio.update(cx, |s, cx| s.toggle_settings(cx))),
            Step::Setting(name, i) => drop(studio.update(cx, |s, cx| s.setting(&name, i, cx))),
            Step::Detect => drop(studio.update(cx, |s, cx| s.detect(cx))),
            Step::RemoveFound => drop(studio.update(cx, |s, cx| s.remove_found(cx))),
            Step::Sense(at) => drop(studio.update(cx, |s, cx| s.sense(at, cx))),
            Step::Keys(keys) => crate::app::menus::press(&keys, &studio, cx),
            Step::Menu(name) => crate::app::menus::choose(&name, &studio, cx),
            Step::Project(verb, arg) => drop(studio.update(cx, |s, cx| s.project_step(&verb, &arg, cx))),
            Step::Dng(verb) => drop(studio.update(cx, |s, cx| s.dng_step(&verb, cx))),
            Step::State(file) => drop(studio.update(cx, |s, cx| s.write_state(&file, cx))),
            Step::Levels(tab, grip, at) => drop(studio.update(cx, |s, cx| s.levels_step(tab, &grip, at, cx))),
            Step::Curve(tab, x, y) => drop(studio.update(cx, |s, cx| s.curve_step(tab, x, y, cx))),
            Step::Saturation(index, y) => drop(studio.update(cx, |s, cx| s.saturation_step(index, y, cx))),
            Step::Mixer(band, field, at) => drop(studio.update(cx, |s, cx| s.mixer_step(band, field, at, cx))),
            Step::Value(id, text) => cx.update(|cx| {
                let Some(w) = cx.windows().first().copied() else { return };
                let _ = w.update(cx, |_, window, cx| studio.update(cx, |s, cx| s.value_step(&id, &text, window, cx)));
            }),
            Step::Kit(verb, arg) => cx.update(|cx| {
                let Some(w) = cx.windows().first().copied() else { return };
                let _ = w.update(cx, |_, window, cx| studio.update(cx, |s, cx| s.kit_step(&verb, &arg, window, cx)));
            }),
            Step::Drop(from, to) => crate::app::menus::drag_between(&from, &to, cx),
            Step::Context(what, arg) => cx.update(|cx| {
                let Some(w) = cx.windows().first().copied() else { return };
                let _ = w.update(cx, |_, window, cx| studio.update(cx, |s, cx| s.context_step(&what, &arg, window, cx)));
            }),
            Step::Folder(path) => drop(studio.update(cx, |s, cx| s.open_folder(std::path::Path::new(&path), cx))),
            Step::Finder(paths) => dropped_in(paths, cx),
            Step::Unlay(i) => drop(studio.update(cx, |s, cx| s.unlay(i, cx))),
            Step::Filter => {
                let _ = studio.update(cx, |s, cx| s.cycle_filter(cx));
            }
            Step::WindowShow(by) => {
                let _ = studio.update(cx, |s, cx| s.show_frame(by, cx));
            }
            Step::Medal(n) => {
                let _ = studio.update(cx, |s, cx| crate::gallery::medals::of_key(&n).map(|m| s.lay_medal(m, cx)));
            }
            Step::History(undo) => {
                let _ = studio.update(cx, |s, cx| s.gallery_step(undo, cx));
            }
            Step::StopExport => {
                let _ = studio.update(cx, |s, _| s.export.running.as_ref().map(|stop| stop.store(true, std::sync::atomic::Ordering::Relaxed)));
            }
            Step::Stocks => {
                cx.update(|cx| {
                    let Some(w) = cx.windows().first().copied() else { return };
                    let _ = w.update(cx, |_, window, cx| studio.update(cx, |s, cx| s.open_prepare_stocks(window, cx)));
                });
            }
            Step::Stock(id) => {
                let _ = studio.update(cx, |s, cx| s.pick_stock(&id, cx));
            }
            Step::Prepare(film) => {
                let _ = studio.update(cx, |s, cx| {
                    s.pick_film(film, cx);
                    s.prepare_pressed(cx);
                });
            }
            Step::Zoom(by) => {
                let _ = studio.update(cx, |s, cx| s.zoom_gallery(by, cx));
            }
            Step::Copy => {
                let _ = studio.update(cx, |s, cx| s.copy_now(&s.remembered_carries(), cx));
            }
            Step::Paste => {
                let _ = studio.update(cx, |s, cx| {
                    s.board_in();
                    s.lay_paste(&s.reach(), cx)
                });
            }
            Step::Fold(name) => {
                let _ = studio.update(cx, |s, cx| {
                    if let Some(block) = oni_params::blocks(s.editor.tab).into_iter().chain(crate::editor::panel::roll::OWN).find(|b| *b == name) {
                        s.fold(block, cx);
                    }
                });
            }
            Step::Brush(by) => {
                let _ = studio.update(cx, |s, cx| s.resize_brush(by, cx));
            }
            Step::Reset => {
                let _ = studio.update(cx, |s, cx| s.reset_targets(cx));
            }
            Step::ResetBlock(name) => {
                let _ = studio.update(cx, |s, cx| {
                    let block = oni_params::all().iter().find(|p| p.tab == s.editor.tab && p.block == name).map(|p| p.block);
                    if let Some(block) = block {
                        s.reset_block(s.editor.tab, block, cx);
                    }
                });
            }
            Step::Choose(label) => {
                let _ = studio.update(cx, |s, cx| {
                    if let Some(c) = crate::editor::tools::crop::choices::Choice::of(&label).filter(|_| s.editor.tab == oni_params::Tab::Crop) {
                        s.choose_crop(c, cx);
                    }
                });
            }
            Step::Arm(id) => drop(studio.update(cx, |s, cx| s.arm_named(&id, cx))),
            Step::Gesture(points) => {
                if let Some(scan) = canvas.read_with(cx, |c, _| c.shown.as_ref().map(|l| l.scan)) {
                    let _ = studio.update(cx, |s, cx| s.gestured(&points, scan, cx));
                }
            }
            Step::Point(x, y) => {
                let _ = studio.update(cx, |s, cx| {
                    let b = crate::ds::geom::get("canvas");
                    s.editor.pointer = b.map(|b| gpui::point(b.origin.x + b.size.width * x, b.origin.y + b.size.height * y));
                    cx.notify();
                });
            }
            Step::Pass => {
                let _ = studio.update(cx, |s, cx| {
                    if crate::editor::film_base::awaited(s.settings()) {
                        s.skip_base(cx);
                    }
                });
            }
            Step::Shot(path) => {
                let (tx, rx) = futures::channel::oneshot::channel();
                shot::take(path, move || {
                    let _ = tx.send(());
                });
                // gpui presents a window others hide only when AppKit displays its layer, which a resize asks for.
                let kept = cx.update(|cx| {
                    let w = cx.windows().first().copied()?;
                    let resized = w.update(cx, |_, window, cx| {
                        let (size, kept) = (window.viewport_size(), pointer::kept(&studio, window, cx));
                        window.resize(gpui::size(size.width, size.height + gpui::px(1.0)));
                        window.resize(size);
                        kept
                    });
                    resized.ok().flatten()
                });
                let _ = studio.update(cx, |_, cx| cx.notify());
                let _ = rx.await;
                drop(kept);
            }
            Step::Close(false) => drop(studio.update(cx, |s, cx| s.close_asks(cx))),
            Step::Close(true) => drop(studio.update(cx, |s, cx| s.close_cancelled(cx))),
            Step::CloseAsked => cx.update(crate::app::quitting::asked),
            Step::Quit => {
                crate::scripting::records::flush();
                cx.update(|cx| cx.quit());
                return;
            }
        }
    }
}

/// A hand moving `id` from `from` to `to` over `notches` steps, one a 120 Hz frame, then the renders it landed: how many,
/// how far apart, and the time from the last step to its picture.
async fn sweep(studio: &WeakEntity<Studio>, canvas: &Entity<CanvasView>, (id, from, to, notches): (&str, f32, f32, u32), cx: &mut AsyncApp) {
    let landings = |cx: &mut AsyncApp| canvas.read_with(cx, |c, _| c.landings.clone());
    let before = landings(cx);
    let (started, mut last) = (Instant::now(), Instant::now());
    for i in 0..=notches {
        let v = from + (to - from) * i as f32 / notches.max(1) as f32;
        crate::scripting::records::rec("tick", u64::from(i));
        let _ = studio.update(cx, |s, cx| s.set(id, v, cx));
        last = Instant::now();
        cx.background_executor().timer(Duration::from_micros(8_333)).await;
    }
    // The renders still in flight land; the sweep is over once none has landed for half a second.
    let mut seen = before.len();
    loop {
        cx.background_executor().timer(Duration::from_millis(500)).await;
        let now = landings(cx);
        if now.len() == seen {
            break;
        }
        seen = now.len();
    }
    let all = landings(cx);
    let landed: Vec<Instant> = all[before.len()..].to_vec();
    let gaps: Vec<f64> = landed.windows(2).map(|w| (w[1] - w[0]).as_secs_f64() * 1000.0).collect();
    let mean = gaps.iter().sum::<f64>() / gaps.len().max(1) as f64;
    let worst = gaps.iter().copied().fold(0.0, f64::max);
    let tail = landed.last().map_or(f64::NAN, |l| l.saturating_duration_since(last).as_secs_f64() * 1000.0);
    eprintln!(
        "sweep {id}: {} steps in {:.0} ms, {} renders landed, {mean:.1} ms apart (worst {worst:.1}), the last {tail:.1} ms after the last step",
        notches + 1,
        (last - started).as_secs_f64() * 1000.0,
        landed.len()
    );
}
