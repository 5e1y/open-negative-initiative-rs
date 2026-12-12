//! A slider's tokens, a switch's and a job's progress bar's: their rails' fills and relief, the knob, and the hues they
//! are lit in.

use super::Colour;

pub const SLIDER_HEIGHT: f32 = 26.0;
pub const TRACK_HEIGHT: f32 = 8.0;
/// A slider's knob, and a switch's.
pub const KNOB_WIDTH: f32 = 20.0;
/// A slider's rail and its fill up to the value.
pub const RAIL: Colour = Colour::new(0xffffff5d, 0x00000021);
pub const RAIL_LIT: Colour = Colour::new(0xffffff73, 0x00000047);
/// A slider's track sunk in the panel: its edge, and the well's lower lip, lit in dark and none in light where a white
/// rim vanishes on the panel.
pub const TRACK_EDGE: Colour = Colour::new(0x00000066, 0x00000014);
pub const WELL_LIP: (Colour, Colour) = (Colour::new(0xffffff29, 0xffffff00), Colour::new(0xffffff0a, 0xffffff00));
/// The shade in a rail's hollow under the hand, as black's opacity in dark and in light, and the share of it and of the
/// knob's edge left at rest, so a panel of sliders reads calm.
pub const RAIL_SHADE: (f32, f32) = (0.25, 0.1);
pub const RELIEF_AT_REST: f32 = 0.5;
/// A ramp's tint from its left end to the knob, as opacities; a rail of hues at rest, its ends that opaque and clear
/// `HUE_REACH` in; the HSV saturation past which an end counts as a hue.
pub const RAMP: (f32, f32) = (0.45, 0.9);
pub const HUE_REST: f32 = 0.2;
pub const HUE_REACH: f32 = 0.3;
pub const HUED: f32 = 0.2;
/// Brushed metal's dark edges and light middle.
pub const METAL: (Colour, Colour) = (Colour::fixed(0x8c8c8cff), Colour::fixed(0xebebebff));
/// The rest's tick and a level's, shorter and half its ink.
pub const TICKS: (f32, f32) = (12.0, 6.0);
pub const NOTCH_INK: Colour = Colour::new(0xffffff46, 0x00000054);
/// The knob's corner; its black edge's opacity in dark and in light; its grips' length, and their ink on a dark cap and
/// on a light one, past OKLab lightness `GRIP_TURN`.
pub const KNOB_RADIUS: f32 = 5.0;
pub const KNOB_EDGE: (f32, f32) = (1.0, 0.6);
pub const GRIP: f32 = 12.0;
pub const GRIP_INK: (Colour, Colour) = (Colour::fixed(0xffffffff), Colour::fixed(0x1f1f1fff));
pub const GRIP_TURN: f32 = 0.6;
/// The channels' hues and their complements, the system's own in each appearance; white and black, the same in both.
pub const CHANNEL_RED: Colour = Colour::new(0xff453aff, 0xff3b30ff);
pub const CHANNEL_GREEN: Colour = Colour::new(0x30d158ff, 0x34c759ff);
pub const CHANNEL_BLUE: Colour = super::ACCENT;
pub const CHANNEL_CYAN: Colour = Colour::new(0x64d2ffff, 0x32ade6ff);
pub const CHANNEL_MAGENTA: Colour = Colour::fixed(0xff00ffff);
pub const CHANNEL_YELLOW: Colour = Colour::new(0xffd60aff, 0xffcc00ff);
pub const WHITE: Colour = Colour::fixed(0xffffffff);
pub const BLACK: Colour = Colour::fixed(0x000000ff);
/// A slider's `−` and `+` keycaps: their corner and their sign.
pub const NUDGE_RADIUS: f32 = 6.0;
pub const NUDGE_GLYPH: f32 = 12.0;
/// How far a switch's knob travels; the lamp it uncovers while off, and the slot it lights while on, as a latching
/// key's lamp.
pub const SWITCH_TRAVEL: f32 = 24.0;
pub const LAMP: f32 = 6.0;
pub const LCD_INK: Colour = Colour::fixed(0xedededff);
/// A switch's slot, sunk to the canvas, and how far a knob grows each side under the hand.
pub const SWITCH_SLOT: f32 = 14.0;
pub const KNOB_GROW: f32 = 2.0;
/// A job's progress: its track's thickness, and the share of it a segment sweeps while no count is known; a track
/// standing alone in a picture still drawn, as wide.
pub const PROGRESS_HEIGHT: f32 = 3.0;
pub const PROGRESS_SEGMENT: f32 = 0.25;
pub const PROGRESS_WIDTH: f32 = 48.0;
/// An editor's recessed plot: its quarter lines, and each handle's place marked over it, dashed this long and apart;
/// white on the readout's dark glass, black on its light ground.
pub const PLOT_GRID: Colour = Colour::new(0xffffff1f, 0x0000001f);
pub const MARKER: Colour = Colour::new(0xffffff77, 0x00000077);
pub const MARKER_DASH: f32 = 3.0;
