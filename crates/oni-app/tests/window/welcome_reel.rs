//! The welcome on a held clock: each gift opened before the next, on by a click or Return, never past one still
//! wrapped. With `ONI_WELCOME_REEL` naming a folder, its moments are laid on one contact sheet there.

use oni_app::app::{Options, Shell};
use oni_app::Help;
use oni_app::stage::unwrap;
use oni_core::{Archive, EditorStore};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Rgb8Pixel};
use std::path::{Path, PathBuf};

use crate::common;

/// A sheet's cell, and how many stand on a row.
const CELL: (usize, usize) = (480, 300);
const ROW: usize = 3;

struct Reel<'a> {
    rig: &'a common::Rig,
    shell: &'a Shell,
    out: Option<PathBuf>,
    clock: f32,
    /// The pictures of the scene being filmed, reduced to a sheet's cells.
    cells: Vec<Vec<u8>>,
}

impl Reel<'_> {
    /// The window as drawn now, 8 bits a channel.
    fn drawn(&self) -> (usize, usize, Vec<u8>) {
        self.rig.window.request_redraw();
        let size = self.rig.window.size();
        let (w, h) = (size.width as usize, size.height as usize);
        let mut buffer = vec![Rgb8Pixel::default(); w * h];
        self.rig.window.draw_if_needed(|r| {
            r.render(&mut buffer, w);
        });
        (w, h, buffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect())
    }

    /// The clock moved on by `seconds` and the picture drawn.
    fn step(&mut self, seconds: f32) {
        self.clock += seconds;
        self.shell.ctl.welcome_hold(Some(self.clock));
        self.rig.pump();
    }

    /// This moment kept for the contact sheet, when a reel is asked.
    fn keep(&mut self) {
        if self.out.is_some() {
            let (w, h, pixels) = self.drawn();
            self.cells.push(reduced(&pixels, w, h));
        }
    }

    /// `seconds` of film, a picture every `every`.
    fn play(&mut self, seconds: f32, every: f32) {
        for _ in 0..(seconds / every).round() as usize {
            self.step(every);
        }
    }

    /// The moments kept, laid on one sheet under `name`.
    fn cut(&mut self, name: &str) {
        let kept = std::mem::take(&mut self.cells);
        let Some(out) = &self.out else { return };
        if kept.is_empty() {
            return;
        }
        let rows = kept.len().div_ceil(ROW);
        let (w, h) = (ROW * CELL.0, rows * CELL.1);
        let mut sheet = vec![0u8; w * h * 3];
        for (i, cell) in kept.iter().enumerate() {
            let (cx, cy) = (i % ROW * CELL.0, i / ROW * CELL.1);
            for y in 0..CELL.1 {
                sheet[((cy + y) * w + cx) * 3..][..CELL.0 * 3].copy_from_slice(&cell[y * CELL.0 * 3..][..CELL.0 * 3]);
            }
        }
        write(&out.join(format!("{name}.png")), &sheet, w, h);
        println!("sheet {name}: {} moments", kept.len());
    }

    fn tap(&self, (x, y): (f32, f32)) {
        let position = LogicalPosition::new(x, y);
        self.rig.window.dispatch_event(WindowEvent::PointerMoved { position });
        self.rig.window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
        self.rig.window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
        self.rig.pump();
    }

    fn help(&self) -> Help<'_> {
        self.shell.window.global::<Help>()
    }

    /// The middle of the screen's gift in the window, from the place the stage tells the sheet.
    fn gift(&self) -> (f32, f32) {
        let spot = self.help().get_gift_spot();
        let origin = self.shell.window.window().size().to_logical(1.0).height - self.sheet_height();
        (spot.x + spot.width / 2.0, origin + spot.y + spot.height / 2.0)
    }

    /// The sheet's height: the window's, less a menu bar drawn in it.
    fn sheet_height(&self) -> f32 {
        use i_slint_backend_testing::ElementHandle;
        ElementHandle::find_by_element_type_name(&self.shell.window, "WelcomeSheet").next().map_or(0.0, |e| e.size().height)
    }
}

/// A picture reduced to a sheet's cell, each cell pixel the mean of those it covers.
fn reduced(pixels: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut cell = vec![0u8; CELL.0 * CELL.1 * 3];
    for y in 0..CELL.1 {
        for x in 0..CELL.0 {
            let (x0, x1, y0, y1) = (x * w / CELL.0, ((x + 1) * w / CELL.0).max(x * w / CELL.0 + 1), y * h / CELL.1, ((y + 1) * h / CELL.1).max(y * h / CELL.1 + 1));
            let mut sum = [0u32; 3];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += u32::from(pixels[(sy * w + sx) * 3 + c]);
                    }
                }
            }
            let count = ((x1 - x0) * (y1 - y0)) as u32;
            for (c, s) in sum.iter().enumerate() {
                cell[(y * CELL.0 + x) * 3 + c] = (s / count) as u8;
            }
        }
    }
    cell
}

fn write(path: &Path, rgb: &[u8], w: usize, h: usize) {
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(rgb).unwrap();
}

/// How much light the window holds about a point: the mean of a 40-pixel square's channels, 0 to 255.
fn light(reel: &Reel, (x, y): (f32, f32)) -> f32 {
    let (w, h, pixels) = reel.drawn();
    let (x, y) = ((x as usize).clamp(20, w - 21), (y as usize).clamp(20, h - 21));
    let mut sum = 0u32;
    for sy in y - 20..y + 20 {
        for sx in x - 20..x + 20 {
            sum += pixels[(sy * w + sx) * 3..][..3].iter().map(|v| u32::from(*v)).sum::<u32>();
        }
    }
    sum as f32 / (1600.0 * 3.0)
}

pub(crate) fn the_welcome_is_unwrapped_screen_by_screen() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the welcome's stage is not exercised"),
    };
    let root = std::env::temp_dir().join(format!("oni-app-welcome-reel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let rig = common::rig();
    oni_app::language::speak(Some(oni_i18n::Language::English));
    let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
    let options = Options { support: root.join("Support"), caches: root.join("Caches"), picker: Box::new(|| None), ..Options::default() };
    let shell = Shell::new(store, oni_app::render::Engine::shared(&gpu), options).unwrap();
    let out = std::env::var_os("ONI_WELCOME_REEL").map(PathBuf::from);
    if let Some(out) = &out {
        std::fs::create_dir_all(out).unwrap();
    }
    let size: Vec<u32> = std::env::var("ONI_WELCOME_REEL_SIZE").unwrap_or_else(|_| "1440x900".into()).split('x').map(|v| v.parse().unwrap()).collect();
    rig.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    rig.window.set_size(slint::PhysicalSize::new(size[0], size[1]));
    shell.window.show().unwrap();
    shell.ctl.act(oni_app::Act::Welcome);
    // Drawn once, so the sheet stands in the window and tells the stage its size.
    rig.settle();
    let mut reel = Reel { rig: &rig, shell: &shell, out, clock: 0.0, cells: Vec::new() };
    let help = shell.window.global::<Help>();
    // A wrapped gift stands as its still: no frame of its take is asked for.
    reel.step(0.0);
    assert!(help.get_welcome_shown() && help.get_welcome_page() == 1, "the welcome opens on its first gift");
    assert!(!help.get_stage_live() && help.get_gift_shown() == 0, "the first gift wrapped, its still standing");
    // The overture on the welcome's own clock: the dark, the 1.6 ground and face, the turn to 2.0, the glide away.
    for at in [0.05, 0.4, 0.95, 1.15, 1.3, 1.5, 1.9, 2.3] {
        reel.step(at - reel.clock);
        assert!(help.get_overture_time() >= 0.0, "the overture plays at {at} s");
        reel.keep();
    }
    reel.cut("overture");
    reel.step(2.8 - reel.clock);
    assert_eq!(help.get_overture_time(), -1.0, "played, it gives the welcome back");
    for page in 1..=4 {
        let gift = page as usize - 1;
        reel.play(0.6, 0.2);
        assert_eq!(help.get_welcome_page(), page, "gift {gift}'s screen");
        assert!(help.get_opened_time() < 0.0, "gift {gift} still wrapped");
        assert!(!help.get_stage_live() && light(&reel, reel.gift()) > 3.0, "gift {gift} wrapped stands as its still");
        reel.keep();
        // Twin: neither Return-less keys nor the wheel go on past a gift still wrapped.
        rig.key(&slint::SharedString::from(slint::platform::Key::DownArrow));
        reel.step(0.1);
        assert_eq!(help.get_welcome_page(), page, "gift {gift}: no way on while it is wrapped");
        // A click on the gift opens it; the first gift by Return.
        if page == 1 {
            rig.key("\n");
        } else {
            reel.tap(reel.gift());
        }
        let opened = reel.clock;
        reel.step(0.05);
        assert!(help.get_opened_time() >= 0.0, "gift {gift} opened");
        let words = unwrap::title(gift);
        reel.play((unwrap::pop(gift) / 0.2).round() * 0.2, 0.2);
        // Its take plays where it stood, its frames decoded off this thread: the one due comes without a wait on it.
        let at = reel.clock;
        rig.until(&format!("gift {gift}'s take"), std::time::Duration::from_secs(60), || {
            shell.ctl.welcome_hold(Some(at));
            help.get_stage_live()
        });
        assert_eq!(help.get_stage().size().width, 2000, "gift {gift}: a frame of its take, as the stage was filmed");
        reel.keep();
        assert!(light(&reel, reel.gift()) > 3.0, "gift {gift} drawn where it stands");
        // It plays on through its fade, its words come, to the take's end.
        let take = oni_app::stage::direction::take(gift);
        reel.step(opened + (words + take) / 2.0 - reel.clock);
        assert!(help.get_stage_live() && help.get_gift_shown() == -1, "gift {gift}: its take still plays as it fades, no still under it");
        reel.step(opened + take + 0.05 - reel.clock);
        // Twin: its take run, the stage holds no gift, and its film has the place.
        assert!(!help.get_stage_live() && help.get_gift_shown() == -1, "gift {gift}: its take run, the stage empty");
        reel.play(0.6, 0.2);
        reel.play(2.4, 0.2);
        // Its film plays in the demo's place, a frame of it decoded.
        assert_eq!(help.get_reel_gift(), gift as i32, "gift {gift}: its own film");
        assert!(help.get_reel().size().width == 1600, "gift {gift}: a frame of its film shown, at two pixels a point");
        reel.keep();
        if gift == 3 {
            // The Wrapped opened from its gift, then closed: the welcome goes on to its message.
            let wrapped = shell.window.global::<oni_app::Wrapped>();
            help.invoke_wrapped();
            rig.until("the Wrapped shown", std::time::Duration::from_secs(30), || wrapped.get_shown());
            wrapped.invoke_close();
            rig.pump();
        } else {
            rig.key(&slint::SharedString::from(slint::platform::Key::DownArrow));
        }
        if gift == 0 {
            // Halfway, the screens glide up as one list: the one left above, the next coming up, the stage with it.
            reel.play(0.3, 0.1);
            reel.keep();
            let mid = help.get_scroll();
            assert!(mid > 0.1 && mid < 0.9 && help.get_welcome_from() == 1, "the screens glide up, at {mid}");
            assert!(help.get_stage_offset() > 0.0, "the next gift comes up from below, {}", help.get_stage_offset());
            // A press while they glide sets off at once from where they stand: no jump, no wait.
            rig.key(&slint::SharedString::from(slint::platform::Key::UpArrow));
            let back = help.get_scroll();
            assert!(help.get_welcome_page() == 1 && (back - mid).abs() < 0.02, "back at once from {mid}, at {back}");
            reel.play(0.8, 0.2);
            assert_eq!(help.get_scroll(), 0.0, "back on the first screen");
            rig.key(&slint::SharedString::from(slint::platform::Key::DownArrow));
        }
        reel.play(0.8, 0.2);
        assert_eq!(help.get_welcome_page(), page + 1, "on past gift {gift} once opened");
    }
    // The message's announcement alone; its key turns it to what it says, never leaves.
    reel.play(1.0, 0.2);
    reel.keep();
    assert_eq!(help.get_message_turn(), 0.0, "the announcement alone");
    rig.key("\n");
    assert!(help.get_welcome_shown(), "twin: the announcement's key does not leave");
    reel.play(1.0, 0.2);
    reel.keep();
    reel.cut("welcome");
    assert_eq!(help.get_message_turn(), 1.0, "what the message says, once asked");
    // Only its last key leaves; Escape does not.
    assert_eq!(help.get_welcome_unwrapped(), 0b1111, "every gift opened");
    rig.key(&slint::SharedString::from(slint::platform::Key::Escape));
    assert!(help.get_welcome_shown(), "Escape does not leave it");
    rig.key("\n");
    assert!(!help.get_welcome_shown(), "its last key enters the app");
    shell.window.hide().unwrap();
}

/// A welcome seen to its end on an earlier build of this release, its gifts all opened: not shown at launch, and the
/// menu plays it again from its first gift, every gift wrapped, as often as it is asked; a person from the release
/// before sees it at launch.
pub(crate) fn a_welcome_seen_plays_again_from_its_first_gift() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the welcome's replay is not exercised"),
    };
    let root = std::env::temp_dir().join(format!("oni-app-welcome-again-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let support = root.join("Support");
    std::fs::create_dir_all(&support).unwrap();
    let seen = |edition: &str| std::fs::write(support.join("preferences.json"), format!("{{\"welcomeSeen\": \"{edition}\", \"welcomeProgress\": \"2.0:15\"}}")).unwrap();
    seen("2.0");
    let rig = common::rig();
    oni_app::language::speak(Some(oni_i18n::Language::English));
    let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
    let options = Options { support: support.clone(), caches: root.join("Caches"), picker: Box::new(|| None), ..Options::default() };
    let shell = Shell::new(store, oni_app::render::Engine::shared(&gpu), options).unwrap();
    rig.window.set_size(slint::PhysicalSize::new(1440, 900));
    shell.window.show().unwrap();
    let help = shell.window.global::<Help>();
    assert!(!shell.ctl.welcome_due(), "seen on this release: not shown at launch");
    for (round, act) in [oni_app::Act::WhatsNew, oni_app::Act::Welcome, oni_app::Act::WhatsNew].into_iter().enumerate() {
        shell.ctl.act(act);
        rig.settle();
        assert!(help.get_welcome_shown(), "round {round}: the menu shows the welcome");
        assert_eq!((help.get_welcome_page(), help.get_welcome_unwrapped()), (1, 0), "round {round}: on its first gift, every gift wrapped");
        // Its overture plays, and a click anywhere skips it, the welcome left as it stands: no gift opened, no step.
        assert!(help.get_overture_time() >= 0.0, "round {round}: the overture plays");
        let middle = slint::LogicalPosition::new(720.0, 450.0);
        rig.window.dispatch_event(slint::platform::WindowEvent::PointerPressed { position: middle, button: slint::platform::PointerEventButton::Left });
        rig.window.dispatch_event(slint::platform::WindowEvent::PointerReleased { position: middle, button: slint::platform::PointerEventButton::Left });
        rig.pump();
        assert_eq!(help.get_overture_time(), -1.0, "round {round}: a click skips the overture");
        assert_eq!((help.get_welcome_page(), help.get_welcome_unwrapped(), help.get_opened_time()), (1, 0, -1.0), "round {round}: twin, the click opened nothing");
        // Opened, then left at its end: seen, and nothing of its gifts kept for the next showing.
        help.invoke_welcome_open();
        assert_ne!(help.get_welcome_unwrapped(), 0, "round {round}: twin, the gift opened shows opened");
        for _ in 0..20 {
            if help.get_welcome_shown() {
                help.invoke_welcome_on();
            }
        }
        rig.settle();
        assert!(!help.get_welcome_shown() && !shell.ctl.welcome_due(), "round {round}: closed and seen");
    }
    shell.window.hide().unwrap();
    drop(shell);
    // A person whose last welcome was the release before's sees this one at launch.
    for edition in ["1.6", "1.6.2"] {
        seen(edition);
        let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
        let options = Options { support: support.clone(), caches: root.join("Caches"), picker: Box::new(|| None), ..Options::default() };
        let shell = Shell::new(store, oni_app::render::Engine::shared(&gpu), options).unwrap();
        assert!(shell.ctl.welcome_due(), "seen on {edition}: shown at launch");
    }
    let _ = std::fs::remove_dir_all(&root);
}
