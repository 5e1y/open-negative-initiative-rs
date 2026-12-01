//! `KeycapPress` on the headless window: a tap holds the cap down `KeycapStyle.minHold`, 0.14 s, however short,
//! a press held longer lifts at its release, and a legend keeps its width as the cap sinks (drawn by FemtoVG).

use oni_app::KeyProbe;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
use std::time::Duration;

use crate::common;

pub(crate) fn a_tap_holds_the_cap_down_its_floor_and_a_long_press_lifts_at_once() {
    let rig = common::rig();
    let probe = KeyProbe::new().unwrap();
    oni_app::keycaps::serve(&probe);
    rig.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    rig.window.set_size(PhysicalSize::new(200, 120));
    probe.show().unwrap();
    rig.settle();
    rig.shot("keycap");
    let at = LogicalPosition::new(probe.get_key_x(), probe.get_key_y());
    let press = || {
        rig.window.dispatch_event(WindowEvent::PointerMoved { position: at });
        rig.window.dispatch_event(WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
        rig.pump();
    };
    let release = || {
        rig.window.dispatch_event(WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
        rig.pump();
    };
    assert!(!probe.get_key_down());
    press();
    assert!(probe.get_key_down(), "the press takes the cap down");
    release();
    assert!(probe.get_key_down(), "a tap leaves it down");
    std::thread::sleep(Duration::from_millis(80));
    rig.pump();
    assert!(probe.get_key_down(), "still inside the floor");
    std::thread::sleep(Duration::from_millis(120));
    rig.pump();
    assert!(!probe.get_key_down(), "lifted once 0.14 s have passed");
    // Twin: a press held past the floor lifts at its release.
    press();
    std::thread::sleep(Duration::from_millis(250));
    rig.pump();
    release();
    assert!(!probe.get_key_down());
}

/// The first and last columns of the key's legend, the one light ink on its dark face.
fn legend(pixels: &[u8], width: usize) -> (usize, usize) {
    let columns = pixels.chunks(4).enumerate().filter(|(_, p)| p[..3].iter().all(|&v| v > 150)).map(|(i, _)| i % width);
    columns.fold((usize::MAX, 0), |(first, last), x| (first.min(x), last.max(x)))
}

/// Drawn by the app's own renderer, which shrinks letters already drawn rather than set them smaller: a legend
/// keeps its width as the hand sinks its cap and as a press takes it down.
pub(crate) fn a_legend_keeps_its_width_under_the_hand_and_the_press() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the legend's width is not exercised"),
    };
    let studio = common::studio::Studio::open(&gpu);
    let probe = KeyProbe::new().unwrap();
    oni_app::keycaps::serve(&probe);
    probe.set_word("PREPARE THE WHOLE ROLL".into());
    studio.window().dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 3.0 });
    studio.window().set_size(PhysicalSize::new(900, 360));
    probe.show().unwrap();
    studio.settle();
    let shown = || {
        studio.settle();
        let (width, _, pixels) = studio.grab();
        (legend(&pixels, width as usize), pixels, width as usize)
    };
    let (rest, pixels, width) = shown();
    assert!(rest.1 > rest.0 + 300, "the legend found: {rest:?}");
    let position = LogicalPosition::new(probe.get_key_x(), probe.get_key_y());
    studio.window().dispatch_event(WindowEvent::PointerMoved { position });
    let (hovered, _, _) = shown();
    studio.window().dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    let (pressed, sunk, _) = shown();
    assert!(probe.get_key_down() && sunk != pixels, "the cap itself goes down");
    println!("the legend's columns at rest, under the hand, pressed: {rest:?} {hovered:?} {pressed:?}");
    let same = |a: (usize, usize), b: (usize, usize)| a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1;
    assert!(same(rest, hovered) && same(rest, pressed), "{rest:?} {hovered:?} {pressed:?}");
    // Twin: the same picture a hover's 1.25 % narrower is seen.
    let middle = (rest.0 + rest.1) / 2;
    let narrowed: Vec<u8> = (0..pixels.len() / 4)
        .flat_map(|i| {
            let from = middle as f64 + ((i % width) as f64 - middle as f64) / 0.9875;
            let at = i / width * width + (from.round().max(0.0) as usize).min(width - 1);
            pixels[at * 4..at * 4 + 4].to_vec()
        })
        .collect();
    assert!(!same(rest, legend(&narrowed, width)), "{:?}", legend(&narrowed, width));
}
