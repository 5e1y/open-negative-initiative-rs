//! The year on film's calendar and the words every card carries.

/// `@AppStorage("wrappedShownYear")`: December offers the year once.
pub const SHOWN_YEAR_KEY: &str = "wrappedShownYear";
/// A full sample year instead of the journal's, to look at the summary before living one.
pub const SAMPLE: &str = "ONI_WRAPPED_SAMPLE";
/// What a posted card is tagged with, and the account it names: on every card, in every language.
pub const HASHTAG: &str = "#madewithoni";
pub const ACCOUNT: &str = "@open.negative.initiative";
/// A bench's or a check's slow disk: the year's read waits this many milliseconds more.
pub const SLOW: &str = "ONI_WRAPPED_SLOW";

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

/// The bar's key through the season: the name the owner gave it and the year in two figures, the same in
/// every language; empty out of the season.
pub fn season_title(today: (i32, u32)) -> String {
    season(today).map(|year| format!("WRAPPED {:02}", year.rem_euclid(100))).unwrap_or_default()
}
