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

/// The shipped mask, none yet chosen, or a loaded one, laid at once so no other is kept for the switch.
pub fn chose(flat: &FlatField, line: MaskLine) -> FlatField {
    let mut next = FlatField { kept: None, ..flat.clone() };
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

/// The switch alone: off lays no mask and keeps the one laid, the shipped one included, on lays it again, a loaded one
/// by its id or one yet to choose where none was kept; the amount and colour stay as dialled.
pub fn toggled(flat: &FlatField, on: bool) -> FlatField {
    match (on, flat.mask) {
        (false, FlatFieldMask::None) | (true, FlatFieldMask::ValoiEasy35V1 | FlatFieldMask::Custom) => flat.clone(),
        (false, laid) => FlatField { mask: FlatFieldMask::None, kept: Some(laid), ..flat.clone() },
        (true, FlatFieldMask::None) => FlatField { mask: flat.kept.unwrap_or(FlatFieldMask::Custom), kept: None, ..flat.clone() },
    }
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
    fn off_keeps_the_mask_chosen_and_on_lays_it_again_as_it_was() {
        let dialled = FlatField { mask: FlatFieldMask::Custom, custom: Some("abc".into()), amount: 0.4, temperature: 0.3, tint: -0.2, kept: None };
        let off = toggled(&dialled, false);
        let kept = FlatField { mask: FlatFieldMask::None, kept: Some(FlatFieldMask::Custom), ..dialled.clone() };
        assert_eq!(off, kept, "off touches nothing but the switch, the mask laid kept");
        assert!(off.is_neutral(), "off renders no mask");
        assert_eq!(toggled(&off, true), dialled, "on lays the mask kept, its amount and colour with it");
        assert_eq!(chosen(&toggled(&off, true)), MaskLine::Custom("abc".into()));
        // Twin: the mask forgotten on the way back, its id and amount dropped, is not what on lays.
        let forgotten = FlatField { custom: None, amount: 1.0, ..dialled.clone() };
        assert_ne!(toggled(&off, true), forgotten);
        let never = toggled(&FlatField::default(), true);
        assert_eq!((never.mask, never.custom.as_deref()), (FlatFieldMask::Custom, None), "with none kept, one is yet to choose");
        let shipped = FlatField { mask: FlatFieldMask::ValoiEasy35V1, ..dialled.clone() };
        assert_eq!(toggled(&shipped, true), shipped, "on over a mask laid changes nothing");
        assert_eq!(toggled(&toggled(&off, false), true), dialled, "off twice keeps the mask laid");
    }

    /// The shipped mask, which the picker offers only while it is laid, comes back on as it went off, through the stored
    /// form too; twin: a choice lays its own mask and keeps none for the switch.
    #[test]
    fn the_shipped_mask_switched_off_is_laid_again_on_even_stored() {
        let shipped = FlatField { mask: FlatFieldMask::ValoiEasy35V1, custom: Some("abc".into()), amount: 0.6, ..FlatField::default() };
        let off = toggled(&shipped, false);
        assert!(off.is_neutral() && !mask_options(&off, &[]).iter().any(|(l, _)| *l == MaskLine::Shipped), "off lays and offers no shipped mask");
        let stored: FlatField = serde_json::from_value(serde_json::to_value(&off).unwrap()).unwrap();
        assert_eq!(serde_json::to_value(&off).unwrap()["kept"], "Valoi Easy35 V1");
        assert_eq!(toggled(&stored, true), shipped, "on lays the shipped mask again, not the loaded one its id names");
        assert_ne!(toggled(&stored, true).mask, FlatFieldMask::Custom);
        let read: FlatField = serde_json::from_str(r#"{"mask": "None", "custom": "abc", "amount": 1.0, "temperature": 0.0, "tint": 0.0}"#).unwrap();
        assert_eq!((toggled(&read, true).mask, chosen(&toggled(&read, true))), (FlatFieldMask::Custom, MaskLine::Custom("abc".into())), "an earlier off keeps its id");
        let picked = chose(&off, MaskLine::Custom("rig".into()));
        assert_eq!((picked.mask, picked.kept), (FlatFieldMask::Custom, None));
        assert_eq!(toggled(&toggled(&picked, false), true), picked, "the mask picked is the one the switch lays again");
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
