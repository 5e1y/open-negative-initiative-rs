//! The headless platform the window checks run on: Slint's software renderer, no screen, the
//! background threads' posts and the timers run by `pump`.

#![allow(dead_code)]

use slint::platform::software_renderer::{MinimalSoftwareWindow, Rgb565Pixel};
use slint::platform::{EventLoopProxy, Platform, WindowAdapter, WindowEvent};
use std::path::PathBuf;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub type Queued = Box<dyn FnOnce() + Send>;

pub struct Headless {
    pub window: Rc<MinimalSoftwareWindow>,
    pub queue: Arc<Mutex<Vec<Queued>>>,
    pub start: Instant,
    /// How far Slint's clock runs ahead of the real one, so a check moves the timers alone.
    pub ahead: Rc<Cell<Duration>>,
    /// Slint's clock held still, then moved by `advance` alone: a motion's steps owe nothing to the real
    /// time a shot takes.
    pub frozen: Rc<Cell<Option<Duration>>>,
}

pub(crate) struct Proxy(pub(crate) Arc<Mutex<Vec<Queued>>>);

impl EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }

    fn invoke_from_event_loop(&self, event: Queued) -> Result<(), slint::EventLoopError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.frozen.get().unwrap_or_else(|| self.start.elapsed() + self.ahead.get())
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Proxy(self.queue.clone())))
    }
}

pub struct Rig {
    pub window: Rc<MinimalSoftwareWindow>,
    pub queue: Arc<Mutex<Vec<Queued>>>,
    pub shots: PathBuf,
    pub ahead: Rc<Cell<Duration>>,
    pub frozen: Rc<Cell<Option<Duration>>>,
    pub start: Instant,
    /// Whether the window's app still runs or waits on a disk gesture, which a pump waits out; a check takes it to
    /// measure the window meanwhile.
    pub writing: RefCell<Option<Box<dyn Fn() -> bool>>>,
}

impl Rig {
    /// Runs what background threads posted, then the timers and animations, until a gesture's rewrite of many
    /// photos, landing as the app's next queued job, is done.
    pub fn pump(&self) {
        let start = Instant::now();
        loop {
            let jobs: Vec<Queued> = std::mem::take(&mut *self.queue.lock().unwrap());
            jobs.into_iter().for_each(|job| job());
            slint::platform::update_timers_and_animations();
            if !self.writing.borrow().as_ref().is_some_and(|w| w()) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(60) * stretch(), "a gesture's writes or reads never landed");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn until(&self, what: &str, limit: Duration, done: impl Fn() -> bool) {
        let (start, limit) = (Instant::now(), limit * stretch());
        while !done() {
            assert!(start.elapsed() < limit, "timed out waiting for {what}");
            self.pump();
            std::thread::sleep(Duration::from_millis(20));
        }
        self.pump();
        println!("{what}: {:.1} s", start.elapsed().as_secs_f64());
    }

    /// Waits for the writes or moves a gesture runs off the interface's thread to land.
    /// No render landed for 1.2 s, past a GPU's longest; ten times that on a software adapter, whose renders take seconds.
    pub fn quiet(&self, ctl: &oni_app::app::Ctl) {
        loop {
            let n = ctl.state.borrow().renders();
            std::thread::sleep(Duration::from_millis(1200) * stretch());
            self.settle();
            if ctl.state.borrow().renders() == n {
                break;
            }
        }
    }

    pub fn landed(&self, ctl: &oni_app::app::Ctl) {
        self.until("the gesture's writes", Duration::from_secs(30), || !ctl.state.borrow().disk_busy());
    }

    /// The confirm New Roll opens, answered with its key, then its moves landed.
    pub fn roll_confirmed(&self, ctl: &oni_app::app::Ctl, window: &oni_app::MainWindow) {
        use slint::ComponentHandle;
        let confirm = window.global::<oni_app::Confirm>();
        self.until("New Roll's confirm", Duration::from_secs(10), || confirm.get_shown());
        confirm.invoke_answered(true);
        self.landed(ctl);
    }

    /// Lets springs and the tooltip delay finish, as a person waits before looking; the window draws
    /// first, as a real one does, so what a change brings in starts coming at once.
    pub fn settle(&self) {
        // A window not laid out yet has nothing to draw.
        if self.window.size().width > 0 && self.window.size().height > 0 {
            self.drawn();
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(900) {
            self.pump();
            std::thread::sleep(Duration::from_millis(16));
        }
    }

    /// The window drawn now, as its width and rows of RGB565 pixels.
    pub fn drawn(&self) -> (usize, Vec<Rgb565Pixel>) {
        self.window.request_redraw();
        let size = self.window.size();
        let (w, h) = (size.width as usize, size.height as usize);
        let mut buffer = vec![Rgb565Pixel(0); w * h];
        self.window.draw_if_needed(|r| {
            r.render(&mut buffer, w);
        });
        (w, buffer)
    }

    pub fn shot(&self, name: &str) -> PathBuf {
        let (w, buffer) = self.drawn();
        let h = buffer.len() / w;
        let path = self.shots.join(format!("{name}.png"));
        let file = std::fs::File::create(&path).unwrap();
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let bytes: Vec<u8> = buffer
            .iter()
            .flat_map(|p| {
                let v = p.0;
                let (r, g, b) = ((v >> 11) & 0x1f, (v >> 5) & 0x3f, v & 0x1f);
                [(r * 255 / 31) as u8, (g * 255 / 63) as u8, (b * 255 / 31) as u8]
            })
            .collect();
        writer.write_image_data(&bytes).unwrap();
        path
    }

    pub fn key(&self, text: &str) {
        let t: slint::SharedString = text.into();
        self.window.dispatch_event(WindowEvent::KeyPressed { text: t.clone() });
        self.window.dispatch_event(WindowEvent::KeyReleased { text: t });
        self.pump();
    }

    /// Several modifiers held around one key, pressed in order and released in reverse.
    pub fn chord_with(&self, modifiers: &[slint::platform::Key], text: &str) {
        let held: Vec<slint::SharedString> = modifiers.iter().map(|m| (*m).into()).collect();
        for m in &held {
            self.window.dispatch_event(WindowEvent::KeyPressed { text: m.clone() });
        }
        self.key(text);
        for m in held.iter().rev() {
            self.window.dispatch_event(WindowEvent::KeyReleased { text: m.clone() });
        }
        self.pump();
    }

    pub fn chord(&self, modifier: slint::platform::Key, text: &str) {
        let m: slint::SharedString = modifier.into();
        self.window.dispatch_event(WindowEvent::KeyPressed { text: m.clone() });
        self.key(text);
        self.window.dispatch_event(WindowEvent::KeyReleased { text: m });
        self.pump();
    }
}

/// The headless platform installed for this process, and the rig that drives it; its shots land in
/// `ONI_SHOTS`, else the target's own shots folder, which no other run writes.
pub fn rig() -> Rig {
    let shots = std::env::var_os("ONI_SHOTS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("shots"));
    std::fs::create_dir_all(&shots).unwrap();
    // `AppFolders`: a check writes its dust patches in a folder of its own, never the machine's caches.
    if std::env::var_os("ONI_CACHES").is_none() {
        // SAFETY: set before the shell or any worker thread of this process starts.
        unsafe { std::env::set_var("ONI_CACHES", std::env::temp_dir().join(format!("oni-window-caches-{}", std::process::id()))) };
    }
    // SAFETY: set before the shell or any worker thread of this process starts.
    unsafe { std::env::set_var("ONI_LANGUAGE", "en") };
    let window = MinimalSoftwareWindow::new(slint::platform::software_renderer::RepaintBufferType::NewBuffer);
    let queue: Arc<Mutex<Vec<Queued>>> = Arc::default();
    let ahead: Rc<Cell<Duration>> = Rc::default();
    let frozen: Rc<Cell<Option<Duration>>> = Rc::default();
    let start = Instant::now();
    slint::platform::set_platform(Box::new(Headless { window: window.clone(), queue: queue.clone(), start, ahead: ahead.clone(), frozen: frozen.clone() })).unwrap();
    Rig { window, queue, shots, ahead, frozen, start, writing: RefCell::new(Some(Box::new(oni_app::app::landing_awaited_here))) }
}

pub mod balance;
mod clock;
mod launch;
pub mod studio;
pub use launch::*;

pub use oni_fixtures::tiff::{graded_tiff, linear_tiff, pixels_tiff, plain_tiff};

/// Where the layout put an element, in window points.
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Placed {
    pub fn middle(&self) -> (f32, f32) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// Whether `other`'s middle lies within this element's height, as a key on a block's title row.
    pub fn level_with(&self, other: &Placed) -> bool {
        let y = other.y + other.height / 2.0;
        self.y <= y && y <= self.y + self.height
    }
}

/// Every element shown in the window whose role and accessible label are these, where the layout
/// put it: a check aims there, so a layout changed on purpose never leaves its press beside the target.
pub fn placed(window: &impl slint::ComponentHandle, role: i_slint_backend_testing::AccessibleRole, label: &str) -> Vec<Placed> {
    i_slint_backend_testing::ElementHandle::find_by_accessible_label(window, label)
        .filter(|e| e.accessible_role() == Some(role))
        .map(|e| {
            let (at, size) = (e.absolute_position(), e.size());
            Placed { x: at.x, y: at.y, width: size.width, height: size.height }
        })
        .collect()
}

/// Every element shown in the window with this role, where the layout put it; a hidden one is not shown.
pub fn placed_all(window: &impl slint::ComponentHandle, role: i_slint_backend_testing::AccessibleRole) -> Vec<Placed> {
    use i_slint_backend_testing::ElementRoot;
    window
        .root_element()
        .query_descendants()
        .match_accessible_role(role)
        .find_all()
        .into_iter()
        .map(|e| {
            let (at, size) = (e.absolute_position(), e.size());
            Placed { x: at.x, y: at.y, width: size.width, height: size.height }
        })
        .collect()
}

/// A left click as winit hands it over: the window's pointer hook first, then Slint's press and release.
pub fn click(rig: &Rig, window: &oni_app::MainWindow, (x, y): (f32, f32)) {
    let position = slint::LogicalPosition::new(x, y);
    rig.window.dispatch_event(WindowEvent::PointerMoved { position });
    oni_app::outside::pressed(window);
    rig.window.dispatch_event(WindowEvent::PointerPressed { position, button: slint::platform::PointerEventButton::Left });
    rig.window.dispatch_event(WindowEvent::PointerReleased { position, button: slint::platform::PointerEventButton::Left });
    rig.pump();
}

/// The label assistive tools read for what holds the keyboard: its nearest accessible item's, as
/// AccessKit reports the focus; empty while that item has none.
pub fn focused_label(window: &impl slint::ComponentHandle) -> String {
    let inner = i_slint_core::window::WindowInner::from_pub(window.window());
    let item = inner.focus_item.borrow().upgrade().map(i_slint_core::accessibility::nearest_accessible_item);
    let label = item.and_then(|i| i.accessible_string_property(i_slint_core::accessibility::AccessibleStringProperty::Label));
    label.map(|l| l.to_string()).unwrap_or_default()
}

/// A runner with no GPU renders on a software adapter (WARP, lavapipe), 20 to 50 times slower than a GPU:
/// every wait and every bound a check sets stretch tenfold there, what the window itself times left as it is.
pub fn stretch() -> u32 {
    static STRETCH: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *STRETCH.get_or_init(|| match oni_app::render::Device::open() {
        Ok(gpu) if gpu.adapter.get_info().device_type == wgpu::DeviceType::Cpu => 10,
        _ => 1,
    })
}

/// A path in the archive's own spelling, `/` between names on every system, as the app hands paths round.
pub fn spelt(path: &std::path::Path) -> String {
    oni_library::paths::normal(&path.to_string_lossy()).into_owned()
}

/// The file manager's verb this system's menus write: Show in Finder, or Show in Explorer.
pub fn reveal() -> &'static str {
    oni_app::platform::reveal(oni_app::platform::Platform::THIS)
}

/// The command modifier this system's labels write before a key: ⌘, or Ctrl+.
pub fn command() -> &'static str {
    oni_app::platform::keys(oni_app::platform::Platform::THIS).command
}

/// The one element shown with this role and label; the live preview's interpreter carries the
/// element names the search reads, so a compiled interface finds none.
pub fn the(window: &impl slint::ComponentHandle, role: i_slint_backend_testing::AccessibleRole, label: &str) -> Placed {
    let found = placed(window, role, label);
    assert_eq!(found.len(), 1, "one {role:?} named {label:?} shown, found {found:?}");
    found[0]
}

/// Every key shown whose tooltip starts with `prefix`, where the layout put it: a slider's − key reads
/// "Exposure −: lower by 0.03 EV", so `"Exposure −:"` finds it whatever its step.
pub fn keys_named(window: &impl slint::ComponentHandle, prefix: &str) -> Vec<Placed> {
    use i_slint_backend_testing::ElementRoot;
    window
        .root_element()
        .query_descendants()
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::Button)
        .find_all()
        .into_iter()
        .filter(|e| e.accessible_label().is_some_and(|l| l.starts_with(prefix)))
        .map(|e| {
            let (at, size) = (e.absolute_position(), e.size());
            Placed { x: at.x, y: at.y, width: size.width, height: size.height }
        })
        .collect()
}

/// The one slider so named's − key, or its + key, standing at its rail's ends.
pub fn slider_key(window: &impl slint::ComponentHandle, slider: &str, plus: bool) -> Placed {
    let slid = the(window, i_slint_backend_testing::AccessibleRole::Slider, slider);
    let prefix = format!("{slider} {}:", if plus { '+' } else { '\u{2212}' });
    let within = |k: &Placed| k.x >= slid.x - 0.5 && k.x + k.width <= slid.x + slid.width + 0.5 && k.y >= slid.y - 0.5 && k.y + k.height <= slid.y + slid.height + 0.5;
    let found: Vec<Placed> = keys_named(window, &prefix).into_iter().filter(within).collect();
    assert_eq!(found.len(), 1, "one key {prefix:?} on {slider}'s row, found {found:?}");
    found[0]
}

/// The one slider so named's track between its − and + keys, the knob's travel and its half width either
/// side, over the slider's whole height as `the` places it: what a press on the rail aims at.
pub fn rail(window: &oni_app::MainWindow, slider: &str) -> Placed {
    use slint::ComponentHandle;
    let slid = the(window, i_slint_backend_testing::AccessibleRole::Slider, slider);
    let (minus, plus) = (slider_key(window, slider, false), slider_key(window, slider, true));
    let gap = window.global::<oni_app::DS>().get_space_sm();
    let x = minus.x + minus.width + gap;
    Placed { x, y: slid.y, width: plus.x - gap - x, height: slid.height }
}

/// The one element so named in the popup open on top: the search places it in the popup's own
/// points, so it moves by the corner the window shows the popup at.
pub fn in_popup(window: &impl slint::ComponentHandle, role: i_slint_backend_testing::AccessibleRole, label: &str) -> Placed {
    let inner = i_slint_core::window::WindowInner::from_pub(window.window());
    let corner = match inner.active_popups().last().map(|p| &p.location) {
        Some(i_slint_core::window::PopupWindowLocation::ChildWindow(at)) => *at,
        _ => panic!("no popup shown in the window, so no {label:?} in one"),
    };
    let found = the(window, role, label);
    Placed { x: corner.x + found.x, y: corner.y + found.y, ..found }
}

/// The archive column asked to stand at `y`, as Rust asks it: its scroller moves and says so back.
pub fn scroll_tree(lib: &oni_app::Library, y: f32) {
    lib.set_tree_viewport_y(y);
    lib.set_tree_scroll_asks(lib.get_tree_scroll_asks().wrapping_add(1));
}

/// The projects' column asked to stand at `y`, as Rust asks it.
pub fn scroll_projects(lib: &oni_app::Library, y: f32) {
    lib.set_project_viewport_y(y);
    lib.set_project_scroll_asks(lib.get_project_scroll_asks().wrapping_add(1));
}

/// Where the window lays the projects' list, read off the row `title` shown in it: the bar and the
/// column's header above set it, so a press aimed from here follows a layout changed on purpose.
pub fn projects_top(window: &impl slint::ComponentHandle, lib: &oni_app::Library, title: &str) -> f32 {
    use slint::Model;
    let row = lib.get_project_rows().iter().find(|r| r.title == title).unwrap_or_else(|| panic!("{title} has a project row"));
    the(window, i_slint_backend_testing::AccessibleRole::ListItem, title).y - row.y - lib.get_project_viewport_y()
}

/// Whether every line of a menu wears a glyph before its words, as a right-click menu's do.
pub fn glyphed(lines: impl IntoIterator<Item = oni_app::MenuLine>) -> bool {
    lines.into_iter().all(|l| l.glyph != oni_app::MenuGlyph::None)
}
