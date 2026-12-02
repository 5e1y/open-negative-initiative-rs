//! The balance's choices as the window's tabs place them.

use oni_core::balance::Auto;

/// A balance's place on the Colour block's Auto White Balance tabs.
pub fn segment(auto: Auto) -> i32 {
    Auto::ALL.iter().position(|a| *a == auto).unwrap() as i32
}

/// A balance's place on Settings' Auto White Balance tabs, Off first.
pub fn settings_balance(auto: Auto) -> i32 {
    1 + segment(auto)
}
