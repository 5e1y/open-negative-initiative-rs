//! `AutoBalanceChoice`'s rule: when a press over several frames asks for a strategy; the words it
//! shows are the app's, translated there.

use oni_core::balance::Strategy;

pub const STRATEGIES: [Strategy; 2] = [Strategy::Each, Strategy::Average];

pub fn asks_choice(target_count: usize) -> bool {
    target_count > 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_several_frames_ask_a_strategy() {
        assert!(asks_choice(2) && asks_choice(12));
        // Twin: one frame asks nothing.
        assert!(!asks_choice(1));
    }
}
