//! A folder opened that lands no roll: one there holding no photo shows an empty gallery; one out of reach shows the
//! photos the library kept of it, faded or greyed, under a banner saying why with the keys that bring it back or forget it.

use crate::ds::geom::probe;
use crate::ds::icons::icon;
use crate::ds::theme::{self, c, px};
use crate::ds::{self, flat};
use crate::gallery::reading::Landing;
use crate::studio::Studio;
use futures::StreamExt;
use gpui::{AnyElement, Context, FontWeight, RenderImage, Window, div, prelude::*};
use oni_engine::display::Screen;
use oni_i18n::{named, tr};
use oni_library::index::LibraryIndex;
use oni_library::navigator::Computer;
use oni_library::paths;
use oni_library::presence::{self, Away, Presence};
use std::path::Path;
use std::sync::Arc;

/// A folder that landed no roll: its state as read, and each photo the library kept of it, path and print in its order,
/// none for a folder there.
pub struct Unreached {
    pub presence: Presence,
    pub rows: Vec<(String, String)>,
}

/// The banner's keys, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Follow,
    Locate,
    Unlist,
    Forget,
}

/// What a folder that landed no roll sends: its state, and what the library kept of it when it is out of reach. Reads
/// the disk and the index.
pub fn unshown(folder: &Path, computer: &Computer) -> Landing {
    let path = folder.to_string_lossy();
    let presence = presence::of(&path, computer);
    if presence.is_present() {
        return Landing::Unreached(Unreached { presence, rows: Vec::new() });
    }
    let index = LibraryIndex::open(&LibraryIndex::default_path(&oni_engine::system::caches()));
    let rows = index.map(|i| i.under(&path)).unwrap_or_default().into_iter().filter(|e| e.trashed_at.is_none());
    Landing::Unreached(Unreached { presence, rows: rows.map(|e| (e.path, e.fingerprint)).collect() })
}

/// The volume `path` lies on, by its name, when it may come and go.
fn volume(computer: &Computer, path: &str) -> Option<String> {
    computer.volume_root(path).map(|root| paths::name(&root).trim_end_matches(['/', '\\']).to_string()).filter(|n| !n.is_empty())
}

/// The banner's title, then what it says, `kept` while thumbnails of the folder show under it; none for a folder there.
pub fn banner_words(presence: Presence, folder: &str, computer: &Computer, kept: bool) -> Option<(String, String)> {
    let name = named(&paths::name(folder));
    let rest = if kept { tr("These are the last thumbnails ONI kept; nothing has been changed.") } else { tr("Nothing has been changed.") };
    Some(match presence {
        Presence::Present => return None,
        Presence::Offline(Away::Disconnected) => match volume(computer, folder) {
            Some(disk) => (
                oni_i18n::tr!("{disk} Not Connected", disk = named(&disk)),
                oni_i18n::tr!("“{name}” is on “{disk}”, which is not connected. {rest}", name = name, disk = named(&disk), rest = rest),
            ),
            None => (tr("Disk Not Connected").to_string(), oni_i18n::tr!("“{name}” is on a disk that is not connected. {rest}", name = name, rest = rest)),
        },
        Presence::Offline(Away::Denied) => (
            tr("No Access").to_string(),
            oni_i18n::tr!("ONI is refused access to “{name}”: allow it to read the folder in the system's privacy settings. {rest}", name = name, rest = rest),
        ),
        Presence::Missing => {
            let parent = named(&paths::name(&paths::parent(folder)));
            let said = oni_i18n::tr!("“{name}” is no longer in “{parent}”: moved, renamed or deleted outside ONI. Its settings travel with its files.", name = name, parent = parent);
            (tr("Folder Not Found").to_string(), said)
        }
    })
}

/// Follow first where an identity leads somewhere; a folder gone then offers Locate…, and Remove from Library… while
/// photos of it are kept, else Remove from Library while the library lists it. One away comes back with its disk.
pub fn banner_keys(presence: Presence, lead: bool, kept: bool, listed: bool) -> Vec<Key> {
    let mut keys: Vec<Key> = lead.then_some(Key::Follow).into_iter().collect();
    if presence == Presence::Missing {
        keys.push(Key::Locate);
        keys.extend(if kept { Some(Key::Forget) } else { listed.then_some(Key::Unlist) });
    }
    keys
}

/// The state's glyph: a disc struck through for a disk away, a caution for a refusal, a question for a folder gone.
fn glyph(presence: Presence) -> &'static str {
    match presence {
        Presence::Missing => "question",
        Presence::Offline(Away::Denied) => "warning",
        _ => "offline",
    }
}

/// Each pixel its Rec. 709 luma, its alpha kept, as a missing original's picture shows.
fn greyed(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let luma = (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])).round() as u8;
        (p[0], p[1], p[2]) = (luma, luma, luma);
    }
}

/// The thumbnail the support folder keeps for `print`, greyed when `grey`.
fn kept(support: &Path, print: &str, grey: bool) -> Option<Arc<RenderImage>> {
    let (mut rgba, w, h) = oni_engine::thumbnails::load(support, print, Screen::DisplayP3)?;
    if grey {
        greyed(&mut rgba);
    }
    super::picture(rgba, w, h)
}

impl Studio {
    /// The folder that landed no roll the gallery shows: none while the ONI Trash or a project shows, or once its
    /// photos followed the folder elsewhere.
    pub(crate) fn unreached_shown(&self) -> Option<&(String, Presence)> {
        let (unreached, surface) = (self.gallery.unreached.as_ref()?, !self.gallery.trash_open && self.projects.showing.is_none());
        let shown = surface && self.paths.first().is_none_or(|p| paths::holds(&unreached.0, p));
        shown.then_some(unreached)
    }

    /// The folder out of reach the gallery shows under its banner, its state.
    pub(crate) fn away_shown(&self) -> Option<&(String, Presence)> {
        self.unreached_shown().filter(|(_, p)| !p.is_present())
    }

    /// `folder` landed no roll: the photos the library kept of it laid in the gallery, faded, or none.
    pub(super) fn unreached_landed(&mut self, folder: &Path, unreached: Unreached, cx: &mut Context<Self>) {
        let Unreached { presence, rows } = unreached;
        self.lay_folder(None, cx);
        self.paths = rows.iter().map(|(p, _)| p.clone()).collect();
        self.store.set_archive_paths(self.paths.clone());
        self.prepare.marks_read = true;
        self.gallery.away = self.paths.iter().map(|p| (p.clone(), presence)).collect();
        self.gallery.unreached = Some((folder.to_string_lossy().into_owned(), presence));
        self.keep_on_shown();
        let (support, grey, generation) = (self.support.clone(), presence == Presence::Missing, self.gallery.reading);
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        cx.background_executor()
            .spawn(async move {
                for (path, print) in rows {
                    let tile = kept(&support, &print, grey);
                    if tile.is_some_and(|tile| tx.unbounded_send((path, Some(tile))).is_err()) {
                        return;
                    }
                }
            })
            .detach();
        cx.spawn(async move |this, cx| {
            while let Some(tile) = rx.next().await {
                let laid = this.update(cx, |this, cx| (this.gallery.reading == generation).then(|| this.tile_landed(tile, cx)).is_some());
                if !matches!(laid, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    }

    /// The disks mounted changed: a folder shown away on a disk that came back is read again.
    pub(crate) fn unreached_mounted(&mut self, cx: &mut Context<Self>) {
        let Some((folder, was)) = self.unreached_shown().filter(|_| !self.editing).cloned() else { return };
        let now = crate::library::tree::presence(&folder, None, self.gallery.sides.mounted.as_deref(), &Computer::system());
        if was == Presence::Offline(Away::Disconnected) && now != was {
            self.open_folder(Path::new(&folder), cx);
        }
    }

    /// `forgotten` left the library: the folder shown out of reach under it or holding it is read again, staying on it,
    /// and shows what is left of it.
    pub fn unreached_forgotten(&mut self, forgotten: &str, cx: &mut Context<Self>) {
        let touched = |f: &str| paths::holds(forgotten, f) || paths::holds(f, forgotten);
        let Some((folder, _)) = self.unreached_shown().filter(|(f, _)| !self.editing && touched(f)).cloned() else { return };
        self.open_folder(Path::new(&folder), cx);
    }

    /// The banner's title and words, the lead's appended, and its keys.
    fn banner(&self) -> Option<(Presence, String, String, Vec<Key>)> {
        let (folder, presence) = self.away_shown()?;
        let (title, mut message) = banner_words(*presence, folder, &Computer::system(), !self.paths.is_empty())?;
        let lead = self.lead();
        if let Some(lead) = lead {
            message = format!("{message} {}", crate::library::leads::lead_words(lead));
        }
        let listed = self.gallery.sides.nav.as_ref().is_some_and(|n| n.library.contains(folder));
        Some((*presence, title, message, banner_keys(*presence, lead.is_some(), !self.paths.is_empty(), listed)))
    }

    /// The banner over the folder out of reach: its state's glyph, its title and words, then its keys under them.
    pub fn reach_banner(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let (presence, title, message, keys) = self.banner()?;
        let keys: Vec<_> = keys
            .into_iter()
            .map(|key| {
                let (id, word) = match key {
                    Key::Follow => ("reach-follow", tr("Follow")),
                    Key::Locate => ("reach-locate", tr("Locate…")),
                    Key::Unlist => ("reach-unlist", tr("Remove from Library")),
                    Key::Forget => ("reach-forget", tr("Remove from Library…")),
                };
                flat(id, None, word, false, true).on_click(cx.listener(move |this, _e, window, cx| this.banner_acted(key, window, cx)))
            })
            .collect();
        let title = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).child(title);
        let words = div().flex_1().min_w_0().flex().flex_col().gap(px(theme::SPACE_XXS)).child(title).child(ds::note(message, false));
        let words = words.when(!keys.is_empty(), |d| d.child(div().pt(px(theme::SPACE_SM)).flex().justify_end().gap(px(theme::SPACE_SM)).children(keys)));
        let card = ds::outward(theme::PANEL, theme::radius_card(), 0.0).p(px(theme::SPACE_MD)).flex().gap(px(theme::SPACE_MD));
        let card = card.child(icon(glyph(presence), theme::ICON, theme::TEXT)).child(words).child(probe("reach-banner"));
        Some(div().flex_none().px(px(theme::SPACE_LG)).pt(px(theme::SPACE_LG)).child(card).into_any_element())
    }

    /// A key of the banner: Follow checks the lead as a folder picked would be; the others run as the folder's menu does.
    fn banner_acted(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        let Some((folder, _)) = self.gallery.unreached.clone() else { return };
        match key {
            Key::Follow => self.follow_lead(window, cx),
            Key::Locate => self.ask_locate(folder, window, cx),
            Key::Unlist => self.unlist(&folder, cx),
            Key::Forget => self.ask_forget(folder, window, cx),
        }
    }

    /// The banner as the checks read it: its title, its words and its keys, and the kept thumbnails shown under it.
    pub fn banner_state(&self) -> serde_json::Value {
        let Some((_, title, message, keys)) = self.banner() else { return serde_json::Value::Null };
        let keys: Vec<String> = keys.iter().map(|k| format!("{k:?}")).collect();
        let tiles = self.paths.iter().filter(|p| self.gallery.tiles.get(p).is_some()).count();
        serde_json::json!({ "title": oni_i18n::spoken(&title), "message": oni_i18n::spoken(&message), "keys": keys, "tiles": tiles })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_has_its_own_words_and_keys_and_a_folder_there_none() {
        let computer = Computer { home: "/Users/a".into(), volumes: "/Volumes".into() };
        let words = |p: Presence, f: &str| banner_words(p, f, &computer, true).map(|(t, m)| (oni_i18n::spoken(&t), oni_i18n::spoken(&m)));
        let away = words(Presence::Offline(Away::Disconnected), "/Volumes/T7/Roll 12").unwrap();
        assert_eq!(away.0, "T7 Not Connected");
        assert!(away.1.starts_with("“Roll 12” is on “T7”") && away.1.contains("last thumbnails"), "{}", away.1);
        assert_eq!(words(Presence::Offline(Away::Denied), "/Users/a/Scans").unwrap().0, "No Access");
        let gone = words(Presence::Missing, "/Users/a/Scans/Roll 12").unwrap();
        assert_eq!(gone.0, "Folder Not Found");
        assert!(gone.1.contains("“Scans”"), "its parent named: {}", gone.1);
        assert_eq!(words(Presence::Present, "/Users/a/Scans"), None, "twin: a folder there has no banner");
        let bare = banner_words(Presence::Offline(Away::Disconnected), "/Volumes/T7/Roll 12", &computer, false).unwrap();
        assert!(!bare.1.contains("thumbnails") && bare.1.ends_with("Nothing has been changed."), "none kept, none promised: {}", bare.1);
        assert_eq!(banner_keys(Presence::Missing, false, true, true), [Key::Locate, Key::Forget]);
        assert_eq!(banner_keys(Presence::Missing, true, false, true), [Key::Follow, Key::Locate, Key::Unlist], "a lead first; no photo kept");
        assert_eq!(banner_keys(Presence::Missing, false, false, false), [Key::Locate], "twin: a folder the library never listed");
        // Twin: a folder away on its disk or refused is offered nothing but a lead, as it comes back with them.
        assert!(banner_keys(Presence::Offline(Away::Disconnected), false, true, true).is_empty());
        assert!(banner_keys(Presence::Offline(Away::Denied), false, true, true).is_empty());
        assert_eq!(banner_keys(Presence::Offline(Away::Disconnected), true, true, true), [Key::Follow]);
    }

    #[test]
    fn a_missing_picture_is_its_luma_its_alpha_kept() {
        let mut rgba = vec![200, 40, 10, 255, 9, 9, 9, 128];
        greyed(&mut rgba);
        assert_eq!(rgba, [72, 72, 72, 255, 9, 9, 9, 128]);
        // Twin: a channel's mean instead of the luma reads otherwise.
        assert_ne!(rgba[0], ((200 + 40 + 10) / 3) as u8);
    }
}
