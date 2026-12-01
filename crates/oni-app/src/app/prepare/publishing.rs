//! What the surface shows, from the roll's state.

use super::*;

impl Ctl {
    // MARK: - Publishing

    /// The roll's sidecars written so far on the Prepare's status line, at the load counter's pace.
    pub(in crate::app) fn publish_writing(&self) {
        let Some(status) = writing_status(&self.state.borrow()) else { return };
        if let Some(w) = self.window() {
            w.global::<Preparing>().set_status(status.into());
        }
    }

    /// Every value the roll's panel, card and step keys show, read before any is set.
    pub(in crate::app) fn publish_prepare(&self) {
        let Some(w) = self.window() else { return };
        let p = w.global::<Preparing>();
        let (shown, loaded) = {
            let r = &self.state.borrow().prepare;
            (r.shown, r.loaded())
        };
        p.set_shown(shown);
        p.set_staged(loaded && !shown);
        if !loaded {
            p.set_measuring(false);
            self.keep_tutorial(None);
            return;
        }
        let mut s = self.state.borrow_mut();
        Self::ask_thumbnails(&mut s);
        let radius = base_radius(&s);
        let masks = s.masks.clone();
        let (taking, picked, loading) = (s.masking.setting, s.prepare.flat_pick.is_some() && s.prepare.offers_flat(), s.prepare.loading_mask);
        let settled = s.prepare.frames.iter().filter(|f| s.thumbs.contains(&f.fingerprint) || s.failed.contains(&f.fingerprint)).count();
        let frames = s.prepare.frames.clone();
        let mut pictures = Vec::with_capacity(frames.len());
        let mut sources = Vec::with_capacity(frames.len());
        for f in &frames {
            let (picture, source) = match (s.prepare.tiles.get(&f.path).cloned(), s.thumbs.get(&f.fingerprint)) {
                (Some(t), _) => (t, 2),
                (None, Some(t)) => (t, 1),
                (None, None) => (Image::default(), 0),
            };
            pictures.push(picture);
            sources.push((f.path.clone(), source));
        }
        let fresh = std::mem::take(&mut s.prepare.fresh_tiles);
        let laid = std::mem::replace(&mut s.prepare.laid_cells, sources.clone());
        let (shown_path, card) = card::card_picture(&s);
        let r = &s.prepare;
        let (_, apart) = apart(&frames);
        let ticked = r.ticked();
        let measuring = r.progress;
        let m = measured(&frames);
        let last = m.len().saturating_sub(1);
        let step = r.step;
        let status = match (r.laying, measuring) {
            _ if r.writing => writing_status(&s).unwrap_or_default(),
            (Some((done, total)), _) => tr!("Automatic modes · {done} of {total}", done = done, total = total),
            (None, Some((done, total))) => tr!("Measuring the roll · {done} of {total}", done = done, total = total),
            (None, None) if settled < frames.len() => tr!("Loading the roll's thumbnails · {settled} of {total}", settled = settled, total = frames.len()),
            (None, None) => String::new(),
        };
        let cells: Vec<RollCell> = frames
            .iter()
            .zip(pictures)
            .map(|(f, picture)| RollCell {
                picture,
                marked: match step {
                    Step::Film => r.flat_pick.as_deref() == Some(f.path.as_str()),
                    Step::Window => f.ticked,
                },
                apart: apart.contains(&f.path),
                ticked: f.ticked,
                rgb: f.passes.is_some(),
            })
            .collect();
        let options = crate::app::roll_tab::mask_options(&r.flat, &masks);
        let current = crate::app::roll_tab::chosen(&r.flat);
        let mask_title = options.iter().find(|(l, _)| *l == current).map_or(tr("None selected").to_string(), |(_, t)| t.clone());
        let lines: Vec<MenuLine> = options.iter().map(|(_, t)| MenuLine { text: t.as_str().into(), enabled: true, ..MenuLine::default() }).collect();
        let fractions: Vec<f32> = (0..5).map(|i| Self::slider_fraction(r, radius, i)).collect();
        let readouts: Vec<SharedString> = (0..5)
            .map(|i| match i {
                AMOUNT | TEMPERATURE | TINT => flat_field(i).readout(Self::slider_value(r, radius, i)),
                PICKER => crate::fields::number(radius, 0, false, crate::fields::Unit::Pixels),
                _ => format!("{} / {}", r.at.min(last) + 1, m.len()),
            })
            .map(SharedString::from)
            .collect();
        let look = r.look();
        // A roll measures every frame ticked; a digital one prepares every frame.
        let measured = if r.film == ConversionMode::Digital { frames.len() } else { ticked };
        let heading = match measuring {
            Some((done, total)) => tr!("Measuring {done} of {total}\u{2026}", done = done, total = total),
            None => step.title().to_string(),
        };
        let passes_note = if r.capture == Capture::RgbPasses && r.grouping.is_none() {
            tr!("{count} frames, grouped when the roll was last prepared.", count = frames.len())
        } else {
            String::new()
        };
        let walked = r.film;
        let done: Vec<bool> = Step::ALL.iter().map(|s| done(*s, step, walked)).collect();
        let (film, capture, flat, left_out, at) = (r.film, r.capture, r.flat.clone(), r.left_out, r.at);
        let ends = walk_ends(step, film);
        let show_card = shown_path != r.shown_path;
        if let Some(previews) = &r.previews {
            previews.update(look);
            if show_card {
                previews.show(shown_path.as_deref());
            }
        }
        if show_card {
            s.prepare.shown_path = shown_path.clone();
        }
        drop(s);
        p.set_measuring(measuring.is_some());
        p.set_step(step.index() as i32);
        let demo = measuring.is_none().then_some(step.index()).filter(|s| crate::tutorial::clip(*s).is_some());
        self.keep_tutorial(demo);
        p.set_has_tutorial(demo.is_some());
        p.set_done(ModelRc::new(VecModel::from(done)));
        p.set_heading(heading.into());
        p.set_detail(if measuring.is_some() { SharedString::new() } else { step.detail(walked).into() });
        p.set_status(status.into());
        p.set_differ(if measuring.is_some() { SharedString::new() } else { differ_text(&frames).into() });
        p.set_left_out(left_out_text(left_out).into());
        p.set_film(ConversionMode::ALL.iter().position(|f| *f == film).unwrap_or(0) as i32);
        p.set_digital(film == ConversionMode::Digital);
        p.set_capture(Capture::ALL.iter().position(|c| *c == capture).unwrap_or(1) as i32);
        p.set_passes_note(passes_note.into());
        p.set_flat_on(flat.mask != oni_settings::frame::FlatFieldMask::None);
        p.set_flat_masked(flat.mask != oni_settings::frame::FlatFieldMask::None && !(flat.mask == oni_settings::frame::FlatFieldMask::Custom && flat.custom.is_none()));
        p.set_monochrome(film.is_monochrome());
        p.set_masks_empty(masks.is_empty());
        p.set_mask_title(mask_title.into());
        p.set_mask_lines(ModelRc::new(VecModel::from(lines)));
        p.set_can_take_flat(picked);
        p.set_taking_flat(taking);
        p.set_loading_flat(loading);
        p.set_fractions(ModelRc::new(VecModel::from(fractions)));
        p.set_readouts(ModelRc::new(VecModel::from(readouts)));
        p.set_frame_name(m.get(at).map(|f| oni_library::paths::name(&f.path)).unwrap_or_default().into());
        p.set_can_previous(at > 0);
        p.set_can_next(at < last);
        lay_cells(&p, cells, &sources, &laid, &fresh);
        p.set_back_shown(step != Step::Film && measuring.is_none());
        p.set_action_title(key(step, film).into());
        p.set_action_enabled(!ends || measured > 0);
        self.lay_card(shown_path, card);
        self.publish_passes(&p);
        self.publish_card();
    }

    /// The card's layers where their frames lie, the window on its own step.
    pub(in crate::app) fn publish_card(&self) {
        let Some(w) = self.window() else { return };
        let Some(b) = self.card_box() else { return };
        let (window, on_window) = {
            let r = &self.state.borrow().prepare;
            (r.window, r.step == Step::Window)
        };
        let p = w.global::<Preparing>();
        let boxes = self.layer_boxes((f64::from(p.get_card_width()), f64::from(p.get_card_height())));
        p.set_card_boxes(ModelRc::new(VecModel::from(boxes)));
        p.set_window_shown(on_window);
        let (x, y, ww, wh) = frames::shown(window, b);
        p.set_window_x(x as f32);
        p.set_window_y(y as f32);
        p.set_window_width(ww as f32);
        p.set_window_height(wh as f32);
    }
}

/// The roll's cells in one kept model: a cell is written when its photo, picture source or marks
/// change or its tile was drawn again, so Slint compares and uploads no unchanged picture.
fn lay_cells(p: &Preparing, cells: Vec<RollCell>, sources: &[(String, u8)], laid: &[(String, u8)], fresh: &HashSet<String>) {
    use slint::Model;
    let model = p.get_cells();
    let Some(kept) = model.as_any().downcast_ref::<VecModel<RollCell>>().filter(|m| m.row_count() == cells.len() && laid.len() == cells.len()) else {
        return p.set_cells(ModelRc::new(VecModel::from(cells)));
    };
    for (at, cell) in cells.into_iter().enumerate() {
        let Some(old) = kept.row_data(at) else { continue };
        let marks = (old.marked, old.apart, old.ticked, old.rgb) != (cell.marked, cell.apart, cell.ticked, cell.rgb);
        if marks || sources[at] != laid[at] || fresh.contains(&sources[at].0) {
            kept.set_row_data(at, cell);
        }
    }
}

/// `Writing the roll · 3 of 38` while the roll's sidecars are written off the interface's thread.
fn writing_status(s: &State) -> Option<String> {
    let (done, total) = s.org.disk_progress.as_ref().filter(|_| s.prepare.writing)?;
    let done = done.load(Ordering::Relaxed).min(*total);
    Some(tr!("Writing the roll · {done} of {total}", done = done, total = *total))
}
