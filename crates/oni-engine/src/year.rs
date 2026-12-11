//! The year on film's calendar and the words every card carries.

/// `@AppStorage("wrappedShownYear")`: December offers the year once.
pub const SHOWN_YEAR_KEY: &str = "wrappedShownYear";
/// What a posted card is tagged with, and the account it names: on every card, in every language.
pub const HASHTAG: &str = "#madewithoni";
pub const ACCOUNT: &str = "@open.negative.initiative";

/// Whether December's offer is still to make: in December, for a year not shown yet.
pub fn offer_due((year, month): (i32, u32), shown: i64) -> bool {
    month == 12 && shown < i64::from(year)
}

/// The year "Show My Year on Film" tells: the one under way, or in January the one just ended.
pub fn told_year((year, month): (i32, u32)) -> i32 {
    if month == 1 { year - 1 } else { year }
}

/// The year the gallery's entry tells, through December and the January after it; no other month has one.
pub fn season(today: (i32, u32)) -> Option<i32> {
    matches!(today.1, 12 | 1).then(|| told_year(today))
}
