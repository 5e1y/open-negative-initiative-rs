//! The welcome shown at launch after an update, on the real clock in the Wrapped's season, pressed at a person's pace:
//! its last screen always leaves into the app.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::app::{Options, Shell};
use oni_app::{Help, Upgraded, Wrapped};
use oni_core::{Archive, EditorStore};
use slint::ComponentHandle;
use slint::platform::Key;
use std::time::{Duration, Instant};

use crate::common;

const COMMITS: [&str; 4] = ["Open the Gift", "Next Gift", "Continue", "Enter ONI"];

/// From the release before, in December, the welcome at launch walked at `pace` between presses by `how`, through the
/// mystery gift's Wrapped when `wrapped`: the presses it took to leave, at most forty.
fn walked(rig: &common::Rig, shell: &Shell, how: &str, pace: [u64; 2], wrapped: bool) -> usize {
    let (help, w) = (shell.window.global::<Help>(), &shell.window);
    let wait = |ms: u64| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(ms) {
            rig.pump();
            std::thread::sleep(Duration::from_millis(4));
        }
    };
    let press = || match how {
        "mouse" => {
            let key = COMMITS.iter().find_map(|l| common::placed(w, Role::Button, l).first().copied());
            common::click(rig, w, key.expect("the commit").middle());
        }
        "return" => rig.key(&slint::SharedString::from(Key::Return)),
        _ => rig.key(" "),
    };
    let mut presses = 0;
    while help.get_welcome_shown() && presses < 40 {
        if wrapped && help.get_welcome_page() == 4 && help.get_opened_time() >= 0.0 && !common::placed(w, Role::Button, "Open My Wrapped").is_empty() {
            common::click(rig, w, common::the(w, Role::Button, "Open My Wrapped").middle());
            let cards = w.global::<Wrapped>();
            rig.until("the Wrapped shown", Duration::from_secs(30), || cards.get_shown());
            wait(pace[1]);
            cards.invoke_close();
        }
        if help.get_message_said() {
            assert!(!common::placed(w, Role::Button, "Enter ONI").is_empty(), "the message said, its key reads Enter ONI");
        }
        press();
        presses += 1;
        wait(pace[presses % 2]);
    }
    presses
}

pub(crate) fn the_welcome_at_launch_leaves_from_its_last_screen_on_the_real_clock() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the welcome at launch is not exercised"),
    };
    // SAFETY: set before the shell or any worker thread of this process starts.
    unsafe { std::env::set_var(oni_library::wrapped::TODAY, "2026-12") };
    let root = std::env::temp_dir().join(format!("oni-app-welcome-launch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let support = root.join("Support");
    let rig = common::rig();
    oni_app::language::speak(Some(oni_i18n::Language::English));
    let mut shell = None;
    for (round, (how, pace, wrapped)) in [("mouse", [150, 900], false), ("return", [60, 400], true), ("space", [700, 120], false), ("mouse", [30, 30], true)].into_iter().enumerate() {
        drop(shell.take());
        std::fs::create_dir_all(&support).unwrap();
        std::fs::write(support.join("preferences.json"), "{\"welcomeSeen\": \"1.6\"}").unwrap();
        let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
        let options = Options { support: support.clone(), caches: root.join("Caches"), picker: Box::new(|| None), ..Options::default() };
        let s = Shell::new(store, oni_app::render::Engine::shared(&gpu), options).unwrap();
        rig.window.set_size(slint::PhysicalSize::new(1440, 900));
        s.window.show().unwrap();
        s.launch_sheets();
        rig.settle();
        let help = s.window.global::<Help>();
        assert!(help.get_welcome_shown(), "round {round}: twin, the welcome shown at launch, which only its last screen leaves");
        let presses = walked(&rig, &s, how, pace, wrapped);
        assert!(!help.get_welcome_shown(), "round {round}: {how} at {pace:?} ms left the welcome on screen {} after {presses} presses", help.get_welcome_page());
        assert!(!s.window.global::<Upgraded>().get_shown() && !s.window.global::<Wrapped>().get_shown(), "round {round}: nothing left over the app");
        shell = Some(s);
    }
    drop(shell);
    let _ = std::fs::remove_dir_all(&root);
}
