//! `ONI_BENCH=grid`: the gallery's frames, up to 36, opened together, then Exposure dragged over them;
//! `ONI_GRID_ZOOM=1` drags zoomed in as far as the canvas goes, where a few tiles show; with `ONI_SHOTS`, the
//! window at rest and the drag's, then, the drag undone, the export of the frames on one contact sheet written to
//! `ONI_SHEET_FILE`;
//! `ONI_GRID_WHOLE=1` opens the first frame and takes its whole roll by the Sheet key instead of the gallery's clicks;
//! `ONI_GRID_NOTCHES` sets the drag's notches, negative to the left.

use super::*;

/// Frames a grid holds at most, a roll's worth.
const FRAMES: usize = 36;
/// Notches dragged: four seconds at a trackpad's pace, an eighth of the usual step each, inside the range.
const DRAG: usize = 8 * NOTCHES;

/// Every frame picked by the hand's clicks and opened together; once each tile is decoded, `DRAG` notches
/// at a trackpad's pace, then each grid's latency from its notch to the canvas, and the drag undone.
pub(super) fn grid(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let drawn = frame_clock(ctl);
    let dragged = Cell::new(None::<Instant>);
    let timer = Rc::new(Timer::default());
    let done = RefCell::new(Some(done));
    let phase = Cell::new(0usize);
    let opened = Cell::new(None::<Instant>);
    let decoded = Cell::new(None::<Duration>);
    let from = Cell::new(0usize);
    let notched = Cell::new(0usize);
    let zoom = Cell::new(std::env::var_os("ONI_GRID_ZOOM").is_some());
    let shots = std::env::var_os("ONI_SHOTS").map(std::path::PathBuf::from);
    let shown = Cell::new(None::<Instant>);
    let sheet_file = std::env::var_os("ONI_SHEET_FILE").map(std::path::PathBuf::from);
    // The sheet's export once the drag is undone: 0 not yet, 1 shown, 2 written, 3 left.
    let sheet = Cell::new(0u8);
    let told = RefCell::new(None::<String>);
    let notches = std::env::var("ONI_GRID_NOTCHES").ok().and_then(|v| v.parse::<i64>().ok()).unwrap_or(DRAG as i64);
    let (drag, way) = (notches.unsigned_abs() as usize, notches.signum() as f32);
    let whole = Cell::new(std::env::var_os("ONI_GRID_WHOLE").map(|_| false));
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, PACE, move || {
        let Some(ctl) = me.upgrade() else { return held.stop() };
        let Some(w) = ctl.window() else { return };
        let g = w.global::<Store>();
        let field = Field::Exposure.index();
        let n = phase.get();
        if whole.get() == Some(true) {
            if ctl.state.borrow().open_path().is_none() || ctl.state.borrow().renders() < 1 {
                return;
            }
            ctl.act(crate::Act::SelectAll);
            whole.set(None);
            return;
        }
        match sheet.get() {
            1 => {
                // The hand lays the frames on one sheet once the surface shows, entered as the frames' writes land.
                let card = crate::app::export_card::card(&ctl);
                if !card.shown || !card.sheet {
                    let ask = card.shown;
                    drop(card);
                    if ask {
                        w.global::<crate::Exporting>().invoke_sheet_set(true);
                    }
                    return;
                }
                drop(card);
                // The column lays each frame's preview as it lands: the shot waits for the whole sheet.
                let tiles = w.global::<crate::Exporting>().get_sheet_tiles();
                let whole = tiles.row_count() > 0 && tiles.iter().all(|t| t.preview.size().width > 0);
                if !whole || !super::dedust::shot(&w, shots.as_deref(), "export-sheet", &shown) {
                    return;
                }
                let Some(file) = sheet_file.clone() else { return sheet.set(2) };
                crate::app::export_card::answer_with(&ctl, Rc::new(move |_| vec![file.clone()]));
                ctl.run_export();
                return sheet.set(2);
            }
            2 => {
                let landed = sheet_file.as_ref().is_none_or(|f| f.exists());
                if !landed || w.global::<crate::Exporting>().get_exporting() {
                    return;
                }
                ctl.leave_export();
                return sheet.set(3);
            }
            _ => {}
        }
        match n {
            0 => {
                if ctl.state.borrow().renders() < 1 {
                    return;
                }
                ctl.act(crate::Act::ToggleMode);
                let lib = w.global::<crate::Library>();
                let mut tiles = crate::app::tiles(&w);
                tiles.sort_by_key(|t| t.index);
                let picked: Vec<_> = tiles.iter().filter(|t| !t.caption.contains("contact sheet")).take(FRAMES).collect();
                let picked = if whole.get().is_some() { &picked[..1] } else { &picked[..] };
                for (i, t) in picked.iter().enumerate() {
                    lib.invoke_tile_clicked(t.index, i > 0, false);
                }
                if whole.get().is_some() {
                    whole.set(Some(true));
                }
                lib.invoke_tile_opened(picked[0].index);
                opened.set(Some(Instant::now()));
                phase.set(1);
            }
            1 => {
                let (tiles, sources, latencies) = ctl.together_stats();
                if tiles > 0 && sources == tiles && zoom.replace(false) {
                    let c = w.global::<crate::Canvas>();
                    c.invoke_pinch_started();
                    c.invoke_pinched(100.0, c.get_width() / 2.0, c.get_height() / 2.0);
                    return;
                }
                if tiles > 0 && sources == tiles {
                    // A shot waits for the bar under the card to rest, its thumbnails made.
                    if shots.is_some() && ctl.state.borrow().load_bar().is_some() {
                        return;
                    }
                    if !super::dedust::shot(&w, shots.as_deref(), "together", &shown) {
                        return;
                    }
                    decoded.set(opened.get().map(|t| t.elapsed()));
                    from.set(latencies.len());
                    notched.set(ctl.state.borrow().notches().count());
                    dragged.set(Some(Instant::now()));
                    g.invoke_press(field, false);
                    phase.set(2);
                }
            }
            k if k < 2 + drag => {
                g.invoke_drag(field, way * (k - 1) as f32 * STEP / 8.0, SPAN, false);
                phase.set(k + 1);
            }
            k if k == 2 + drag => {
                g.invoke_release(field);
                phase.set(k + 1);
            }
            _ if told.borrow().is_some() => {
                // The undo drawn, the frames rest at their own values again before the sheet is written.
                let s = ctl.state.borrow();
                if s.store().revision() != ctl.together_drawn() {
                    return;
                }
                drop(s);
                if sheet_file.is_some() && sheet.get() == 0 {
                    ctl.act(crate::Act::Export);
                    return sheet.set(1);
                }
                held.stop();
                if let (Some(done), Some(text)) = (done.borrow_mut().take(), told.borrow_mut().take()) {
                    done(text);
                }
            }
            _ => {
                let (tiles, _, latencies) = ctl.together_stats();
                let latencies = &latencies[from.get().min(latencies.len())..];
                if latencies.is_empty() || ctl.state.borrow().store().revision() != ctl.together_drawn() {
                    return;
                }
                if !super::dedust::shot(&w, shots.as_deref(), "together-exposure", &shown) {
                    return;
                }
                let mut ms: Vec<f64> = latencies.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
                ms.sort_by(f64::total_cmp);
                let at = |q: f64| ms[((ms.len() - 1) as f64 * q).round() as usize];
                let text = format!(
                    "bench, grid: {tiles} frames together, sources in {:.1} s; {} grids over {drag} notches, notch to canvas p50 {:.1} ms, p99 {:.1} ms, max {:.1} ms",
                    decoded.get().unwrap_or_default().as_secs_f64(),
                    ms.len(),
                    at(0.5),
                    at(0.99),
                    ms[ms.len() - 1],
                );
                // The interface's own pace over the drag: each frame drawn, its gaps and spikes.
                let text = format!("{text}\n{}", ctl.state.borrow().notches().cadence(notched.get()));
                let text = format!("{text}\n{}", frames_since(&drawn.borrow(), dragged.get().unwrap_or_else(Instant::now)));
                ctl.act(crate::Act::Undo);
                ctl.flush();
                told.replace(Some(text));
            }
        }
    });
}
