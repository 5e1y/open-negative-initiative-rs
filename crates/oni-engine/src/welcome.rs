//! The welcome as every window shows it: the release it speaks of, where it sends a person, its screens and its films.

pub mod reels;
pub mod screens;

use oni_i18n::marked;

/// The notes a hover has read.
pub const SEEN_KEY: &str = "whatsNewSeen";
/// `WelcomeSheet.preferenceKey` and `edition`: the release the sheet speaks of, X.Y; a new one shows it
/// to everyone again, a patch of a release seen never does.
pub const WELCOME_KEY: &str = "welcomeSeen";
pub const EDITION: &str = "2.0";
/// Where the welcome's message sends a person who wants to help: the donation page, ONI's Instagram once it has
/// one, the contest's page on the site (which holds its form and rules) and the hashtag that shares an entry.
pub const DONATE: &str = "https://ko-fi.com/remicourtillon";
pub const INSTAGRAM: &str = "https://www.instagram.com/open.negative.initiative/";
pub const CONTEST: &str = "https://open-negative-initiative.com/contest";
pub const CONTEST_TAG: &str = "#ONIsplash";
/// The hashtag of any picture made with ONI, which the export's notice invites people to post with.
pub const MADE_WITH: &str = "#madewithoni";
/// Whether the welcome offers the Collection's gift: one switch, while The Lens DB validates what it shows.
pub const KIT_GIFT: bool = true;
/// Development pauses between these days, both included, local time; the gallery says so, then nothing.
pub const PAUSE: ((i32, u32, u32), (i32, u32, u32)) = ((2026, 12, 15), (2027, 1, 15));
/// Where the gifts opened on this computer are kept, so a welcome closed midway resumes where it was.
pub const PROGRESS_KEY: &str = "welcomeProgress";

/// (id, word, note), in the order they show; the word and note translated where shown.
pub const NOTES: [(&str, &str, &str); 2] = [
    ("lighting.1.3.1", marked("Updated"), marked("Shadows and Highlights reach ±0.50, the curve still rising at the ends. Auto Exposure is gone; Auto White Balance stays.")),
    ("space.1.3.1", marked("New"), marked("ProPhoto RGB, the widest space, in 16-bit TIFF: it keeps colours Adobe RGB clips.")),
];

/// `1.2` of `1.2.1`: the release an edition belongs to, as the menu and the sheet's heading name it.
pub fn release(edition: &str) -> &str {
    edition.match_indices('.').nth(1).map_or(edition, |(at, _)| &edition[..at])
}

/// Whether the sheet is due after `seen`, the edition last shown: one a patch wrote names its release.
pub fn welcome_due(seen: Option<&str>) -> bool {
    seen.map(release) != Some(EDITION)
}

/// Whether `day`, as (year, month, day), falls in the pause.
pub fn paused(day: (i32, u32, u32)) -> bool {
    (PAUSE.0..=PAUSE.1).contains(&day)
}
