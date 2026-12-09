//! A run scripted by `ONI_STUDIO_STEPS`, for checks and benches: steps split by `;`, run once the window is open.
//! `wait <ms>`, `edit`, `back`, `hundred`, `walk <n>`, `set <parameter> <value>`,
//! `sweep <parameter> <from> <to> <notches>`, `select <i>…`, `export <file or folder>` (the photo shown or the
//! selection, no panel), `tab <name>`, `frame <handle 0-8> <dx> <dy>` (the armed frame's handle dragged that many
//! points), `choose <label>`, `arm <mode>`, `press <x> <y>` and `stroke <x0> <y0> <x1> <y1>` (gestures on the photo, in
//! fractions of the frame shown, while a mode is armed), `pass` (the awaited mode's pass key), `reset`,
//! `reset-block <block>`, `brush <px>`, `fold <block>`, `copy`, `paste`, `zoom <±1>`, `point <x> <y>` (the pointer on
//! the canvas, in fractions of it), `stocks`, `stock <key>`, `stop-export`, `medal <0-3>`,
//! `window-drag <handle 0-8> <dx> <dy>` and `window-show <±n>` (Prepare's window step), `undo`, `redo` (the gallery's),
//! `filter` (⌃L), `unlay <i>` (the armed mode's entry taken away), `photo-flat <on|off|take|path>` (the open photo's
//! flat-field), `reset-roll` (unasked), `join-roll`, `keys <stroke>`, `folder <path>`, `detect`, `remove-found`,
//! `sensitivity <0-1>` (Auto De-dust), `flat <scanner|camera|passes|shift|on|off|take>` (Prepare's Digitised with and
//! Flat-field), `preset-save`, `preset <i>`, `preset-hover <i or none>`, `prepare <negative|positive|bw|digital>`,
//! `shot <png>`, `quit`. `ONI_STUDIO_SHOT` alone stands for `wait 800; shot <png>`, `ONI_STUDIO_QUIT=1` adding `quit`.

use crate::canvas::CanvasView;
use crate::shot;
use crate::studio::Studio;
use gpui::{AsyncApp, Entity, WeakEntity};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub enum Step {
    Wait(u64),
    Edit,
    Back,
    Hundred,
    Walk(isize),
    Set(String, f32),
    Sweep(String, f32, f32, u32),
    Export(PathBuf),
    Select(Vec<usize>),
    Tab(oni_params::Tab),
    Frame(i32, f32, f32),
    Choose(String),
    Reset,
    ResetBlock(String),
    Brush(f64),
    Fold(String),
    Copy,
    Paste,
    Zoom(i32),
    Prepare(oni_settings::ConversionMode),
    Stock(String),
    Stocks,
    StopExport,
    Medal(String),
    WindowDrag(i32, f32, f32),
    WindowShow(isize),
    Filter,
    Unlay(usize),
    ResetRoll,
    JoinRoll,
    Keys(String),
    Folder(String),
    PhotoFlat(String),
    Detect,
    RemoveFound,
    Sense(f32),
    Flat(String),
    Preset(Option<usize>, bool),
    History(bool),
    Arm(String),
    Gesture(Vec<(f64, f64)>),
    Point(f32, f32),
    Pass,
    Shot(PathBuf),
    Quit,
}

/// The steps the environment asks for; a step it cannot read is said and left out.
pub fn asked() -> Vec<Step> {
    let mut steps: Vec<Step> = std::env::var("ONI_STUDIO_STEPS").unwrap_or_default().split(';').filter_map(read).collect();
    if let Some(path) = std::env::var_os("ONI_STUDIO_SHOT") {
        steps.extend([Step::Wait(800), Step::Shot(path.into())]);
    }
    if std::env::var("ONI_STUDIO_QUIT").is_ok_and(|v| v == "1") {
        steps.push(Step::Quit);
    }
    steps
}

fn read(text: &str) -> Option<Step> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok());
    let step = match words.as_slice() {
        [] => return None,
        ["wait", ms] => ms.parse().ok().map(Step::Wait),
        ["edit"] => Some(Step::Edit),
        ["back"] => Some(Step::Back),
        ["hundred"] => Some(Step::Hundred),
        ["walk", n] => n.parse().ok().map(Step::Walk),
        ["set", id, _] => number(2).map(|v| Step::Set(id.to_string(), v)),
        ["sweep", id, _, _, n] => number(2).zip(number(3)).zip(n.parse().ok()).map(|((a, b), n)| Step::Sweep(id.to_string(), a, b, n)),
        ["export", to] => Some(Step::Export(PathBuf::from(to))),
        ["select", ..] => Some(Step::Select(words[1..].iter().filter_map(|w| w.parse().ok()).collect())),
        ["tab", name] => oni_params::Tab::ALL.into_iter().find(|t| t.name().eq_ignore_ascii_case(name)).map(Step::Tab),
        ["frame", h, _, _] => h.parse().ok().zip(number(2).zip(number(3))).map(|(h, (dx, dy))| Step::Frame(h, dx, dy)),
        ["choose", ..] => Some(Step::Choose(words[1..].join(" "))),
        ["reset"] => Some(Step::Reset),
        ["brush", by] => by.parse().ok().map(Step::Brush),
        ["fold", ..] => Some(Step::Fold(words[1..].join(" "))),
        ["copy"] => Some(Step::Copy),
        ["paste"] => Some(Step::Paste),
        ["zoom", by] => by.parse().ok().map(Step::Zoom),
        ["stock", id] => Some(Step::Stock(id.to_string())),
        ["stocks"] => Some(Step::Stocks),
        ["stop-export"] => Some(Step::StopExport),
        ["medal", n] => Some(Step::Medal(n.to_string())),
        ["window-drag", h, _, _] => h.parse().ok().zip(number(2).zip(number(3))).map(|(h, (dx, dy))| Step::WindowDrag(h, dx, dy)),
        ["window-show", n] => n.parse().ok().map(Step::WindowShow),
        ["filter"] => Some(Step::Filter),
        ["unlay", i] => i.parse().ok().map(Step::Unlay),
        ["detect"] => Some(Step::Detect),
        ["reset-roll"] => Some(Step::ResetRoll),
        ["join-roll"] => Some(Step::JoinRoll),
        ["keys", keys] => Some(Step::Keys(keys.to_string())),
        ["folder", path] => Some(Step::Folder(path.to_string())),
        ["remove-found"] => Some(Step::RemoveFound),
        ["sensitivity", at] => at.parse().ok().map(Step::Sense),
        ["flat", what] => Some(Step::Flat(what.to_string())),
        ["photo-flat", ..] => Some(Step::PhotoFlat(words[1..].join(" "))),
        ["preset-save"] => Some(Step::Preset(None, true)),
        ["preset", n] => n.parse().ok().map(|n| Step::Preset(Some(n), true)),
        ["preset-hover", n] => Some(Step::Preset(n.parse().ok(), false)),
        ["undo"] => Some(Step::History(true)),
        ["redo"] => Some(Step::History(false)),
        ["prepare", film] => {
            use oni_settings::ConversionMode::*;
            [("negative", Negative), ("positive", Positive), ("bw", Monochrome), ("digital", Digital)].into_iter().find(|(n, _)| n == film).map(|(_, f)| Step::Prepare(f))
        }
        ["reset-block", ..] => Some(Step::ResetBlock(words[1..].join(" "))),
        ["arm", id] => Some(Step::Arm(id.to_string())),
        ["point", _, _] => number(1).zip(number(2)).map(|(x, y)| Step::Point(x, y)),
        ["press", _, _] => number(1).zip(number(2)).map(|(x, y)| Step::Gesture(vec![(f64::from(x), f64::from(y))])),
        ["stroke", _, _, _, _] => number(1).zip(number(2)).zip(number(3).zip(number(4))).map(|((x0, y0), (x1, y1))| {
            let at = |t: f32| (f64::from(x0 + (x1 - x0) * t), f64::from(y0 + (y1 - y0) * t));
            Step::Gesture((0..=40).map(|i| at(i as f32 / 40.0)).collect())
        }),
        ["pass"] => Some(Step::Pass),
        ["shot", path] => Some(Step::Shot(PathBuf::from(path))),
        ["quit"] => Some(Step::Quit),
        _ => None,
    };
    if step.is_none() {
        eprintln!("steps: “{}” is not a step", text.trim());
    }
    step
}

/// The steps run in turn on the window's studio and canvas.
pub async fn run(steps: Vec<Step>, studio: WeakEntity<Studio>, canvas: Entity<CanvasView>, cx: &mut AsyncApp) {
    let pause = |ms: u64, cx: &mut AsyncApp| cx.background_executor().timer(Duration::from_millis(ms));
    for step in steps {
        match step {
            Step::Wait(ms) => pause(ms, cx).await,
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
                let _ = studio.update(cx, |s, cx| {
                    s.selected = picked.iter().copied().filter(|&i| i < s.paths.len()).collect();
                    s.index = s.selected.first().copied().unwrap_or(s.index);
                    s.selected.insert(s.index);
                    cx.notify();
                });
            }
            Step::Tab(tab) => {
                let _ = studio.update(cx, |s, cx| s.tab_to(tab, cx));
            }
            Step::Frame(h, dx, dy) => {
                let _ = studio.update(cx, |s, cx| {
                    let Some(at) = oni_settings::geometry::handles::Handle::from_index(h).and_then(|h| s.handle_point(h, cx)) else { return };
                    if s.grab_frame(at, cx) {
                        for k in 1..=10 {
                            let t = k as f32 / 10.0;
                            s.drag_frame(gpui::point(at.x + gpui::px(dx * t), at.y + gpui::px(dy * t)), cx);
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
                    s.release_window();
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
                let _ = studio.update(cx, |s, cx| match what.as_str() {
                    "scanner" => s.prepare.digitised.capture = Some(oni_app::app::prepare::Capture::Scanner),
                    "camera" => s.prepare.digitised.capture = Some(oni_app::app::prepare::Capture::Camera),
                    "passes" | "shift" => {
                        s.prepare.digitised.capture = Some(oni_app::app::prepare::Capture::RgbPasses);
                        s.prepare.digitised.offset = (s.prepare.digitised.offset + usize::from(what == "shift")) % 3;
                        s.read_pass_order(cx);
                    }
                    "on" | "off" => s.prepare.digitised.flat = Some(oni_app::app::roll_tab::toggled(&s.flat(), what == "on")),
                    _ => s.take_mask(cx),
                });
            }
            Step::PhotoFlat(what) => drop(studio.update(cx, |s, cx| s.photo_flat(&what, cx))),
            Step::ResetRoll => drop(studio.update(cx, |s, cx| {
                let reach = oni_library::roll_membership::reset_reach(&s.targets(), &s.paths);
                s.reset_roll(&reach, cx);
            })),
            Step::JoinRoll => drop(studio.update(cx, |s, cx| s.join_roll(cx))),
            Step::Detect => {
                let _ = studio.update(cx, |s, cx| {
                    if let Some(m) = oni_params::mode::all().iter().copied().find(|m| m.finder().is_some()) {
                        s.detect(m, cx);
                    }
                });
            }
            Step::RemoveFound => drop(studio.update(cx, |s, cx| s.remove_found(cx))),
            Step::Sense(at) => drop(studio.update(cx, |s, cx| s.sense(at, cx))),
            Step::Keys(keys) => crate::menus::press(&keys, &studio, cx),
            Step::Folder(path) => drop(studio.update(cx, |s, cx| s.open_folder(std::path::Path::new(&path), cx))),
            Step::Unlay(i) => {
                let _ = studio.update(cx, |s, cx| {
                    if let Some(m) = s.armed_mode() {
                        s.unlay(m, i, cx);
                    }
                });
            }
            Step::Filter => {
                let _ = studio.update(cx, |s, cx| s.cycle_filter(cx));
            }
            Step::WindowShow(by) => {
                let _ = studio.update(cx, |s, cx| s.show_frame(by, cx));
            }
            Step::Medal(n) => {
                let _ = studio.update(cx, |s, cx| crate::medals::of_key(&n).map(|m| s.lay_medal(m, cx)));
            }
            Step::History(undo) => {
                let _ = studio.update(cx, |s, cx| s.gallery_step(undo, cx));
            }
            Step::StopExport => {
                let _ = studio.update(cx, |s, _| s.exporting.as_ref().map(|stop| stop.store(true, std::sync::atomic::Ordering::Relaxed)));
            }
            Step::Stocks => {
                let _ = studio.update(cx, |s, cx| {
                    s.listing = Some(crate::preparing::STOCKS);
                    cx.notify();
                });
            }
            Step::Stock(id) => {
                let _ = studio.update(cx, |s, cx| s.pick_stock(&id, cx));
            }
            Step::Prepare(film) => {
                let _ = studio.update(cx, |s, cx| {
                    s.pick_film(film, cx);
                    s.prepare_roll(cx);
                });
            }
            Step::Zoom(by) => {
                let _ = studio.update(cx, |s, cx| s.zoom_gallery(by, cx));
            }
            Step::Copy => {
                let _ = studio.update(cx, |s, _| s.copy_settings());
            }
            Step::Paste => {
                let _ = studio.update(cx, |s, cx| s.lay_paste(&s.targets(), cx));
            }
            Step::Fold(name) => {
                let _ = studio.update(cx, |s, cx| {
                    if let Some(block) = oni_params::blocks(s.tab).into_iter().find(|b| *b == name) {
                        s.fold(block, cx);
                    }
                });
            }
            Step::Brush(by) => {
                let _ = studio.update(cx, |s, cx| s.resize_brush(by, cx));
            }
            Step::Reset => {
                let _ = studio.update(cx, |s, cx| s.reset_photo(cx));
            }
            Step::ResetBlock(name) => {
                let _ = studio.update(cx, |s, cx| {
                    let block = oni_params::all().iter().find(|p| p.tab == s.tab && p.block == name).map(|p| p.block);
                    if let Some(block) = block {
                        s.reset_block(s.tab, block, cx);
                    }
                });
            }
            Step::Choose(label) => {
                let _ = studio.update(cx, |s, cx| {
                    let Some(m) = s.armed_mode() else { return };
                    if m.choices(s.settings()).concat().iter().any(|c| c.label == label) {
                        s.choose_on_frame(m, &label, cx);
                    }
                });
            }
            Step::Arm(id) => {
                let _ = studio.update(cx, |s, cx| {
                    if let Some(m) = oni_params::mode::get(&id).filter(|_| s.armed != Some(id.as_str())) {
                        s.arm(m, cx);
                    }
                });
            }
            Step::Gesture(points) => {
                if let Some(scan) = canvas.read_with(cx, |c, _| c.shown.as_ref().map(|l| l.scan)) {
                    let _ = studio.update(cx, |s, cx| s.gestured(&points, scan, cx));
                }
            }
            Step::Point(x, y) => {
                let _ = studio.update(cx, |s, cx| {
                    let b = crate::geom::get("canvas");
                    s.pointer = b.map(|b| gpui::point(b.origin.x + b.size.width * x, b.origin.y + b.size.height * y));
                    cx.notify();
                });
            }
            Step::Pass => {
                let _ = studio.update(cx, |s, cx| {
                    if let Some(m) = oni_params::mode::all().iter().copied().find(|m| m.awaited(s.settings())) {
                        s.pass(m, cx);
                    }
                });
            }
            Step::Shot(path) => {
                let (tx, rx) = futures::channel::oneshot::channel();
                shot::take(path, move || {
                    let _ = tx.send(());
                });
                let _ = studio.update(cx, |_, cx| cx.notify());
                let _ = rx.await;
            }
            Step::Quit => {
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
