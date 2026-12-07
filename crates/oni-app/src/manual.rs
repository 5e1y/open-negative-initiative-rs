//! The manual: its pages on the site, the section each "?" opens, and the window of ONI's own that shows them beside
//! the main one; where no webview can stand, the person's browser shows the same page.

use oni_i18n::Language;
use serde::Deserialize;
use std::sync::OnceLock;

/// The site whose `/manual` pages the window keeps.
pub const SITE: &str = "https://open-negative-initiative.com";
const HOST: &str = "open-negative-initiative.com";
/// Where the table's sources lie: a mark's place is its file under it.
const SOURCES: &str = "crates/oni-ui/ui/";
/// The site's table of every "?", copied whole from its sources (`src/manual-anchors.json`).
const ANCHORS: &str = include_str!("manual/anchors.json");

#[derive(Deserialize)]
struct Table<'a> {
    #[serde(borrow)]
    marks: Vec<Mark<'a>>,
}

/// A "?" by its own identity, the file it stands in and the subject its title names in English, and its section.
#[derive(Deserialize)]
struct Mark<'a> {
    subject: &'a str,
    source: &'a str,
    url: &'a str,
}

fn marks() -> &'static [Mark<'static>] {
    static MARKS: OnceLock<Vec<Mark<'static>>> = OnceLock::new();
    MARKS.get_or_init(|| serde_json::from_str::<Table<'static>>(ANCHORS).map(|t| t.marks).unwrap_or_default())
}

/// The manual's home in the app's language, as the app's window asks it.
pub fn home() -> String {
    in_app(&spoken(&format!("{SITE}/manual"), oni_i18n::current()))
}

/// The section on the mark standing in `place`, under `ui/`, and explaining `subject`, the table's English or the
/// screen's translation of it, in the app's language; a mark the table lacks opens the manual's home.
pub fn of_mark(place: &str, subject: &str) -> String {
    let source = format!("{SOURCES}{place}");
    let found = marks().iter().find(|m| m.source == source && (m.subject == subject || oni_i18n::tr(m.subject) == subject));
    found.map_or_else(home, |m| in_app(&spoken(m.url, oni_i18n::current())))
}

/// `url`, a page of the site in English at its root, as the site serves it in `language`: the same path and anchor
/// under `/fr` or `/es`.
pub fn spoken(url: &str, language: Language) -> String {
    let (Some(folder), Ok(mut parsed)) = (folder(language), url::Url::parse(url)) else { return url.to_owned() };
    if parsed.host_str() == Some(HOST) {
        let path = format!("/{folder}{}", parsed.path());
        parsed.set_path(&path);
    }
    parsed.into()
}

/// The site's folder of a language's pages, none for English, which lies at its root.
fn folder(language: Language) -> Option<&'static str> {
    match language {
        Language::English => None,
        Language::French => Some("fr"),
        Language::Spanish => Some("es"),
    }
}

/// Whether `path` is one of the manual's, in any language the site speaks.
fn in_manual(path: &str) -> bool {
    let within = |folder: &str| path.strip_prefix('/')?.strip_prefix(folder).filter(|rest| rest.starts_with('/'));
    let bare = Language::ALL.into_iter().filter_map(folder).find_map(within).unwrap_or(path);
    bare == "/manual" || bare.starts_with("/manual/")
}

/// `url` as the app's window asks it: `app=1` in its query, before its anchor, once; the site then shows the page alone.
pub fn in_app(url: &str) -> String {
    let Ok(mut parsed) = url::Url::parse(url) else { return url.to_owned() };
    if !asks_in_app(&parsed) {
        parsed.query_pairs_mut().append_pair("app", "1");
    }
    parsed.into()
}

fn asks_in_app(url: &url::Url) -> bool {
    url.query_pairs().any(|(k, v)| k == "app" && v == "1")
}

/// What the manual's window does with a page its webview is asked to go to.
#[derive(Debug, PartialEq)]
pub enum Visit {
    /// One of the manual's pages as the app asks it, or the webview's own blank page.
    Show,
    /// A manual's page reached by a link of the site, which carries no `app=1`: this page instead.
    InApp(String),
    /// Any other page of the web, or a mail: the person's browser or mail.
    Browser,
    /// Anything else, which nothing opens.
    Refuse,
}

pub fn visit(url: &str) -> Visit {
    let Ok(parsed) = url::Url::parse(url) else { return Visit::Refuse };
    if parsed.scheme() == "https" && parsed.host_str() == Some(HOST) && in_manual(parsed.path()) {
        return if asks_in_app(&parsed) { Visit::Show } else { Visit::InApp(in_app(url)) };
    }
    match parsed.scheme() {
        "about" => Visit::Show,
        _ if elsewhere(url) => Visit::Browser,
        _ => Visit::Refuse,
    }
}

/// Whether the person's browser or mail opens `url`, as a page the manual sends out of its window.
pub fn elsewhere(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "mailto"))
}

/// Shows `url` in the manual's window beside `main`, built at its first opening, `data` holding the webview's own
/// files where the system asks a folder; with no webview, the person's browser shows it.
pub fn open(main: &crate::MainWindow, url: &str, data: &std::path::Path) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    window::open(main, url, data);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (main, data);
        crate::system::open_url(url);
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use window::read_page;

/// No webview stands where the browser shows the manual: no page to read.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn read_page(_: impl Fn(String) + Send + 'static) -> bool {
    false
}

/// The main window out of full screen: a page asked during it opens now, the manual's window beside it.
pub fn full_screen_left(main: &crate::MainWindow) {
    #[cfg(target_os = "macos")]
    window::full_screen_left(main);
    #[cfg(not(target_os = "macos"))]
    let _ = main;
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod window;
#[cfg(test)]
mod tests;
