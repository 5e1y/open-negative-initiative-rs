//! What a field tells the view holding it.

use crate::ds::text_field::Field;
use gpui::EventEmitter;

/// The text a field committed, which differs from what it held.
pub struct Committed(pub String);

impl EventEmitter<Committed> for Field {}

/// The text as a hand changes it, before any commit: a search follows it as it rests.
pub struct Edited(pub String);

impl EventEmitter<Edited> for Field {}

/// Escape pressed: the text held laid back, the field let go.
pub struct Reverted;

impl EventEmitter<Reverted> for Field {}
