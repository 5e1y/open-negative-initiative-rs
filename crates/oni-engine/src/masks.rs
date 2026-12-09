//! A flat-field mask as the hand picks it: none, the shipped one, or one loaded, and a loaded one's picture.

use crate::flat_fields::{Entry, Picture};
use crate::render::{self, Shared};
use oni_i18n::tr;
use oni_settings::frame::{FlatField, FlatFieldMask};
use std::path::Path;

/// What a line of the mask picker chooses.
#[derive(Clone, Debug, PartialEq)]
pub enum MaskLine {
    None,
    Shipped,
    Custom(String),
}

/// None, the shipped mask while it is the frame's, a missing one, then each loaded.
pub fn mask_options(flat: &FlatField, entries: &[Entry]) -> Vec<(MaskLine, String)> {
    let mut list = vec![(MaskLine::None, tr("None selected").to_string())];
    if flat.mask == FlatFieldMask::ValoiEasy35V1 {
        list.push((MaskLine::Shipped, "Valoi 35v1".to_string()));
    } else if let Some(id) = flat.custom.as_ref().filter(|id| !entries.iter().any(|e| &e.id == *id)) {
        list.push((MaskLine::Custom(id.clone()), tr("Missing mask").to_string()));
    }
    list.extend(entries.iter().map(|e| (MaskLine::Custom(e.id.clone()), e.name.clone())));
    list
}

pub fn chosen(flat: &FlatField) -> MaskLine {
    match (flat.mask, &flat.custom) {
        (FlatFieldMask::ValoiEasy35V1, _) => MaskLine::Shipped,
        (_, Some(id)) => MaskLine::Custom(id.clone()),
        _ => MaskLine::None,
    }
}

/// The shipped mask, none yet chosen, or a loaded one.
pub fn chose(flat: &FlatField, line: MaskLine) -> FlatField {
    let mut next = flat.clone();
    match line {
        MaskLine::Shipped => next.mask = FlatFieldMask::ValoiEasy35V1,
        MaskLine::None => {
            next.mask = FlatFieldMask::Custom;
            next.custom = None;
        }
        MaskLine::Custom(id) => {
            next.mask = FlatFieldMask::Custom;
            next.custom = Some(id);
        }
    }
    next
}

/// On takes a custom mask yet to be chosen at the whole amount; off keeps the rest.
pub fn toggled(flat: &FlatField, on: bool) -> FlatField {
    let mut next = flat.clone();
    if on {
        next.mask = FlatFieldMask::Custom;
        next.custom = None;
        next.amount = FlatField::default().amount;
    } else {
        next.mask = FlatFieldMask::None;
    }
    next
}

/// The mask's decode, through the photographs' own path and the reading its sidecar asks for.
pub fn picture(engine: &Shared, path: &Path) -> Option<Picture> {
    let decoded = render::decode(path, render::sidecar_reading(path)).ok()?;
    let linear = engine.lock().ok()?.preview_pixels(decoded).ok()?;
    Some((linear.width, linear.height, linear.pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toggle_takes_a_mask_to_choose_at_the_whole_amount_and_off_keeps_the_rest() {
        let dialled = FlatField { mask: FlatFieldMask::ValoiEasy35V1, custom: Some("abc".into()), amount: 0.4, temperature: 0.3, tint: -0.2 };
        let on = toggled(&dialled, true);
        assert_eq!((on.mask, on.custom.as_deref(), on.amount), (FlatFieldMask::Custom, None, 1.0));
        assert_eq!((on.temperature, on.tint), (0.3, -0.2), "the colour stays as the hand left it");
        let off = toggled(&dialled, false);
        assert_eq!(off, FlatField { mask: FlatFieldMask::None, ..dialled.clone() }, "twin: off touches nothing else");
    }

    #[test]
    fn the_picker_lists_the_shipped_mask_only_while_it_is_the_frames_and_names_a_missing_one() {
        let entries = vec![Entry { id: "a1".into(), name: "Rig".into(), per_channel: None }];
        let titles = |f: &FlatField| mask_options(f, &entries).into_iter().map(|(_, t)| t).collect::<Vec<_>>();
        assert_eq!(titles(&FlatField::default()), ["None selected", "Rig"]);
        assert_eq!(titles(&FlatField { mask: FlatFieldMask::ValoiEasy35V1, ..FlatField::default() }), ["None selected", "Valoi 35v1", "Rig"]);
        let gone = FlatField { mask: FlatFieldMask::Custom, custom: Some("zz".into()), ..FlatField::default() };
        assert_eq!(titles(&gone), ["None selected", "Missing mask", "Rig"]);
        // Twin: a mask held in the library is listed once, under its own name.
        let held = FlatField { mask: FlatFieldMask::Custom, custom: Some("a1".into()), ..FlatField::default() };
        assert_eq!(titles(&held), ["None selected", "Rig"]);
        assert_eq!(chosen(&held), MaskLine::Custom("a1".into()));
    }
}
