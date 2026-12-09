//! The editing model, headless, that the desktop interface and the phone remote both drive: the
//! open frame's store and commands, undo, paste, presets, roll-wide gestures and the phone link.

pub mod auto;
pub mod balance;
pub mod command;
pub mod compare;
pub use oni_settings::fields;
pub mod knob;
pub mod parameters;
pub mod preset_parameters;
pub mod presets;
pub mod store;
pub mod versions;

pub use command::{Command, Each};
pub use fields::{Family, Field, FieldSet};
pub use knob::{Channel, Handle, Knob};
pub use store::{Applied, Archive, EditorStore, PasteCheck};
