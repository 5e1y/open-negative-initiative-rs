//! A slider's tokens, a switch's and a job's progress bar's: their rails' fills and relief, the knob, and the hues they
//! are lit in.

pub const SLIDER_HEIGHT: f32 = 26.0;
pub const TRACK_HEIGHT: f32 = 8.0;
/// A slider's knob, and a switch's.
pub const KNOB_WIDTH: f32 = 20.0;
/// A slider's rail and its fill up to the value.
pub const RAIL: u32 = 0xffffff5d;
pub const RAIL_LIT: u32 = 0xffffff73;
/// A slider's track sunk in the panel: its edge, and the well's lit lower lip.
pub const TRACK_EDGE: u32 = 0x00000066;
pub const WELL_LIP: (u32, u32) = (0xffffff29, 0xffffff0a);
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
pub const METAL: (u32, u32) = (0x8c8c8cff, 0xebebebff);
/// The rest's tick and a level's, shorter and half its ink.
pub const TICKS: (f32, f32) = (12.0, 6.0);
pub const NOTCH_INK: u32 = 0xffffff46;
/// The knob's corner; its black edge's opacity in dark and in light; its grips' length, and their ink on a dark cap and
/// on a light one, past OKLab lightness `GRIP_TURN`.
pub const KNOB_RADIUS: f32 = 5.0;
pub const KNOB_EDGE: (f32, f32) = (1.0, 0.6);
pub const GRIP: f32 = 12.0;
pub const GRIP_INK: (u32, u32) = (0xffffffff, 0x1f1f1fff);
pub const GRIP_TURN: f32 = 0.6;
/// The channels' hues and their complements, the system's own in each appearance; white and black, the same in both.
pub const CHANNEL_RED: u32 = 0xff453aff;
pub const CHANNEL_GREEN: u32 = 0x30d158ff;
pub const CHANNEL_BLUE: u32 = super::ACCENT;
pub const CHANNEL_CYAN: u32 = 0x64d2ffff;
pub const CHANNEL_MAGENTA: u32 = 0xff00ffff;
pub const CHANNEL_YELLOW: u32 = 0xffd60aff;
pub const WHITE: u32 = 0xffffffff;
pub const BLACK: u32 = 0x000000ff;
/// A slider's `−` and `+` keycaps: their corner and their sign.
pub const NUDGE_RADIUS: f32 = 6.0;
pub const NUDGE_GLYPH: f32 = 12.0;
/// How far a switch's knob travels; the lamp it uncovers while off, and the slot it lights while on, as a latching
/// key's lamp.
pub const SWITCH_TRAVEL: f32 = 24.0;
pub const LAMP: f32 = 6.0;
pub const LCD_INK: u32 = 0xedededff;
/// A switch's slot, sunk to the canvas, and how far a knob grows each side under the hand.
pub const SWITCH_SLOT: f32 = 14.0;
pub const KNOB_GROW: f32 = 2.0;
/// A job's progress: its track's thickness, and the share of it a segment sweeps while no count is known.
pub const PROGRESS_HEIGHT: f32 = 3.0;
pub const PROGRESS_SEGMENT: f32 = 0.25;
/// An editor's recessed plot: its quarter lines, and each handle's place marked over it, dashed this long and apart.
pub const PLOT_GRID: u32 = 0xffffff1f;
pub const MARKER: u32 = 0xffffff77;
pub const MARKER_DASH: f32 = 3.0;
