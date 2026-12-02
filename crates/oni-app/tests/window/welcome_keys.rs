//! The welcome's keys on a held clock, pressed as a person does: in a row, again while it shows, held down.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::Help;
use oni_app::app::{Options, Shell};
use oni_core::{Archive, EditorStore};
use slint::ComponentHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use std::cell::Cell;

use crate::common;

struct Walk {
    rig: common::Rig,
    shell: Shell,
    clock: Cell<f32>,
    root: std::path::PathBuf,
}

impl Walk {
    fn new(name: &str) -> Option<Walk> {
        Walk::with(name, false, |_| {})
    }

    /// The welcome opened on a shell whose options `change` sets, its motion reduced or not.
    fn with(name: &str, reduced: bool, change: impl FnOnce(&mut Options)) -> Option<Walk> {
        let gpu = match oni_app::render::Device::open() {
            Ok(gpu) => gpu,
            Err(e) => {
                eprintln!("{e}: the welcome's keys are not exercised");
                return None;
            }
        };
        let root = std::env::temp_dir().join(format!("oni-app-welcome-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let rig = common::rig();
        oni_app::language::speak(Some(oni_i18n::Language::English));
        let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
        let mut options = Options { support: root.join("Support"), caches: root.join("Caches"), picker: Box::new(|| None), ..Options::default() };
        change(&mut options);
        let shell = Shell::new(store, oni_app::render::Engine::shared(&gpu), options).unwrap();
        rig.window.set_size(slint::PhysicalSize::new(1440, 900));
        shell.window.show().unwrap();
        shell.window.global::<oni_app::Motion>().set_reduced(reduced);
        let walk = Walk { rig, shell, clock: Cell::new(0.0), root };
        walk.open(oni_app::Act::Welcome);
        Some(walk)
    }

    fn help(&self) -> Help<'_> {
        self.shell.window.global::<Help>()
    }

    /// The welcome asked for from the menu, its clock held from its start.
    fn open(&self, act: oni_app::Act) {
        self.shell.ctl.act(act);
        self.rig.settle();
        self.clock.set(0.0);
        self.step(0.0);
    }

    fn step(&self, by: f32) {
        self.clock.set(self.clock.get() + by);
        self.shell.ctl.welcome_hold(Some(self.clock.get()));
        self.rig.pump();
    }

    fn key(&self, label: &str) -> common::Placed {
        let keys = common::placed(&self.shell.window, Role::Button, label);
        assert_eq!(keys.len(), 1, "one key {label}: {keys:?}");
        keys[0]
    }

    fn press(&self, label: &str) {
        let k = self.key(label);
        common::click(&self.rig, &self.shell.window, k.middle());
    }

    /// The screen's gift opened by its key and its words come.
    fn unwrap(&self) {
        self.press("Open the Gift");
        self.step(6.0);
        assert!(self.help().get_opened_time() >= 0.0, "the gift opened");
    }

    fn page(&self) -> i32 {
        self.help().get_welcome_page()
    }
}

impl Drop for Walk {
    fn drop(&mut self) {
        let _ = self.shell.window.hide();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Asked for again while it shows, from either menu, midway or during its overture: it starts over on its first
/// gift, its overture playing, and every gift opens and leads on; twin, it really left the screen it stood on.
pub(crate) fn the_welcome_asked_again_while_it_shows_starts_over_and_plays() {
    let Some(walk) = Walk::new("again") else { return };
    walk.step(3.0);
    walk.unwrap();
    walk.press("Next Gift");
    walk.step(1.0);
    walk.unwrap();
    assert_eq!(walk.page(), 2, "twin: midway, on the second gift opened");
    for (round, act) in [oni_app::Act::WhatsNew, oni_app::Act::Welcome].into_iter().enumerate() {
        walk.open(act);
        walk.step(0.5);
        assert!(walk.help().get_overture_time() >= 0.0, "round {round}: the overture plays again");
        assert_eq!((walk.page(), walk.help().get_welcome_unwrapped()), (1, 0), "round {round}: on its first gift, every gift wrapped");
        // Asked once more during the overture: it starts over again, and plays.
        walk.open(oni_app::Act::Welcome);
        walk.step(3.0);
        assert_eq!(walk.help().get_overture_time(), -1.0, "round {round}: the overture played to its end");
        walk.unwrap();
        walk.press("Next Gift");
        walk.step(1.0);
        assert_eq!(walk.page(), 2, "round {round}: on to the next gift");
        // Played again, its gifts still come undone: this one opened, a frame of its take comes.
        assert!(!walk.help().get_stage_live(), "round {round}: twin, wrapped, the gift is its still");
        walk.press("Open the Gift");
        walk.rig.until(&format!("round {round}: the gift's take plays"), std::time::Duration::from_secs(60), || {
            walk.shell.ctl.welcome_hold(Some(walk.clock.get() + 0.5));
            walk.help().get_stage_live()
        });
    }
}

/// Presses in a row run out of the welcome without waiting for any screen to come: each opens the gift, goes on or
/// turns the message, at once, the last one leaving, by the mouse, Return and Space alike; twin, the clock alone
/// leaves the welcome on its message.
pub(crate) fn presses_in_a_row_run_out_of_the_welcome_without_waiting() {
    let Some(walk) = Walk::new("hurry") else { return };
    let gifts = if walk.help().get_kit_gift() { 4 } else { 3 };
    let ret: slint::SharedString = Key::Return.into();
    for how in ["mouse", "return", "space"] {
        walk.open(oni_app::Act::Welcome);
        walk.step(3.0);
        let mut presses = 0;
        while walk.help().get_welcome_shown() && presses < 20 {
            let before = (walk.page(), walk.help().get_opened_time() >= 0.0, walk.help().get_message_turn());
            match how {
                "mouse" => {
                    let labels = ["Open the Gift", "Next Gift", "Continue", "Enter ONI"];
                    let k = labels.iter().find_map(|l| common::placed(&walk.shell.window, Role::Button, l).first().copied());
                    common::click(&walk.rig, &walk.shell.window, k.expect("the commit").middle());
                }
                "return" => walk.rig.key(&ret),
                _ => walk.rig.key(" "),
            }
            presses += 1;
            walk.step(0.05);
            let after = (walk.page(), walk.help().get_opened_time() >= 0.0, walk.help().get_message_turn());
            assert!(!walk.help().get_welcome_shown() || after != before, "{how}: press {presses} lost on {before:?}");
        }
        assert_eq!(presses, 2 * gifts + 2, "{how}: every gift opened and passed, the message turned and left, a press each");
        assert!(!walk.help().get_welcome_shown(), "{how}: out of the welcome");
    }
    walk.open(oni_app::Act::Welcome);
    walk.step(3.0);
    for _ in 0..gifts {
        walk.unwrap();
        walk.press(if walk.page() == 4 { "Continue" } else { "Next Gift" });
    }
    walk.step(30.0);
    assert!(walk.help().get_welcome_shown() && walk.page() == 5, "twin: time alone leaves the welcome on its message");
}

/// Return held down acts once, the welcome's keys and its sheet alike; twin, a second Return pressed acts again.
pub(crate) fn a_key_held_down_presses_the_welcome_once() {
    let Some(walk) = Walk::new("held") else { return };
    walk.step(3.0);
    for _ in 0..3 {
        walk.unwrap();
        walk.press("Next Gift");
        walk.step(1.0);
    }
    walk.unwrap();
    // The Wrapped opened from the mystery gift and closed: the message comes, the keyboard on the sheet.
    let wrapped = walk.shell.window.global::<oni_app::Wrapped>();
    walk.help().invoke_wrapped();
    walk.rig.until("the Wrapped shown", std::time::Duration::from_secs(30), || wrapped.get_shown());
    wrapped.invoke_close();
    walk.rig.pump();
    walk.step(1.0);
    assert_eq!((walk.page(), walk.help().get_message_turn()), (5, 0.0), "on the message's announcement");
    let ret: slint::SharedString = Key::Return.into();
    walk.rig.window.dispatch_event(WindowEvent::KeyPressed { text: ret.clone() });
    for _ in 0..30 {
        walk.rig.window.dispatch_event(WindowEvent::KeyPressRepeated { text: ret.clone() });
        walk.step(0.05);
    }
    walk.rig.window.dispatch_event(WindowEvent::KeyReleased { text: ret.clone() });
    walk.rig.pump();
    assert!(walk.help().get_welcome_shown(), "Return held turns the message and stays");
    assert_eq!(walk.help().get_message_turn(), 1.0, "what the message says, once asked");
    walk.rig.key(&ret);
    assert!(!walk.help().get_welcome_shown(), "twin: Return pressed again enters the app");
}

/// The key holding the keyboard gone from the screen, Back on the first gift's, the keyboard stays with the welcome:
/// Return goes on opening the gift; twin, Back held it and took the welcome back a screen.
pub(crate) fn the_keyboard_stays_with_the_welcome_when_its_key_goes() {
    let Some(walk) = Walk::new("keyboard") else { return };
    walk.step(3.0);
    walk.unwrap();
    walk.press("Next Gift");
    walk.step(1.0);
    walk.rig.chord(Key::Shift, "\t");
    assert_eq!(common::focused_label(&walk.shell.window), "Back", "Shift-Tab reaches Back");
    walk.rig.key("\n");
    walk.step(1.0);
    assert_eq!(walk.page(), 1, "twin: Return on Back goes back a screen");
    assert_eq!(common::focused_label(&walk.shell.window), "Next Gift", "the screen's own key takes the keyboard again");
    walk.rig.key(&slint::SharedString::from(Key::DownArrow));
    walk.step(1.0);
    assert_eq!(walk.page(), 2, "an arrow still turns the screens");
    walk.rig.key(&slint::SharedString::from(Key::UpArrow));
    walk.step(1.0);
    walk.press("Next Gift");
    walk.step(1.0);
    walk.rig.key("\n");
    walk.step(0.05);
    assert!(walk.help().get_opened_time() >= 0.0, "Return opens the next gift");
}

/// One flick of the trackpad, a stream of scroll events, moves one screen either way; twin, a second flick once the
/// screen has come moves one more.
pub(crate) fn one_flick_moves_the_welcome_one_screen() {
    let Some(walk) = Walk::new("flick") else { return };
    walk.step(3.0);
    let flick = |delta_y: f32| {
        let position = slint::LogicalPosition::new(720.0, 450.0);
        for _ in 0..12 {
            walk.rig.window.dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y });
            walk.step(0.03);
        }
        walk.step(1.0);
    };
    walk.unwrap();
    flick(-40.0);
    assert_eq!(walk.page(), 2, "a flick on: one screen");
    walk.unwrap();
    flick(-40.0);
    walk.unwrap();
    assert_eq!(walk.page(), 3, "twin: a second flick on, one more");
    flick(40.0);
    assert_eq!(walk.page(), 2, "a flick back: one screen");
    flick(40.0);
    assert_eq!(walk.page(), 1, "twin: a second flick back, one more");
}

/// The Wrapped opened from the menu over the mystery gift leaves the welcome where it stood, and the message left
/// keeps what it says as it glides away; twins, the gift's own key goes on to the message, which comes back
/// announced.
pub(crate) fn the_welcome_s_last_screens_go_only_where_they_are_asked() {
    let Some(walk) = Walk::new("last") else { return };
    walk.step(3.0);
    for _ in 0..3 {
        walk.unwrap();
        walk.press("Next Gift");
        walk.step(1.0);
    }
    walk.unwrap();
    let wrapped = walk.shell.window.global::<oni_app::Wrapped>();
    let show_and_close = |from_gift: bool| {
        if from_gift {
            walk.press("Open My Wrapped");
        } else {
            walk.shell.ctl.act(oni_app::Act::Wrapped);
        }
        walk.rig.until("the Wrapped shown", std::time::Duration::from_secs(30), || wrapped.get_shown());
        wrapped.invoke_close();
        walk.rig.pump();
        walk.step(1.0);
    };
    show_and_close(false);
    assert_eq!(walk.page(), 4, "the menu's Wrapped leaves the welcome on its gift");
    show_and_close(true);
    assert_eq!(walk.page(), 5, "twin: the gift's own key goes on to the message");
    walk.press("Continue");
    walk.step(1.0);
    assert_eq!(walk.help().get_message_turn(), 1.0, "what the message says");
    walk.press("Back");
    walk.step(0.3);
    assert_eq!((walk.page(), walk.help().get_message_turn()), (4, 1.0), "the message left keeps what it says as it glides");
    walk.step(1.0);
    walk.press("Continue");
    walk.step(1.0);
    assert_eq!((walk.page(), walk.help().get_message_turn()), (5, 0.0), "twin: come back, it is announced again");
    // The Wrapped's cards, kept for the mystery gift, go with the welcome.
    assert!(!wrapped.get_year().is_empty(), "twin: the cards kept while the welcome shows");
    walk.press("Continue");
    walk.step(1.0);
    walk.press("Enter ONI");
    assert!(!walk.help().get_welcome_shown() && wrapped.get_year().is_empty(), "the Wrapped's cards forgotten as the welcome closes");
}

/// Under Reduce Motion presses in a row act at once too: Continue on the last gift brings the message, which says it
/// all, and Enter ONI right after leaves; twin, the first press alone leaves the message shown.
pub(crate) fn under_reduce_motion_presses_in_a_row_act_at_once() {
    let Some(walk) = Walk::with("still", true, |_| {}) else { return };
    assert_eq!(walk.help().get_overture_time(), -1.0, "no overture with motion reduced");
    for _ in 0..3 {
        walk.unwrap();
        walk.press("Next Gift");
        walk.step(1.0);
    }
    walk.unwrap();
    walk.press("Continue");
    assert!(walk.help().get_welcome_shown() && walk.page() == 5, "twin: the message, shown");
    walk.press("Enter ONI");
    assert!(!walk.help().get_welcome_shown(), "Enter ONI at once leaves");
}

/// Under the overture the keyboard stays with the sheet: Return and Escape skip it, no gift opened and no hidden key
/// sounding; twin, past it Escape does nothing and Return presses the gift's key, which sounds.
pub(crate) fn the_overture_takes_return_and_escape_and_no_hidden_key_sounds() {
    let Some(walk) = Walk::new("overture") else { return };
    let sounded = std::rc::Rc::new(Cell::new(0));
    let s = sounded.clone();
    walk.shell.window.global::<oni_app::Clicks>().on_press(move || s.set(s.get() + 1));
    let escape: slint::SharedString = Key::Escape.into();
    for (round, key) in ["\n", escape.as_str()].into_iter().enumerate() {
        walk.open(oni_app::Act::Welcome);
        walk.step(0.3);
        assert!(walk.help().get_overture_time() >= 0.0, "round {round}: the overture plays");
        walk.rig.key(key);
        walk.step(0.05);
        assert_eq!(walk.help().get_overture_time(), -1.0, "round {round}: the key skips the overture");
        assert!(walk.help().get_welcome_shown() && walk.help().get_opened_time() < 0.0, "round {round}: the welcome stays, its gift wrapped");
        assert_eq!(sounded.get(), 0, "round {round}: no hidden key sounded");
    }
    assert_eq!(common::focused_label(&walk.shell.window), "Open the Gift", "past the overture the gift's key holds the keyboard");
    walk.rig.key(&escape);
    walk.step(0.05);
    assert!(walk.help().get_welcome_shown() && walk.help().get_opened_time() < 0.0, "twin: past the overture Escape does nothing");
    walk.rig.key("\n");
    walk.step(0.05);
    assert!(walk.help().get_opened_time() >= 0.0 && sounded.get() == 1, "twin: Return presses the gift's key, which sounds");
}

/// The Collection's gift says why a sign-in stopped and lets one waiting be cancelled; twins, the wait shown before
/// its Cancel, and no note before The Lens DB refuses.
pub(crate) fn the_collection_s_gift_says_a_sign_in_stopped_and_cancels_one_waiting() {
    let fake = oni_tldb::fake::start();
    let opened = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let o = opened.clone();
    let site = fake.site.clone();
    let Some(walk) = Walk::with("kit", false, move |options| {
        options.tldb = oni_app::app::TldbSite::Simulated(site);
        options.browse = Box::new(move |url| o.borrow_mut().push(url.to_string()));
    }) else {
        return;
    };
    let kit = walk.shell.window.global::<oni_app::Kit>();
    let wait = std::time::Duration::from_secs(20);
    walk.step(3.0);
    walk.unwrap();
    walk.press("Next Gift");
    walk.step(1.0);
    walk.unwrap();
    walk.press("Connect The Lens DB");
    walk.rig.until("waiting", wait, || kit.get_link() == oni_app::KitLink::Waiting);
    walk.step(0.1);
    assert_eq!(common::placed(&walk.shell.window, Role::Text, "Finish in Your Browser").len(), 1, "twin: the wait shown");
    // Cancel pressed with the loop's jobs left to run, so the cancelled sign-in's outcome lands after the next Connect,
    // as on a slow machine: the new sign-in keeps its wait over it.
    let cancel = walk.key("Cancel").middle();
    let position = slint::LogicalPosition::new(cancel.0, cancel.1);
    walk.rig.window.dispatch_event(WindowEvent::PointerMoved { position });
    walk.rig.window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    walk.rig.window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    assert_eq!(kit.get_link(), oni_app::KitLink::Out, "cancelled at once");
    assert!(kit.get_note().is_empty(), "twin: no note before a refusal");
    std::thread::sleep(std::time::Duration::from_millis(500));
    walk.press("Connect The Lens DB");
    walk.rig.until("waiting again", wait, || kit.get_link() == oni_app::KitLink::Waiting);
    walk.step(0.1);
    assert_eq!(kit.get_link(), oni_app::KitLink::Waiting, "the cancelled sign-in's outcome lays nothing over the new one");
    let authorize = opened.borrow().last().cloned().expect("the browser opened");
    let back = fake.approve(&authorize, true);
    std::thread::spawn(move || crate::kit::follow(&back));
    walk.rig.until("refused", wait, || !kit.get_note().is_empty());
    walk.step(0.1);
    let note = kit.get_note();
    assert_eq!(common::placed(&walk.shell.window, Role::Text, &note).len(), 1, "the gift says why: {note}");
    assert_eq!(walk.page(), 2, "on the Collection's gift");
}
