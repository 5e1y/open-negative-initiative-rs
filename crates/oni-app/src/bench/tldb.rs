//! `ONI_BENCH=tldb` (with `ONI_TLDB=fake`): every place The Lens DB's mark or name shows, taken off the real window
//! into `ONI_SHOTS` as `<language>-<place>.jpg` at a laptop's size: the welcome's Kit gift opened, the Kit's offer
//! signed out, its wait on the browser, the Kit signed in, its search and Settings' Apps page.

use super::*;
use std::sync::Mutex;

/// The window the places are taken in, a laptop's.
const LAPTOP: (f32, f32) = (1440.0, 900.0);
/// What a place is given to lay out and settle before it is taken.
const SETTLE: Duration = Duration::from_millis(2000);
/// The opened gift's film played this long before it is taken.
const FILM: Duration = Duration::from_secs(6);
/// Settings' page of the services ONI is connected to.
const APPS: i32 = 5;
/// What the search is given, a word the simulated catalogue answers.
const SEARCHED: &str = "Nikon";

/// The address the sign-in last sent the browser to: the bench answers it in the browser's place.
static BROWSED: Mutex<Option<String>> = Mutex::new(None);

/// The bench's browser: the address kept, no window opened on the person's screen.
pub fn browsed(url: &str) {
    if let Ok(mut b) = BROWSED.lock() {
        *b = Some(url.to_owned());
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Loading,
    Welcome,
    Gift,
    Opened,
    Leaving,
    Gallery,
    Offer,
    Waiting,
    SignedIn,
    Search,
    Settings,
}

/// The browser's return to the loopback address the sign-in listens on, as the person's browser would make it.
fn follow(address: &str) {
    let Some(rest) = address.strip_prefix("http://") else { return };
    let (host, path) = rest.split_once('/').map_or((rest, "/".to_owned()), |(h, p)| (h, format!("/{p}")));
    let host = host.to_owned();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        if let Ok(mut s) = std::net::TcpStream::connect(&host) {
            let _ = write!(s, "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
            let _ = s.read_to_end(&mut Vec::new());
        }
    });
}

pub(super) fn shots(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let folder = std::env::var_os("ONI_SHOTS").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let language = oni_i18n::current().key();
    let timer = Rc::new(Timer::default());
    let phase = Cell::new(Phase::Loading);
    let since = Cell::new(Instant::now());
    let written = RefCell::new(Vec::<String>::new());
    let done = RefCell::new(Some(done));
    let started = Instant::now();
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(100), move || {
        let Some(ctl) = me.upgrade() else { return held.stop() };
        let Some(w) = ctl.window() else { return };
        let (help, kit) = (w.global::<crate::Help>(), w.global::<crate::Kit>());
        let finish = |text: String| {
            held.stop();
            if let Some(done) = done.borrow_mut().take() {
                done(text);
            }
        };
        if started.elapsed() > LOADING {
            return finish(format!("tldb: stuck at {:?}, {}", phase.get(), written.borrow().join(", ")));
        }
        let settled = since.get().elapsed() >= SETTLE;
        let take = |name: &str| {
            let path = folder.join(format!("{language}-{name}.jpg"));
            let shot = w.window().take_snapshot().ok().and_then(|s| {
                let (width, height) = (u16::try_from(s.width()).ok()?, u16::try_from(s.height()).ok()?);
                let mut out = Vec::new();
                jpeg_encoder::Encoder::new(&mut out, 95).encode(s.as_bytes(), width, height, jpeg_encoder::ColorType::Rgba).ok()?;
                Some(out)
            });
            let kept = shot.is_some_and(|data| std::fs::write(&path, data).is_ok());
            written.borrow_mut().push(if kept { name.to_owned() } else { format!("{name} not taken") });
        };
        let next = |p: Phase| {
            phase.set(p);
            since.set(Instant::now());
        };
        match phase.get() {
            Phase::Loading if ctl.state.borrow().renders() >= 1 && ctl.state.borrow().placed().is_some() => {
                w.window().set_size(slint::LogicalSize::new(LAPTOP.0, LAPTOP.1));
                if !help.get_welcome_shown() {
                    ctl.act(crate::Act::Welcome);
                }
                next(Phase::Welcome);
            }
            // The overture skipped by a click, as a hand skips it; the first gift opened lets the welcome on to the Kit's.
            Phase::Welcome if settled && help.get_welcome_shown() => {
                if help.get_overture_time() >= 0.0 {
                    let middle = slint::LogicalPosition::new(LAPTOP.0 / 2.0, LAPTOP.1 / 2.0);
                    let button = slint::platform::PointerEventButton::Left;
                    w.window().dispatch_event(slint::platform::WindowEvent::PointerPressed { position: middle, button });
                    w.window().dispatch_event(slint::platform::WindowEvent::PointerReleased { position: middle, button });
                    return;
                }
                help.invoke_welcome_open();
                help.invoke_welcome_go(1);
                next(Phase::Gift);
            }
            Phase::Gift if settled => {
                help.invoke_welcome_open();
                next(Phase::Opened);
            }
            Phase::Opened if since.get().elapsed() >= FILM => {
                take("welcome-kit-gift");
                next(Phase::Leaving);
            }
            // The welcome put out of sight, its last gifts left wrapped, then the gallery with nothing picked, where the
            // Kit stands.
            Phase::Leaving => {
                help.set_welcome_shown(false);
                next(Phase::Gallery);
            }
            // A photo of a roll never prepared opened on Prepare the Roll: left first, then the editor for the gallery.
            Phase::Gallery if settled && w.global::<crate::Preparing>().get_shown() => {
                ctl.act(crate::Act::LeaveRoll);
                since.set(Instant::now());
            }
            Phase::Gallery if settled && !w.global::<crate::App>().get_gallery() => {
                ctl.act(crate::Act::ToggleMode);
                since.set(Instant::now());
            }
            Phase::Gallery if settled => {
                let lib = w.global::<crate::Library>();
                lib.invoke_pointer_down(4.0, 4000.0, false, false);
                lib.invoke_pointer_up(4.0, 4000.0, false, false);
                next(Phase::Offer);
            }
            Phase::Offer if settled => {
                take("kit-offer");
                kit.invoke_connect(false);
                next(Phase::Waiting);
            }
            Phase::Waiting if settled && kit.get_link() == crate::KitLink::Waiting => {
                take("kit-waiting");
                let url = BROWSED.lock().ok().and_then(|mut b| b.take());
                let Some((url, fake)) = url.zip(crate::app::TldbSite::simulated_service()) else { return finish("tldb: no simulated sign-in to answer".into()) };
                follow(&fake.approve(&url, false));
                next(Phase::SignedIn);
            }
            Phase::SignedIn if settled && kit.get_link() == crate::KitLink::In && kit.get_bodies().row_count() > 0 => {
                take("kit-signed-in");
                kit.invoke_search_gear(0);
                kit.invoke_search(SEARCHED.into());
                next(Phase::Search);
            }
            Phase::Search if settled && !kit.get_searching() && kit.get_found().row_count() > 0 => {
                take("kit-search");
                kit.invoke_done();
                ctl.act(crate::Act::Settings);
                w.global::<crate::AppSettings>().set_section(APPS);
                next(Phase::Settings);
            }
            Phase::Settings if settled => {
                take("settings-apps");
                finish(format!("tldb ({language}): {}", written.borrow().join(", ")));
            }
            _ => {}
        }
    });
}
