//! `ONI_BENCH=loupe`: the Details loupe built, then Sharpening notches until it shows each. With `ONI_SHOTS`, the Details tab
//! at fit, then at full size about `ONI_AT` (`x,y` shares of the picture), taken off the window at each dose of `DOSES`.

use super::*;

/// Sharpening notches while the Details loupe shows the frame at its own scale.
pub(super) const LOUPE_NOTCHES: usize = 10;

/// The Details tab on the open frame: its full resolution built and the loupe's first render, then
/// each Sharpening notch until the loupe shows it, the badge's 200 %, all undone.
pub(super) fn loupe(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    if let Some(folder) = std::env::var_os("ONI_SHOTS").map(std::path::PathBuf::from) {
        return doses(ctl, folder, done);
    }
    let timer = Rc::new(Timer::default());
    let step = Cell::new(0usize);
    let done = RefCell::new(Some(done));
    let asked = Cell::new(None::<(Instant, u64)>);
    let times = RefCell::new(Vec::<f64>::new());
    let lines = RefCell::new(Vec::<String>::new());
    let start = Cell::new(0.0f32);
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(5), move || {
        let timer = &held;
        let Some(ctl) = me.upgrade() else { return timer.stop() };
        let Some(w) = ctl.window() else { return };
        let (panel, band, g) = (w.global::<crate::PanelState>(), w.global::<crate::DetailLoupe>(), w.global::<Store>());
        let loupes = ctl.state.borrow().loupes();
        let n = step.get();
        let landed = |since: Option<(Instant, u64)>| since.filter(|(_, before)| loupes > *before).map(|(at, _)| at.elapsed().as_secs_f64() * 1000.0);
        match n {
            0 => {
                if ctl.state.borrow().renders() < 1 {
                    return;
                }
                start.set(crate::store::get(ctl.state.borrow().store(), Field::SharpenAmount));
                panel.set_tab(crate::PanelTab::Details);
                panel.invoke_tab_picked(crate::PanelTab::Details);
                asked.set(Some((Instant::now(), loupes)));
                step.set(1);
            }
            1 => {
                let Some(ms) = landed(asked.get()) else { return };
                let size = band.get_source().size();
                lines.borrow_mut().push(format!("first loupe, full resolution built: {ms:.0} ms, {} × {} source px at {}", size.width, size.height, band.get_ratio()));
                step.set(2);
            }
            k if (2..2 + 2 * LOUPE_NOTCHES).contains(&k) => {
                if k % 2 == 0 {
                    g.invoke_step(Field::SharpenAmount.index(), 1);
                    asked.set(Some((Instant::now(), loupes)));
                    step.set(k + 1);
                } else if let Some(ms) = landed(asked.get()) {
                    times.borrow_mut().push(ms);
                    step.set(k + 1);
                }
            }
            k if k == 2 + 2 * LOUPE_NOTCHES => {
                band.invoke_toggled();
                asked.set(Some((Instant::now(), loupes)));
                step.set(k + 1);
            }
            k if k == 3 + 2 * LOUPE_NOTCHES => {
                let Some(ms) = landed(asked.get()) else { return };
                let size = band.get_source().size();
                lines.borrow_mut().push(format!("200 %: {ms:.0} ms, {} × {} source px at {}", size.width, size.height, band.get_ratio()));
                band.invoke_toggled();
                for _ in 0..LOUPE_NOTCHES {
                    if crate::store::get(ctl.state.borrow().store(), Field::SharpenAmount) == start.get() {
                        break;
                    }
                    ctl.act(crate::Act::Undo);
                }
                let back = crate::store::get(ctl.state.borrow().store(), Field::SharpenAmount) == start.get();
                lines.borrow_mut().push(format!("undone to the amount it started from: {back}"));
                timer.stop();
                panel.set_tab(crate::PanelTab::Color);
                panel.invoke_tab_picked(crate::PanelTab::Color);
                let mut t = times.borrow().clone();
                t.sort_by(f64::total_cmp);
                let report = format!(
                    "bench, loupe:\n{}\na Sharpening notch reaches the loupe in {:.0} ms median, {:.0} ms worst, over {} notches",
                    lines.borrow().join("\n"),
                    t.get(t.len() / 2).copied().unwrap_or(f64::NAN),
                    t.last().copied().unwrap_or(f64::NAN),
                    t.len()
                );
                if let Some(done) = done.borrow_mut().take() {
                    done(report);
                }
            }
            _ => {}
        }
    });
}

/// Each shot's name, then Sharpening's Amount and Halo suppression and Chroma Denoise's Amount it is taken at.
const DOSES: [(&str, f32, f32, f32); 6] = [
    ("details-rest", 1.0, 0.5, 0.2),
    ("details-off", 0.0, 0.5, 0.0),
    ("details-chroma-off", 1.0, 0.5, 0.0),
    ("details-sharpen-halo-off", 3.0, 0.0, 0.2),
    ("details-sharpen-halo-on", 3.0, 1.0, 0.2),
    ("details-chroma-full", 1.0, 0.5, 1.0),
];

/// The Details tab at fit, then each of `DOSES` at full size, the picture's pixel on the screen's.
fn doses(ctl: &Rc<Ctl>, folder: std::path::PathBuf, done: impl FnOnce(String) + 'static) {
    let timer = Rc::new(Timer::default());
    let step = Cell::new(0usize);
    let shown = Cell::new(None::<Instant>);
    let done = RefCell::new(Some(done));
    let at = std::env::var("ONI_AT").ok().and_then(|v| {
        let (x, y) = v.split_once(',')?;
        Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?))
    });
    let (fx, fy) = at.unwrap_or((0.5, 0.5));
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(5), move || {
        let timer = &held;
        let Some(ctl) = me.upgrade() else { return timer.stop() };
        let Some(w) = ctl.window() else { return };
        let n = step.get();
        if n == 0 {
            let placed = ctl.state.borrow().placed().filter(|p| p.whole);
            if placed.is_none() || !healed(&ctl) {
                return;
            }
            let panel = w.global::<crate::PanelState>();
            panel.set_tab(crate::PanelTab::Details);
            panel.invoke_tab_picked(crate::PanelTab::Details);
            step.set(1);
            return;
        }
        if n == 1 {
            if !shot(&w, Some(&folder), "details-fit", &shown) {
                return;
            }
            let Some(p) = ctl.state.borrow().placed() else { return };
            let c = w.global::<crate::Canvas>();
            c.invoke_pinch_started();
            // The picture is placed in drawable pixels, the pinch's centre in points.
            let b = f64::from(w.window().scale_factor());
            let (x, y) = ((p.x + p.width * f64::from(fx)) / b, (p.y + p.height * f64::from(fy)) / b);
            let (x, y) = (x as f32, y as f32);
            c.invoke_pinched(1.0 / (p.width / p.full.0) as f32, x, y);
            step.set(2);
            return;
        }
        let k = n - 2;
        let Some(&(name, amount, halo, chroma)) = DOSES.get(k / 2) else {
            timer.stop();
            if let Some(done) = done.borrow_mut().take() {
                done(format!("bench, loupe: {} shots in {}", DOSES.len() + 1, folder.display()));
            }
            return;
        };
        if !ctl.state.borrow().full_built() {
            return;
        }
        if k % 2 == 0 {
            ctl.set(Field::SharpenAmount, amount);
            ctl.set(Field::SharpenHalo, halo);
            ctl.set(Field::ChromaAmount, chroma);
            step.set(n + 1);
        } else if shot(&w, Some(&folder), name, &shown) {
            step.set(n + 1);
        }
    });
}
