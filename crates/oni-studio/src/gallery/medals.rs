//! The podium: keys 0 to 3 lay a medal on the open photo or on the gallery's selection, one step of the history, and
//! each tile wears its own.

use crate::studio::Studio;
use crate::ds::{Told, marks, motion};
use crate::ds::theme::{self, c};
use gpui::{Context, Div, EdgesRefinement, FontWeight, Hsla, InteractiveElement, MouseButton, ParentElement, Rgba, SharedString, StatefulInteractiveElement, Styled};
use gpui::{div, linear_color_stop, linear_gradient};
use crate::ds::theme::px;
use oni_library::journal::{Kind, medal_detail};
use oni_settings::Medal;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

/// Each photo's medal as its sidecar holds it, the photos its sidecar marks as in the ONI Trash, and the gear each was
/// shot with as the library's rows read it: its own EXIF, else its roll's marker, else its film.
pub fn read(paths: &[String]) -> (HashMap<String, Medal>, BTreeSet<String>, HashMap<String, oni_library::Entry>) {
    let m = marked(paths);
    (m.medals, m.trashed, m.gear)
}

/// What each photo's sidecar marks, `read`'s and its tile's seal, and where an original out of reach stands.
pub fn marked(paths: &[String]) -> crate::gallery::reading::Marks {
    let mut m = crate::gallery::reading::Marks::default();
    let mut rolls: HashMap<String, Option<oni_settings::Film>> = HashMap::new();
    for p in paths {
        // A file the cloud keeps away is never probed, which would download it: its kind is read off its name alone.
        let cloud = std::fs::metadata(p).is_ok_and(|meta| oni_library::relink::in_cloud(&meta));
        let branch = (!cloud).then(|| oni_decode::route(Path::new(p)));
        let mosaic = branch.as_ref().map_or_else(|| oni_decode::is_raw(Path::new(p)), |b| *b == oni_decode::Branch::Mosaic);
        let read = oni_settings::sidecar::read(Path::new(p), mosaic);
        let folder = Path::new(p).parent().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let roll = rolls.entry(folder.clone()).or_insert_with(|| oni_library::folders::roll(&folder));
        let mut entry = oni_library::Entry::new(p, oni_settings::Date::now(), p);
        (entry.marker_body, entry.marker_lens) = oni_library::index::marker_gear(roll.as_ref());
        match &read {
            Ok(l) => {
                (entry.label, entry.trashed_at, entry.film, entry.mode) = (l.label, l.trashed_at, l.settings.film.clone(), Some(l.settings.mode));
                (entry.kept_camera, entry.kept_lens) = (l.exif.camera.clone(), l.exif.lens.clone());
                if let Some(passes) = &l.settings.rgb_passes {
                    m.seals.insert(p.clone(), crate::gallery::reading::Seal::of(&folder, passes));
                }
            }
            Err(oni_settings::sidecar::Error::Unreachable) => {
                m.away.insert(p.clone(), oni_library::presence::of(p, &oni_library::navigator::Computer::system()));
            }
            Err(_) => {}
        }
        match branch {
            None => _ = m.cloud.insert(p.clone()),
            Some(branch) => {
                if let Some(format) = oni_decode::unsupported_on(Path::new(p), branch).filter(|_| !m.seals.contains_key(p)) {
                    m.seals.insert(p.clone(), crate::gallery::reading::Seal::Unsupported(format));
                }
            }
        }
        m.medals.insert(p.clone(), entry.label);
        if entry.trashed_at.is_some() {
            m.trashed.insert(p.clone());
        }
        m.gear.insert(p.clone(), entry);
    }
    m
}

/// The medal a key lays, the menu's: 0 takes it off, 1 gold, 2 silver, 3 bronze.
pub fn of_key(key: &str) -> Option<Medal> {
    match key {
        "0" => Some(Medal::None),
        "1" => Some(Medal::Gold),
        "2" => Some(Medal::Silver),
        "3" => Some(Medal::Bronze),
        _ => None,
    }
}

/// Its podium place, the figure struck on it: gold 1, silver 2, bronze 3.
pub fn place(medal: Medal) -> Option<usize> {
    match medal {
        Medal::None => None,
        Medal::Gold => Some(1),
        Medal::Silver => Some(2),
        Medal::Bronze => Some(3),
    }
}

/// A medal not given lies in the shade, its face at this share of a given one's light, more under the hand; its figure
/// and its bevel's top are lit at `LIP` on its ramp, where gold's figure reads at 4.5:1 on its shaded face.
const SHADE: f32 = 0.18;
const REACHED: f32 = 0.3;
const LIP: f32 = 1.5;

/// The medal's metal at `t`: deep to body over 0 to 1, body to bright over 1 to 1.6, through the foil's 1/1.15 gamma.
fn tone(at: usize, t: f32) -> Hsla {
    let [deep, body, bright] = theme::MEDAL_RAMPS[at];
    let ch = |i: u32| {
        let of = |v: u32| ((v >> (24 - 8 * i)) & 0xff) as f32;
        let (d, b, l) = (of(deep), of(body), of(bright));
        let v = if t < 1.0 { d + (b - d) * t } else { b + (l - b) * (t - 1.0) / 0.6 };
        (v / 255.0).clamp(0.0, 1.0).powf(1.0 / 1.15)
    };
    Rgba { r: ch(0), g: ch(1), b: ch(2), a: 1.0 }.into()
}

/// A medal by its place on the podium, `size` across: its bevel lit on top, its face, a ruled ring and its figure
/// struck, lit while given, in the shade otherwise, lifted under the hand of `group`.
pub fn disc(at: usize, size: f32, given: bool, group: Option<SharedString>) -> Div {
    coin(at, size, given, if given { 1.0 } else { SHADE }, group)
}

/// `disc` in `light`: a given medal's is 1, more while a glint crosses it as it lands.
pub fn coin(at: usize, size: f32, given: bool, light: f32, group: Option<SharedString>) -> Div {
    let (bevel, ring, rule) = (theme::MEDAL_BEVEL, theme::MEDAL_RING, theme::MEDAL_RULE);
    let rim = linear_gradient(180.0, linear_color_stop(tone(at, LIP), 0.0), linear_color_stop(tone(at, 0.35 * light), 1.0));
    let face = div().absolute().inset(px(bevel)).rounded_full().bg(tone(at, 0.7 * light));
    let face = match group.filter(|_| !given) {
        Some(g) => face.group_hover(g, move |s| s.bg(tone(at, 0.7 * REACHED))),
        None => face,
    };
    let mut ruled = div().absolute().inset(px(ring)).rounded_full().border_color(c(theme::MEDAL_INK));
    ruled.style().border_widths = EdgesRefinement { top: Some(px(rule).into()), right: Some(px(rule).into()), bottom: Some(px(rule).into()), left: Some(px(rule).into()) };
    let ink = if given { c(theme::MEDAL_INK) } else { tone(at, LIP) };
    let figure = div().absolute().inset_0().flex().items_center().justify_center().text_size(px((size * theme::MEDAL_FIGURE).round()));
    let figure = figure.font_weight(FontWeight::BOLD).text_color(ink).child(at.to_string());
    div().relative().size(px(size)).flex_none().rounded_full().bg(rim).child(face).child(ruled).child(figure)
}

/// A medal pressed sinks to this share of its side, and springs back once let go.
const PRESS: f32 = 0.86;

/// What a medal key lays, said under the hand: the one a single photo wears takes it off.
pub fn medal_tip(medal: Medal, takes_off: bool) -> &'static str {
    match (medal, takes_off) {
        (Medal::None, _) | (_, true) => oni_i18n::tr("No Medal (0)"),
        (Medal::Gold, false) => oni_i18n::tr("Gold (1)"),
        (Medal::Silver, false) => oni_i18n::tr("Silver (2)"),
        (Medal::Bronze, false) => oni_i18n::tr("Bronze (3)"),
    }
}

/// A key `side` across holding medal `at` of the podium, `size` across and lit while `worn`, landing from `landing`'s
/// side and glint as a hand gives it: a press sinks it on a lively spring with the keys' click, and it says what it lays.
/// `id` names its hand and its probe.
pub fn medal_key(id: SharedString, at: usize, (side, size): (f32, f32), worn: bool, landing: Option<(f32, f32)>, tip: &'static str) -> gpui::Stateful<Div> {
    let (scale, light) = key_medal(&id, worn, crate::ds::keycap::touch(&id, true));
    let (drop, glint) = landing.unwrap_or((1.0, 0.0));
    let medal = coin(at, (size * scale.at * drop).round(), worn, light.at + glint, None);
    let key = div().id(id.clone()).relative().size(px(side)).flex_none().flex().items_center().justify_center().cursor_pointer();
    let key = key.child(medal).children(scale.frames()).children(light.frames()).children(landing.map(|_| motion::next_frame()));
    key.child(crate::ds::keycap::sense(id.clone(), true)).child(crate::ds::geom::probe(id.to_string())).told(tip)
}

/// A key's medal now: its press's share of its side, and its light turning between the shade, the hand's lift and given.
fn key_medal(id: &str, worn: bool, touch: crate::ds::keycap::Touch) -> (motion::Shown, motion::Shown) {
    let scale = motion::eased(&format!("medal-press:{id}"), if touch.held { PRESS } else { 1.0 }, motion::SLIDE, motion::LIVELY);
    let lit = if worn { 1.0 } else if touch.over { REACHED } else { SHADE };
    (scale, motion::eased(&format!("medal-light:{id}"), lit, motion::QUICK, motion::FIRM))
}

/// A tile's medal key: its medal and a hair round it.
pub const TILE_KEY: f32 = theme::MEDAL_SIZE + theme::SPACE_XS;
/// A tile's medal over its foot, its middle level with a seal's.
pub const FOOT: f32 = marks::INSET + (marks::SEAL - theme::MEDAL_SIZE) / 2.0;

impl Studio {
    /// The medal on the open photo, or on every photo the gallery selects.
    pub fn lay_medal(&mut self, medal: Medal, cx: &mut Context<Self>) {
        let targets: Vec<String> = if self.editing { vec![self.path().to_string()] } else { self.selected.iter().map(|&i| self.paths[i].clone()).collect() };
        self.lay_medal_on(targets, medal, cx);
    }

    /// A tile's own key: the medal on that photo alone, the one it wears taken off.
    pub fn tile_medal(&mut self, i: usize, medal: Medal, cx: &mut Context<Self>) {
        let Some(path) = self.paths.get(i).cloned() else { return };
        let worn = self.gallery.medals.get(&path).copied().unwrap_or_default();
        self.lay_medal_on(vec![path], if worn == medal { Medal::None } else { medal }, cx);
    }

    /// A tile's three medals, where its own lies, shown while the hand is on tile `group`; its own medal lit. A key lays
    /// its medal once let go on it, its press kept from the tile.
    pub fn tile_keys(&self, i: usize, group: SharedString, cx: &Context<Self>) -> Div {
        let path = self.paths.get(i);
        let worn = path.and_then(|p| self.gallery.medals.get(p)).copied().unwrap_or_default();
        let keys = [Medal::Gold, Medal::Silver, Medal::Bronze].into_iter().enumerate().map(|(k, medal)| {
            let name = SharedString::from(format!("tile-{i}-medal-{}", k + 1));
            let landing = path.and_then(|p| self.key_landing(p, k + 1));
            let key = medal_key(name, k + 1, (TILE_KEY, theme::MEDAL_SIZE), worn == medal, landing, medal_tip(medal, worn == medal));
            let key = key.on_mouse_down(MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
            key.on_click(cx.listener(move |this, _e, _w, cx| this.tile_medal(i, medal, cx)))
        });
        let at = marks::INSET - (TILE_KEY - theme::MEDAL_SIZE) / 2.0;
        div().absolute().left(px(at)).bottom(px(FOOT - (TILE_KEY - theme::MEDAL_SIZE) / 2.0)).flex().invisible().group_hover(group, |s| s.visible()).children(keys)
    }

    fn lay_medal_on(&mut self, targets: Vec<String>, medal: Medal, cx: &mut Context<Self>) {
        if self.moving_said(oni_i18n::tr("Something Went Wrong")) {
            return cx.notify();
        }
        let written = self.store.lay_medal(&targets, medal);
        self.failure_told(oni_i18n::tr("Something Went Wrong"));
        for path in written {
            self.journal_note(Kind::Medal, Some(&path), medal_detail(medal), 0);
            let worn = self.gallery.medals.insert(path.clone(), medal).unwrap_or_default();
            self.strike(path, worn, medal);
        }
        cx.notify();
    }

    /// The open photo's medal read again, an Undo in the editor having maybe taken one back.
    pub fn medal_reread(&mut self) {
        let path = self.path().to_string();
        let medal = read(std::slice::from_ref(&path)).0.remove(&path).unwrap_or_default();
        self.gallery.medals.insert(path, medal);
    }

    /// The gallery's Undo and Redo, on the history the editor shares: the medals read again, each tile it reached
    /// drawn again.
    pub fn gallery_step(&mut self, undo: bool, cx: &mut Context<Self>) {
        if undo { self.store.undo() } else { self.store.redo() };
        self.regrouped_back(undo, cx);
        if self.walk_handed(cx) {
            return;
        }
        self.failure_told(if undo { oni_i18n::tr("Undo") } else { oni_i18n::tr("Redo") });
        let history = self.store.history();
        let touched = if undo { history.redo_paths() } else { history.undo_paths() };
        // The open photo's step lies in memory until written, and the listing and the tiles read the disk.
        self.flush(cx);
        self.relist();
        // The open photo's step is kept apart from the paths the history names.
        for path in touched.into_iter().chain([self.path().to_string()]) {
            self.gallery.drawer.ask_first(&path);
        }
        self.marks_read();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ds::keycap::Touch;
    use std::time::{Duration, Instant};

    #[test]
    fn a_key_s_medal_turns_its_light_as_it_is_given_or_reached_rather_than_jumping() {
        let (start, rest, over) = (Instant::now(), Touch::default(), Touch { over: true, ..Touch::default() });
        motion::hold(Some(start));
        assert_eq!(key_medal("light", false, rest).1.at, SHADE, "seen first, a medal not given stands in the shade");
        let given = key_medal("light", true, rest).1;
        assert!(given.moving && given.at == SHADE, "given, it starts from the shade: {}", given.at);
        motion::hold(Some(start + Duration::from_millis(70)));
        let turning = key_medal("light", true, rest).1.at;
        // Twin: a light switched in one frame would stand lit already.
        assert!(turning > SHADE && turning < 1.0, "half way it turns: {turning}");
        motion::hold(Some(start + Duration::from_secs(1)));
        assert_eq!(key_medal("light", true, rest).1.at, 1.0);
        let reached = key_medal("light", false, over).1;
        assert!(reached.moving && reached.at == 1.0, "taken off under the hand, it turns down toward the lift");
        motion::hold(Some(start + Duration::from_secs(2)));
        assert_eq!(key_medal("light", false, over).1.at, REACHED);
        motion::hold(None);
    }
}
