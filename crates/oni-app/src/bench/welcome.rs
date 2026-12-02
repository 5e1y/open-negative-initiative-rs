//! `ONI_BENCH=welcome`: each gift's take played on the real clock in the real window, its frames' pace told; then
//! the welcome walked on a held clock, each gift taken off it into `ONI_SHOTS` as `welcome-<gift>-<moment>.jpg`.

use super::*;
use crate::stage::{direction, unwrap};

/// The window the welcome is walked in, a laptop's.
const LAPTOP: (f32, f32) = (1440.0, 900.0);
/// What a moment is given to be decoded, laid and drawn before it is taken.
const SETTLE: Duration = Duration::from_millis(600);
/// A screen's coming, and its words' and film's after its take, in the welcome's seconds.
const COME: f32 = 1.0;
const TOLD: f32 = 2.5;

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Wrapped,
    Taken(&'static str),
    Open,
    /// A moment of the take: a share of the way to the lid's going, then seconds past it.
    At(f32, f32),
    /// Halfway through the gift's fade, its words come.
    Fading,
    Words,
    On,
}

/// One screen's walk: wrapped, opened, its take at six moments, its words, then on.
const WALK: [Step; 17] = {
    use Step::*;
    let (pressed, off, flown, down) = (At(0.9, 0.0), At(1.0, 0.12), At(1.0, 0.4), At(1.0, 0.7));
    [Wrapped, Taken("wrapped"), Open, pressed, Taken("1-pressed"), off, Taken("2-off"), flown, Taken("3-flown"), down, Taken("4-down"), Fading, Taken("5-fading"), Words, Taken("words"), On, Wrapped]
};

pub(super) fn shots(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let folder = std::env::var_os("ONI_SHOTS").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let timer = Rc::new(Timer::default());
    let done = RefCell::new(Some(done));
    let written = RefCell::new(Vec::<String>::new());
    // The step to take next, the welcome's clock, and the clock as the screen's gift was opened.
    let (at, clock, opened) = (Cell::new(0usize), Cell::new(0.0f32), Cell::new(0.0f32));
    // The takes' pace: the interface's frames, the take playing since when, the ticks left to a screen's glide, and done.
    let drawn: RefCell<Rc<RefCell<Vec<(Instant, Duration)>>>> = RefCell::default();
    let (live, glide, paced) = (Cell::new(None::<Instant>), Cell::new(0u8), Cell::new(false));
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    // The gifts the person had opened, stored again once the bench has walked the welcome.
    let kept = ctl.welcome_kept();
    if let Some(w) = ctl.window() {
        w.window().set_size(slint::LogicalSize::new(LAPTOP.0, LAPTOP.1));
    }
    ctl.act(crate::Act::Welcome);
    timer.start(TimerMode::Repeated, SETTLE, move || {
        let Some(ctl) = me.upgrade() else { return held.stop() };
        let Some(w) = ctl.window() else { return held.stop() };
        let help = w.global::<crate::Help>();
        if help.get_overture_time() >= 0.0 {
            return help.invoke_overture_skip();
        }
        let page = help.get_welcome_page();
        if !(1..=4).contains(&page) || !help.get_welcome_shown() {
            held.stop();
            help.set_welcome_shown(false);
            ctl.welcome_keep(kept.clone());
            if let Some(done) = done.borrow_mut().take() {
                done(format!("welcome: {}", written.borrow().join(", ")));
            }
            return;
        }
        let gift = page as usize - 1;
        if !paced.get() {
            let take = Duration::from_secs_f32(direction::take(gift));
            match live.get() {
                _ if glide.get() > 0 => glide.set(glide.get() - 1),
                None => {
                    *drawn.borrow_mut() = frame_clock(&ctl);
                    live.set(Some(Instant::now()));
                    help.invoke_welcome_open();
                }
                Some(since) if since.elapsed() > take => {
                    written.borrow_mut().push(pace(gift, &drawn.borrow().borrow(), since, take));
                    live.set(None);
                    glide.set(2);
                    // Past the last gift the welcome starts over, for the walk.
                    if gift == 3 {
                        paced.set(true);
                        ctl.act(crate::Act::Welcome);
                    } else {
                        help.invoke_welcome_go(1);
                    }
                }
                Some(_) => {}
            }
            return;
        }
        let hold = |seconds: f32| {
            clock.set(seconds);
            ctl.welcome_hold(Some(seconds));
        };
        match WALK[at.get() % (WALK.len() - 1)] {
            Step::Wrapped => hold(clock.get() + COME),
            Step::Open => {
                opened.set(clock.get());
                help.invoke_welcome_open();
            }
            Step::At(share, past) => hold(opened.get() + share * unwrap::pop(gift) + past),
            Step::Fading => hold(opened.get() + (unwrap::title(gift) + direction::take(gift)) / 2.0),
            Step::Words => hold(opened.get() + unwrap::title(gift) + TOLD),
            Step::On => help.invoke_welcome_go(1),
            Step::Taken(moment) => {
                let name = format!("welcome-{gift}-{moment}");
                let kept = w.window().take_snapshot().ok().is_some_and(|s| {
                    let (Ok(width), Ok(height)) = (u16::try_from(s.width()), u16::try_from(s.height())) else { return false };
                    let mut out = Vec::new();
                    let encoded = jpeg_encoder::Encoder::new(&mut out, 95).encode(s.as_bytes(), width, height, jpeg_encoder::ColorType::Rgba);
                    encoded.is_ok() && std::fs::create_dir_all(&folder).is_ok() && std::fs::write(folder.join(format!("{name}.jpg")), out).is_ok()
                });
                written.borrow_mut().push(if kept { name } else { format!("{name} not taken") });
            }
        }
        at.set(at.get() + 1);
    });
}

/// A take's pace on the real clock: the frames the interface drew while it played, and the gaps between them.
fn pace(gift: usize, drawn: &[(Instant, Duration)], since: Instant, take: Duration) -> String {
    let frames: Vec<Instant> = drawn.iter().map(|(t, _)| *t).filter(|t| (since..=since + take).contains(t)).collect();
    let mut gaps: Vec<f32> = frames.windows(2).map(|w| (w[1] - w[0]).as_secs_f32() * 1000.0).collect();
    gaps.sort_by(f32::total_cmp);
    let (median, worst) = (gaps.get(gaps.len() / 2).copied().unwrap_or(0.0), gaps.last().copied().unwrap_or(0.0));
    format!("gift {gift}'s take: {} frames in {:.2} s, a gap of {median:.1} ms, {worst:.1} ms at worst", frames.len(), take.as_secs_f32())
}
