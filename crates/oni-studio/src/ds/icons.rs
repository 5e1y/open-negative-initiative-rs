//! The interface's icons, ONI's own SVGs (`assets/icons`) built into the binary, served to GPUI's `svg()` under `icons/`.

use crate::ds::theme;
use gpui::{AssetSource, SharedString, Styled, Svg, svg};
use crate::ds::theme::px;
use std::borrow::Cow;

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        const ICONS: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../../../../assets/icons/", $name, ".svg")))),*];
    };
}

icons![
    "archive", "archive-open", "arrow-collapse", "arrow-down", "arrow-expand", "arrow-expand-vertical", "arrow-left",
    "arrow-right", "arrow-up", "arrow-up-right", "bandage", "bug", "camera-rangefinder", "check", "chevron-down",
    "chevron-left", "chevron-right", "copy", "crop", "cross", "download", "film", "film-roll", "folder",
    "folder-open", "folder-plus", "folder-search", "gear", "hatch", "history", "layout-grid", "list", "menu-left",
    "menu-right", "minus", "mirror", "mirror-vertical", "more-horiz", "offline", "oni-logo", "oni-mark",
    "orthographic-view", "paste", "pause", "pencil", "phone", "pin", "pipette", "play", "plus", "question", "redo",
    "rotate-90", "search", "share-ios", "sliders-horizontal", "speed", "square-rounded", "star", "sticky-note",
    "target", "tldb-blades", "tldb-disc", "trash", "undo", "warning",
];

/// The icons by path, `icons/<name>.svg`.
pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let name = path.strip_prefix("icons/").and_then(|p| p.strip_suffix(".svg"));
        Ok(name.and_then(|n| ICONS.iter().find(|(k, _)| *k == n)).map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let all = ICONS.iter().map(|(n, _)| SharedString::from(format!("icons/{n}.svg")));
        Ok(all.filter(|p| p.starts_with(path)).collect())
    }
}

/// The icon `name`, `size` points square, drawn in `colour`.
pub fn icon(name: &str, size: f32, colour: u32) -> Svg {
    svg().path(format!("icons/{name}.svg")).size(px(size)).flex_none().text_color(theme::c(colour))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_loads_by_its_path_and_no_other_name_does() {
        assert!(ICONS.len() > 60);
        for (name, _) in ICONS {
            assert!(Icons.load(&format!("icons/{name}.svg")).unwrap().is_some_and(|b| b.starts_with(b"<")), "{name}");
        }
        // Twin: a name no file holds, or one outside the folder, loads nothing.
        assert!(Icons.load("icons/nothing.svg").unwrap().is_none());
        assert!(Icons.load("pencil.svg").unwrap().is_none());
    }
}
