//! A channel's window: the handles of its levels, read and moved.

use super::{Channel, Handle};
use oni_settings::PipelineSettings;
use oni_settings::levels::Levels;

pub(super) fn handle(l: &Levels, h: Handle) -> f32 {
    match h {
        Handle::Black => l.black,
        Handle::Shadows => l.shadows,
        Handle::Mid => l.mid,
        Handle::Highlights => l.highlights,
        Handle::White => l.white,
    }
}

/// The ends through their setters, which keep the black under the white.
pub(super) fn set_handle(l: &mut Levels, h: Handle, v: f32) {
    match h {
        Handle::Black => l.set_black(v),
        Handle::Shadows => l.shadows = v,
        Handle::Mid => l.mid = v,
        Handle::Highlights => l.highlights = v,
        Handle::White => l.set_white(v),
    }
}

pub(super) fn levels(s: &PipelineSettings, c: Channel) -> &Levels {
    match c {
        Channel::Red => &s.levels.red,
        Channel::Green => &s.levels.green,
        Channel::Blue => &s.levels.blue,
    }
}

pub(super) fn levels_mut(s: &mut PipelineSettings, c: Channel) -> &mut Levels {
    match c {
        Channel::Red => &mut s.levels.red,
        Channel::Green => &mut s.levels.green,
        Channel::Blue => &mut s.levels.blue,
    }
}
