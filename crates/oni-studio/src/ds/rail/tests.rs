use super::*;

fn ink(v: u32) -> Hsla {
    theme::hex(v).into()
}

#[test]
fn the_window_points_light_their_rails_and_knobs_in_white_and_black() {
    let looked = |id: &str| oni_params::get(id).and_then(|p| p.slider()).map(|k| look(k, false));
    let white = looked("lighting.white").unwrap();
    assert_eq!((white.fill, white.knob), (Fill::Ramp(c(theme::WHITE)), c(theme::WHITE)));
    let black = looked("lighting.black").unwrap();
    assert_eq!((black.fill, black.knob), (Fill::Ramp(c(theme::BLACK)), c(theme::BLACK)));
    assert_eq!(looked("channels.red-mid").unwrap().fill, Fill::Bipolar(c(theme::CHANNEL_CYAN), c(theme::CHANNEL_RED)));
    // Twin: Exposure lights its rail plainly, on the keycap's knob.
    let plain = looked("lighting.exposure").unwrap();
    assert_eq!((plain.fill, plain.knob), (Fill::Level, c(theme::KEYCAP)));
}

#[test]
fn a_knob_s_grips_turn_dark_on_a_light_cap() {
    assert!(lightness(c(theme::WHITE)) > theme::GRIP_TURN && lightness(c(theme::KEYCAP)) < theme::GRIP_TURN);
    assert!((lightness(c(theme::WHITE)) - 1.0).abs() < 1e-3 && lightness(c(theme::BLACK)).abs() < 1e-3);
    // The turn lies between two greys a step apart, where OKLab puts the middle of the eye's scale.
    assert!(lightness(ink(0x888888ff)) > theme::GRIP_TURN && lightness(ink(0x777777ff)) < theme::GRIP_TURN);
    // Twin: read in linear light, a light grey's grips would stay white on it.
    let linear = ((0xbb as f32 / 255.0 + 0.055) / 1.055).powf(2.4);
    assert!(linear < theme::GRIP_TURN && lightness(ink(0xbbbbbbff)) > theme::GRIP_TURN);
}

#[test]
fn a_rail_of_hues_is_told_from_a_grey_one() {
    for v in [theme::CHANNEL_RED, theme::CHANNEL_GREEN, theme::CHANNEL_BLUE, theme::CHANNEL_CYAN, theme::CHANNEL_MAGENTA, theme::CHANNEL_YELLOW] {
        assert!(hued(c(v)), "{v:?} is a hue");
    }
    for v in [theme::WHITE.dark, theme::BLACK.dark, 0x808080ff, 0x8c8080ff] {
        assert!(!hued(ink(v)), "{v:08x} is a grey");
    }
    // Twin: any difference between the channels would call a barely warm grey a hue.
    let Rgba { r, b, .. } = ink(0x8c8080ff).into();
    assert!(r - b > 0.0);
}

#[test]
fn a_rail_s_hues_clear_toward_its_middle_in_proportion() {
    let (black, white) = (c(theme::BLACK), c(theme::WHITE));
    let near: Rgba = mix(black, white, theme::HUE_REACH).into();
    assert!((near.r - theme::HUE_REACH).abs() < 1e-3, "a third in, the low end still leads: {near:?}");
    // Twin: the mix read the other way would put the high end there.
    assert!((near.r - (1.0 - theme::HUE_REACH)).abs() > 0.1);
}

#[test]
fn the_knob_grows_in_whole_points() {
    let sizes: Vec<(f32, f32)> = (0..=110).map(|i| {
        let grow = (theme::KNOB_GROW * i as f32 / 100.0).round();
        (theme::KNOB_WIDTH + 2.0 * grow, theme::SLIDER_HEIGHT + 2.0 * grow)
    }).collect();
    assert!(sizes.iter().all(|(w, h)| w.fract() == 0.0 && h.fract() == 0.0));
    assert_eq!((sizes[0], sizes[100]), ((theme::KNOB_WIDTH, theme::SLIDER_HEIGHT), (24.0, 30.0)));
    // Twin: the grow unrounded lays a fraction mid-way.
    assert_ne!((theme::KNOB_GROW * 0.37).fract(), 0.0);
}

#[test]
fn a_knob_springs_to_a_value_from_elsewhere_and_stands_under_the_hand() {
    let t0 = Instant::now();
    motion::hold(Some(t0));
    assert_eq!(knob_at("test-knob", 0.2, false).at, 0.2, "first drawn, it stands where it is");
    let sprung = knob_at("test-knob", 0.8, false);
    assert!(sprung.moving && sprung.at == 0.2, "a value from elsewhere sets it off from where it shows");
    motion::hold(Some(t0 + Duration::from_millis(100)));
    let midway = knob_at("test-knob", 0.8, false).at;
    assert!(midway > 0.2 && midway < 0.8, "midway: {midway}");
    // Twin: the hand's value stands at once.
    assert_eq!(knob_at("test-knob", 0.5, true).at, 0.5);
    knob_at("test-knob", 0.9, false);
    place_all();
    assert_eq!(knob_at("test-knob", 0.1, false).at, 0.1, "a photo opened lays it at once");
    motion::hold(None);
}

#[test]
fn a_scroll_or_a_key_stirs_its_slider_a_settle_long() {
    let t0 = Instant::now();
    motion::hold(Some(t0));
    stir("test-stir", true);
    assert_eq!(stirred("test-stir"), Some(true));
    motion::hold(Some(t0 + motion::SETTLE.full()));
    assert_eq!(stirred("test-stir"), None, "a settle later it rests");
    // Twin: a slider never stirred reads none at once.
    assert_eq!(stirred("test-never"), None);
    motion::hold(None);
}

#[test]
fn a_hand_on_its_block_brings_a_rail_s_hues_out() {
    let near = Look { near: true, ..Look::default() };
    assert!(vivid("test-near", near, false), "the hand on the block lights the rail's hues");
    // Twin: no hand on the block nor on the rail, the hues rest faint.
    assert!(!vivid("test-near", Look::default(), false));
}
