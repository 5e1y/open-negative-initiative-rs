//! The script's steps. Points are the window's logical points; fractions `fx fy` are of the image the canvas shows, or of
//! the scan in Prepare's window, y down. `until` waits on a state of the app; `shot` writes the window as it stands.

use super::super::*;
use super::Outcome;
use slint::LogicalPosition;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use std::path::Path;

pub(in crate::bench) struct Step<'a> {
    pub ctl: &'a Rc<Ctl>,
    pub w: &'a crate::MainWindow,
    pub words: &'a [String],
    pub waited: Duration,
    pub folder: &'a Path,
    pub said: &'a Rc<RefCell<Vec<String>>>,
}

impl Step<'_> {
    fn word(&self, i: usize) -> Option<&str> {
        self.words.get(i).map(String::as_str)
    }

    fn number(&self, i: usize) -> Option<f32> {
        self.word(i)?.parse().ok()
    }

    fn int(&self, i: usize) -> Option<i32> {
        self.word(i)?.parse().ok()
    }

    fn has(&self, word: &str) -> bool {
        self.words.iter().any(|w| w == word)
    }

    fn at(&self, i: usize) -> Option<LogicalPosition> {
        Some(LogicalPosition::new(self.number(i)?, self.number(i + 1)?))
    }

    fn say(&self, text: String) {
        self.said.borrow_mut().push(format!("            {text}"));
    }
}

pub(in crate::bench) fn play(s: &Step) -> Outcome {
    let Some(name) = s.word(0) else { return Outcome::Done };
    match name {
        "wait" => match s.number(1) {
            Some(ms) if s.waited.as_secs_f32() * 1000.0 >= ms => Outcome::Done,
            Some(_) => Outcome::Wait,
            None => Outcome::Failed("no time".into()),
        },
        "until" => match s.word(1).and_then(|c| holds(s, c)) {
            Some(true) => Outcome::Done,
            Some(false) => Outcome::Wait,
            None => Outcome::Failed("no such state".into()),
        },
        "shot" => shot(s),
        _ => match act_on(s, name) {
            Some(()) => Outcome::Done,
            None => Outcome::Failed("no such step, or its words wrong".into()),
        },
    }
}

/// Whether the app stands in the state named; none for a name no state has.
fn holds(s: &Step, state: &str) -> Option<bool> {
    let app = s.w.global::<crate::App>();
    let p = s.w.global::<crate::Preparing>();
    let presets = s.w.global::<crate::Presets>();
    let window = i32::try_from(crate::app::prepare::Step::Window.index()).unwrap_or_default();
    let landed = healed(s.ctl);
    let st = s.ctl.state.borrow();
    let drawn = st.renders() >= 1 && st.placed().is_some();
    Some(match state {
        "read" => st.read_done(),
        "gallery" => app.get_gallery(),
        "editor" => !app.get_gallery() && drawn,
        "rest" => st.load_bar().is_none(),
        "landed" => drawn && landed && st.load_bar().is_none() && st.rendered() >= st.store().revision(),
        "full" => st.full_built(),
        "whole" => st.placed().is_some_and(|p| p.whole),
        "staged" => p.get_staged() && st.prepare.read_whole(),
        "window-step" => p.get_shown() && p.get_step() == window && !p.get_measuring(),
        "idle" => p.get_shown() && !p.get_measuring() && p.get_action_enabled(),
        "prepared" => !p.get_shown() && !app.get_gallery(),
        "base-awaited" => s.w.global::<crate::PanelState>().get_base_awaited(),
        "sheet" => presets.get_form_shown(),
        "deck" => presets.get_first_x() > 0.0,
        "told" => s.w.global::<crate::Told>().get_shown(),
        _ => return None,
    })
}

/// The window as it stands, nearly lossless: the captures are cropped and compressed once, afterwards.
fn shot(s: &Step) -> Outcome {
    let Some(name) = s.word(1) else { return Outcome::Failed("no name".into()) };
    let Ok(snap) = s.w.window().take_snapshot() else { return Outcome::Failed("no snapshot".into()) };
    let (Ok(w), Ok(h)) = (u16::try_from(snap.width()), u16::try_from(snap.height())) else { return Outcome::Failed("too large".into()) };
    let mut data = Vec::new();
    if jpeg_encoder::Encoder::new(&mut data, 98).encode(snap.as_bytes(), w, h, jpeg_encoder::ColorType::Rgba).is_err() {
        return Outcome::Failed("not encoded".into());
    }
    match std::fs::write(s.folder.join(format!("{name}.jpg")), data) {
        Ok(()) => {
            s.say(format!("shot {name}: {w} × {h}"));
            Outcome::Done
        }
        Err(e) => Outcome::Failed(e.to_string()),
    }
}

fn act_on(s: &Step, name: &str) -> Option<()> {
    let (ctl, w) = (s.ctl, s.w);
    let panel = w.global::<crate::PanelState>();
    let (lib, p, c) = (w.global::<crate::Library>(), w.global::<crate::Preparing>(), w.global::<crate::Canvas>());
    let presets = w.global::<crate::Presets>();
    match name {
        "size" => w.window().set_size(slint::LogicalSize::new(s.number(1)?, s.number(2)?)),
        "place" => w.window().set_position(s.at(1)?),
        "act" => ctl.act(act(s.word(1)?)?),
        "tab" => {
            let tab = tab(s.word(1)?)?;
            panel.set_tab(tab);
            panel.invoke_tab_picked(tab);
        }
        "tile" => lib.invoke_tile_clicked(nth_tile(w, s.int(1)?)?, s.has("extend"), s.has("toggle")),
        "open" => lib.invoke_tile_opened(nth_tile(w, s.int(1)?)?),
        "row" | "unfold" => {
            let title = s.word(1)?;
            let row = lib.get_rows().iter().find(|r| r.title.as_str() == title)?;
            if name == "row" { lib.invoke_row_clicked(row.index, false, false) } else { lib.invoke_row_folded(row.index) }
        }
        "trash" => lib.invoke_trash_row_clicked(s.int(1).unwrap_or(0)),
        // The navigator's rows by their English title, as the language shown spells it.
        "nav" | "nav-fold" | "star" => {
            let nav = w.global::<crate::Navigator>();
            let title = s.word(1)?;
            let shown = oni_i18n::translated(oni_i18n::current(), title, None).unwrap_or(title);
            let i = i32::try_from(nav.get_rows().iter().position(|r| r.title.as_str() == shown)?).ok()?;
            match name {
                "nav" => nav.invoke_row_clicked(i),
                "nav-fold" => nav.invoke_row_folded(i),
                _ => nav.invoke_star_clicked(i),
            }
        }
        "filter" => lib.invoke_filter_picked(s.int(1)?),
        "film" => p.invoke_film_picked(s.int(1)?),
        "capture" => {
            p.set_capture(s.int(1)?);
            p.invoke_capture_picked(s.int(1)?);
        }
        "stock" => {
            let key = s.word(1)?;
            let i = oni_settings::film::stocks().iter().position(|k| k.id == key)?;
            lib.invoke_select_roll_type();
            w.global::<crate::Stocks>().invoke_chosen(i32::try_from(i).ok()?);
        }
        "prepare-roll" => p.invoke_prepare_roll(),
        "advance" => p.invoke_advance(),
        "step" => p.invoke_step_picked(s.int(1)?),
        "measure-window" => measuring_window(s)?,
        "base-arm" => panel.invoke_base_arm_toggled(),
        "base-skip" => panel.invoke_base_skipped(),
        "base-hover" => c.invoke_base_hover(c.get_image_x() + c.get_image_width() * s.number(1)?, c.get_image_y() + c.get_image_height() * s.number(2)?, true),
        "base-pick" => c.invoke_base_picked(c.get_image_x() + c.get_image_width() * s.number(1)?, c.get_image_y() + c.get_image_height() * s.number(2)?),
        "set" => ctl.set(field(s.word(1)?)?, s.number(2)?),
        "notch" => w.global::<Store>().invoke_step(field(s.word(1)?)?.index(), s.int(2)?),
        "fold" => {
            let title = s.word(1)?;
            let shown = oni_i18n::translated(oni_i18n::current(), title, None).unwrap_or(title);
            panel.invoke_fold_changed(shown.into(), s.word(2)? == "folded");
            // Each block reads its fold again, as it does once the stored folds are first read.
            panel.set_folds_read(false);
            panel.set_folds_read(true);
        }
        "editor" => editor(w, s.word(1)?, s.word(2)? == "folded")?,
        "ratio" => w.global::<crate::Framing>().invoke_ratio_picked(s.int(1)?),
        // The crop frame's handle `h` drawn by `dx dy` points, as a hand drags it.
        "crop" => {
            let h = s.int(1)?;
            c.invoke_frame_grabbed(false, h);
            c.invoke_frame_dragged(false, h, s.number(2)?, s.number(3)?);
            c.invoke_frame_released(false);
        }
        "click" => click(w, s.at(1)?),
        "move" => w.window().dispatch_event(WindowEvent::PointerMoved { position: s.at(1)? }),
        "exit" => w.window().dispatch_event(WindowEvent::PointerExited),
        "scroll" => w.window().dispatch_event(WindowEvent::PointerScrolled { position: s.at(1)?, delta_x: 0.0, delta_y: s.number(3)? }),
        "key" => key(w, s.word(1)?),
        "zoom-full" => zoom_full(s)?,
        // The deck's tab under the "+" card's column, whose top the closed deck's first card stands on.
        "deck" => {
            let ds = w.global::<crate::DS>();
            click(w, LogicalPosition::new(presets.get_first_x() - ds.get_space_sm() - 36.0, presets.get_first_y() + ds.get_space_md() / 2.0));
        }
        "card" => {
            let at = LogicalPosition::new(presets.get_first_x() + s.number(1)?, presets.get_first_y() + s.number(2)?);
            w.window().dispatch_event(WindowEvent::PointerMoved { position: at });
        }
        "preset" => {
            ctl.act(crate::Act::SavePreset);
            presets.invoke_form_named(s.word(1)?.into());
            presets.invoke_form_tinted(s.int(2).unwrap_or(0));
            presets.invoke_save_confirmed();
        }
        "name" => presets.invoke_form_named(s.word(1)?.into()),
        "sheet-cancel" => presets.invoke_save_cancelled(),
        "confirm" => w.global::<crate::Confirm>().invoke_answered(s.word(1)? == "yes"),
        "told-close" => w.global::<crate::Told>().invoke_closed(),
        "probe" => probe(s),
        "log" => s.say(s.words[1..].join(" ")),
        _ => return None,
    }
    Some(())
}

fn act(name: &str) -> Option<crate::Act> {
    use crate::Act as A;
    Some(match name {
        "compare" => A::Compare,
        "copy" => A::Copy,
        "paste" => A::Paste,
        "correction" => A::Correction,
        "export" => A::Export,
        "fit" => A::Fit,
        "framing" => A::Framing,
        "larger" => A::Larger,
        "smaller" => A::Smaller,
        "leave-roll" => A::LeaveRoll,
        "toggle-mode" => A::ToggleMode,
        "medal-gold" => A::MedalGold,
        "medal-silver" => A::MedalSilver,
        "medal-bronze" => A::MedalBronze,
        "medal-none" => A::MedalNone,
        "prepare-roll" => A::PrepareRoll,
        "remove" => A::Remove,
        "restore" => A::Restore,
        "reset" => A::Reset,
        "save-preset" => A::SavePreset,
        "edit-presets" => A::EditPresets,
        "settings" => A::Settings,
        "close-settings" => A::CloseSettings,
        "undo" => A::Undo,
        "select-all" => A::SelectAll,
        "full-decode" => A::FullDecode,
        "cycle-filter" => A::CycleFilter,
        "hide-library" => A::HideLibrary,
        "show-presets" => A::ShowPresets,
        "rotate" => A::Rotate,
        _ => return None,
    })
}

fn tab(name: &str) -> Option<crate::PanelTab> {
    use crate::PanelTab as T;
    Some(match name {
        "colour" => T::Color,
        "roll" => T::Roll,
        "crop" => T::Crop,
        "details" => T::Details,
        "dedust" => T::Dedust,
        _ => return None,
    })
}

fn field(name: &str) -> Option<Field> {
    Field::ALL.into_iter().find(|f| f.slint_name() == name)
}

/// The gallery's photo at `n` in its order, by the index its tile carries.
fn nth_tile(w: &crate::MainWindow, n: i32) -> Option<i32> {
    let mut tiles: Vec<i32> = crate::app::tiles(w).into_iter().map(|t| t.index).collect();
    tiles.sort_unstable();
    tiles.get(usize::try_from(n).ok()?).copied()
}

fn editor(w: &crate::MainWindow, name: &str, folded: bool) -> Option<()> {
    let e = w.global::<crate::Editors>();
    match name {
        "curves" => e.set_curves_folded(folded),
        "mixer" => e.set_spectrogram_folded(folded),
        "saturation" => e.set_saturation_folded(folded),
        "levels" => e.set_levels_folded(folded),
        _ => return None,
    }
    Some(())
}

fn click(w: &crate::MainWindow, at: LogicalPosition) {
    w.window().dispatch_event(WindowEvent::PointerMoved { position: at });
    w.window().dispatch_event(WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
    w.window().dispatch_event(WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
}

fn key(w: &crate::MainWindow, name: &str) {
    let text: slint::SharedString = match name {
        "Escape" => Key::Escape.into(),
        "Return" => Key::Return.into(),
        "Right" => Key::RightArrow.into(),
        "Left" => Key::LeftArrow.into(),
        "Up" => Key::UpArrow.into(),
        "Down" => Key::DownArrow.into(),
        other => other.into(),
    };
    w.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    w.window().dispatch_event(WindowEvent::KeyReleased { text });
}

/// Prepare's measuring window laid on `fx fy fw fh` of the scan: spread over the whole scan by its corners, then each
/// corner drawn in, as a hand drags them; the card's box gives the points a fraction spans.
fn measuring_window(s: &Step) -> Option<()> {
    let p = s.w.global::<crate::Preparing>();
    let boxes = p.get_card_boxes();
    let (bw, bh) = (boxes.row_data(2)?, boxes.row_data(3)?);
    let (fx, fy, fw, fh) = (s.number(1)?, s.number(2)?, s.number(3)?, s.number(4)?);
    let drag = |handle: i32, dx: f32, dy: f32| {
        p.invoke_window_grabbed(handle);
        p.invoke_window_dragged(handle, dx, dy);
        p.invoke_window_released();
    };
    drag(1, -10.0 * bw, -10.0 * bh);
    drag(4, 10.0 * bw, 10.0 * bh);
    drag(1, fx * bw, fy * bh);
    drag(4, -(1.0 - fx - fw) * bw, -(1.0 - fy - fh) * bh);
    s.say(format!("measuring window over a card box of {bw:.0} × {bh:.0} points"));
    Some(())
}

/// The canvas pinched to full size about `fx fy` of the picture: an image pixel on each of the screen's.
fn zoom_full(s: &Step) -> Option<()> {
    let placed = s.ctl.state.borrow().placed()?;
    let c = s.w.global::<crate::Canvas>();
    let b = f64::from(s.w.window().scale_factor());
    let (fx, fy) = (f64::from(s.number(1)?), f64::from(s.number(2)?));
    let (x, y) = ((placed.x + placed.width * fx) / b, (placed.y + placed.height * fy) / b);
    c.invoke_pinch_started();
    c.invoke_pinched(1.0 / (placed.width / placed.full.0) as f32, x as f32, y as f32);
    Some(())
}

/// Where the parts a script aims at stand, for the next script's points.
fn probe(s: &Step) {
    let (w, c) = (s.w, s.w.global::<crate::Canvas>());
    let (presets, lib, p) = (w.global::<crate::Presets>(), w.global::<crate::Library>(), w.global::<crate::Preparing>());
    let size = w.window().size().to_logical(w.window().scale_factor());
    s.say(format!("window {:.0} × {:.0} at {}x", size.width, size.height, w.window().scale_factor()));
    s.say(format!("canvas {:.0} × {:.0}", c.get_width(), c.get_height()));
    s.say(format!("picture {:.0},{:.0} {:.0} × {:.0}", c.get_picture_x(), c.get_picture_y(), c.get_picture_width(), c.get_picture_height()));
    s.say(format!("image {:.0},{:.0} {:.0} × {:.0}", c.get_image_x(), c.get_image_y(), c.get_image_width(), c.get_image_height()));
    s.say(format!("deck's first card {:.0},{:.0}", presets.get_first_x(), presets.get_first_y()));
    s.say(format!("grid {:.0},{:.0} {:.0} × {:.0}", lib.get_grid_x(), lib.get_grid_y(), lib.get_grid_width(), lib.get_grid_height()));
    let boxes: Vec<String> = p.get_card_boxes().iter().map(|b| format!("{b:.0}")).collect();
    s.say(format!("prepare card {:.0} × {:.0}, boxes {}", p.get_card_width(), p.get_card_height(), boxes.join(" ")));
    s.say(format!("prepare footer {:.0},{:.0} {:.0} × {:.0}", p.get_footer_x(), p.get_footer_y(), p.get_footer_width(), p.get_footer_height()));
    let tiles: Vec<String> = crate::app::tiles(w).iter().map(|t| format!("{}@{:.0},{:.0}", t.index, t.x, t.y)).collect();
    s.say(format!("tiles {}", tiles.join(" ")));
    let rows: Vec<String> = lib.get_rows().iter().map(|r| format!("{}:{}", r.index, r.title)).collect();
    s.say(format!("rows {}", rows.join(" | ")));
    let folders: Vec<String> = w.global::<crate::Navigator>().get_rows().iter().map(|r| format!("{}:{}", r.kind, r.title)).collect();
    s.say(format!("navigator {}", folders.join(" | ")));
    let panel = w.global::<crate::PanelState>();
    s.say(format!("paper {}, base awaited {}, armed {}", panel.get_paper_title(), panel.get_base_awaited(), panel.get_base_armed()));
}
