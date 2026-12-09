//! A panel block's fold remembered per title under `sectionFold.<title>`: "folded" or "open" once the hand has folded
//! the block, absent for the block's own default.

pub const PREFIX: &str = "sectionFold.";

/// An empty or absent value is the default; any other but "folded" is open.
pub fn folded(stored: Option<&str>, by_default: bool) -> bool {
    match stored {
        None | Some("") => by_default,
        Some(value) => value == "folded",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_fold_wins_over_the_default_and_an_empty_one_leaves_it() {
        assert!(folded(None, true) && !folded(None, false));
        assert!(folded(Some(""), true), "empty is the default");
        assert!(folded(Some("folded"), false));
        assert!(!folded(Some("open"), true));
        assert!(!folded(Some("anything"), true), "twin: only \"folded\" folds");
    }
}
