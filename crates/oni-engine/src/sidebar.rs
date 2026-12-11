//! The library column's trees laid by hand: photos as names, two thumbnails a line or one, folders, rolls and projects
//! keeping their rows; where the column scrolls to show a row, and the open row held under its top.

use std::ops::Range;

/// How a tree shows its photos, kept per mode under `sidebarLayout.<mode>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    List,
    Pairs,
    Singles,
}

/// The editor's tree's layout and the gallery's projects', in the preferences.
pub const EDITOR_KEY: &str = "sidebarLayout.editor";
pub const GALLERY_KEY: &str = "sidebarLayout.gallery";

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::List, Layout::Pairs, Layout::Singles];

    /// Photos a line; none draws them as names.
    pub fn columns(self) -> usize {
        match self {
            Layout::List => 0,
            Layout::Pairs => 2,
            Layout::Singles => 1,
        }
    }

    /// The stored word.
    pub fn key(self) -> &'static str {
        match self {
            Layout::List => "list",
            Layout::Pairs => "pairs",
            Layout::Singles => "singles",
        }
    }

    pub fn of_key(key: &str) -> Option<Layout> {
        Layout::ALL.into_iter().find(|l| l.key() == key)
    }
}

/// The design system's lengths the layout reads, in points: a name row's height, the small and tiny spaces, and the
/// caption under a thumbnail.
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub row: f32,
    pub small: f32,
    pub tiny: f32,
    pub caption: f32,
}

/// A row's place in the column, in points from its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A thumbnail's width over its height.
const PHOTO_RATIO: f32 = 3.0 / 2.0;

/// A photo shares its line with its neighbours at the same depth, up to `columns`, the line spanning the width as any
/// other row does, so their edges line up; the frames and the whole height.
pub fn frames(photo: &[bool], depth: &[usize], width: f32, columns: usize, m: Metrics) -> (Vec<Frame>, f32) {
    let across = columns.max(1);
    let cell = ((width - (across - 1) as f32 * m.small) / across as f32).max(1.0);
    let line = cell / PHOTO_RATIO + m.tiny + m.caption + m.small;
    let mut frames = vec![Frame { x: 0.0, y: 0.0, width: 0.0, height: 0.0 }; photo.len()];
    let mut y = m.small;
    let mut i = 0;
    while i < photo.len() {
        if photo[i] && columns > 0 {
            let mut slot = 0;
            while slot < across && i < photo.len() && photo[i] && (slot == 0 || depth[i] == depth[i - 1]) {
                frames[i] = Frame { x: slot as f32 * (cell + m.small), y, width: cell, height: line };
                slot += 1;
                i += 1;
            }
            y += line;
        } else {
            frames[i] = Frame { x: 0.0, y, width, height: m.row };
            y += m.row;
            i += 1;
        }
    }
    (frames, m.row.max(y + m.small))
}

/// The scroll that centres `frame` in a view `height` tall, held inside the column.
pub fn centred(frame: Frame, height: f32, total: f32) -> f32 {
    (frame.y - height / 2.0 + frame.height / 2.0).clamp(0.0, (total - height).max(0.0))
}

/// A scroll held inside a column `total` tall seen through a view `height` tall.
pub fn clamped(top: f32, height: f32, total: f32) -> f32 {
    top.clamp(0.0, (total - height).max(0.0))
}

/// The rows made: those within one view above the view and two below it; all of them before the column has a size.
pub fn near(frames: &[Frame], top: f32, height: f32) -> Range<usize> {
    if height <= 0.0 {
        return 0..frames.len();
    }
    let start = frames.partition_point(|f| f.y + f.height <= top - height);
    let end = frames.partition_point(|f| f.y < top + 2.0 * height);
    start..end.max(start)
}

/// The open row whose children pass under the column's top, held there, and how far the row after its children pushes
/// it up (zero or less); none while it is in view.
pub fn pinned(top: f32, frames: &[Frame], total: f32, depths: &[usize], open: &[bool], row: f32) -> Option<(usize, f32)> {
    let first = frames.partition_point(|f| f.y + f.height <= top);
    if first >= frames.len() {
        return None;
    }
    let mut depth = depths[first];
    for i in (0..=first).rev() {
        if open[i] && (depths[i] < depth || i == first) {
            if frames[i].y >= top {
                return None;
            }
            let end = (i + 1..depths.len()).find(|&e| depths[e] <= depths[i]).unwrap_or(depths.len());
            let next = frames.get(end).map_or(total, |f| f.y);
            return Some((i, (next - top - row).min(0.0)));
        }
        depth = depth.min(depths[i]);
    }
    None
}

/// A long name's last characters, which never elide, and the length from which a name is cut at all.
const KEPT_END: usize = 8;
const CUT_FROM: usize = 2 * KEPT_END;

/// A long name's head, which elides, and its last characters, which never do, so names alike up to their end stay
/// apart; a short one whole, with no end apart. A mark joining a letter stays with it.
pub fn split_end(name: &str) -> (String, String) {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() < CUT_FROM {
        return (name.to_owned(), String::new());
    }
    let mut cut = chars.len() - KEPT_END;
    while cut > 0 && is_joining(chars[cut]) {
        cut -= 1;
    }
    (chars[..cut].iter().collect(), chars[cut..].iter().collect())
}

/// The combining marks a decomposed name carries after its letter, `É` as `E` and U+0301.
fn is_joining(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

#[cfg(test)]
mod tests;
