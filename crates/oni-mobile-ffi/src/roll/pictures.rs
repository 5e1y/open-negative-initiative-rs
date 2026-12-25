//! A photo's pictures: its tile, its preview, its glimpse in Prepare and its render.

use super::*;
use crate::paste::CopiedSettings;
use crate::screen::Neighbour;
use oni_engine::display::{Params, Screen};
use oni_settings::settings::look_settings;

/// `negative` developed on `s`, `side` on its long side, as the sRGB screen shows it.
pub(crate) fn developed(engine: &render::Shared, negative: &render::Negative, s: &PipelineSettings, side: u32) -> Done<Picture> {
    let linear = engine.lock().map_err(|_| failed(tr("the render engine failed earlier")))?.render(negative, s, Some(side as usize)).map_err(failed)?;
    let (w, h) = (linear.width, linear.height);
    Ok(Picture::of((render::encoded(&linear, &Params::new(Screen::Srgb, w as u32, h as u32, 0), 1), w, h)))
}

#[uniffi::export]
impl Core {
    /// Photo `index` of the strip, as developed once prepared, else as its file holds it: the gallery's tile, kept on
    /// disk and drawn again only once the photo's sidecar no longer depicts it, so a roll reopens on its tiles at once.
    pub fn thumbnail(&self, index: u32, _side: u32) -> Done<Picture> {
        self.strip_tile(index, |s| s)
    }

    /// Photo `index`'s tile as `paste_settings` would leave it, its sidecar untouched: what the grid shows under a hand
    /// still choosing photos. It is kept as the photo's tile, so the paste that follows finds it drawn.
    pub fn pasted_tile(&self, index: u32, settings: CopiedSettings) -> Done<Picture> {
        let donor = settings.donor()?;
        self.strip_tile(index, |s| look_settings::copied(&donor, &s))
    }

    /// Each photo's size as its tile shows it, cut and turned, in full-resolution pixels: read from its file's header and
    /// its sidecar, no pixel decoded, so the strip lays true-aspect tiles before any lands; none for a file unread.
    pub fn frame_sizes(&self) -> Vec<Option<Extent>> {
        let photos = self.lock().photos.clone();
        oni_engine::across::each(&photos, |p| frame_size(p))
    }

    /// Photo `index` as Prepare reads it on `film`, through the flat-field, uninverted and whole, `side` on its long side;
    /// its glimpse kept on disk, which `prepare_glimpse` shows at once the next time.
    pub fn prepare_picture(&self, index: u32, film: Film, side: u32) -> Done<Picture> {
        let (path, s) = self.prepared_on(index, film)?;
        let side = side as usize;
        let sizing = move |_: (f64, f64), _: f64| side;
        let picture = oni_engine::thumbnails::framed(&self.apart, &self.previews, &path, &s.per_pixel_only(), &sizing, Screen::Srgb).map_err(failed)?;
        let (w, h) = within(picture.1, picture.2, GLIMPSE);
        let kept = oni_engine::thumbnails::jpeg(&reduced(&picture.0, picture.1, picture.2, w, h), w, h)
            .ok_or_else(|| std::io::Error::other("no JPEG of the glimpse"))
            .and_then(|jpeg| oni_engine::thumbnails::persist(&self.support, &glimpse_key(&path, &s), &jpeg));
        if let Err(e) = kept {
            oni_engine::timing::line(&format!("prepare: a glimpse is not kept: {e}"));
        }
        Ok(Picture::of(picture))
    }

    /// Photo `index` as Prepare showed it last on `film` and the flat-field now chosen, else its strip tile while that
    /// shows its file unconverted; none otherwise. Read from the disk alone, no decode and no GPU, so a step opens on it.
    pub fn prepare_glimpse(&self, index: u32, film: Film) -> Option<Picture> {
        let (path, s) = self.prepared_on(index, film).ok()?;
        let screen = Screen::Srgb;
        let glimpse = oni_engine::thumbnails::load(&self.support, &glimpse_key(&path, &s), screen);
        glimpse.or_else(|| oni_engine::thumbnails::kept_scan(&self.support, &tile_key(&path, None), &kept(&path), screen)).map(Picture::of)
    }

    /// Photo `index` as its file holds it, framed as the photo is and no longer than `side`: a RAW's own JPEG turned
    /// upright, any other file read small; what the editor shows until its render lands. None for a file carrying none.
    pub fn photo_preview(&self, index: u32, side: u32) -> Option<Picture> {
        let path = self.path_of(index)?;
        let preview = oni_engine::preview::preview(Path::new(&path), side.max(1) as usize, Screen::Srgb, &kept(&path).geometry);
        preview.map(Picture::of)
    }

    /// The photo at `path`, whatever roll is open, no longer than `side`: its tile while that still depicts it, else as its
    /// file holds it, none for a file carrying no picture. No lock nor GPU, so a folder's are read several at once.
    pub fn file_picture(&self, path: String, side: u32) -> Option<Picture> {
        let (s, side) = (kept(&path), side.max(1) as usize);
        if let Some(tile) = oni_engine::thumbnails::kept_tile(&self.support, &tile_key(&path, None), &s, Screen::Srgb) {
            return Some(Picture::of(tile));
        }
        let (rgba, w, h) = oni_engine::preview::preview(Path::new(&path), side, Screen::Srgb, &s.geometry)?;
        let (sw, sh) = within(w, h, side);
        Some(Picture::of(if (sw, sh) == (w, h) { (rgba, w, h) } else { (reduced(&rgba, w, h, sw, sh), sw, sh) }))
    }

    /// Where photo `index` will lie once `open_photo` opens it on the view shown now, read from its header and its
    /// sidecar: its preview is laid there, where its render lands. None for a file whose size is unread.
    pub fn placed(&self, index: u32) -> Option<crate::screen::Displayed> {
        let path = self.path_of(index)?;
        let s = kept(&path);
        let full = oni_decode::full_size(Path::new(&path)).map(|(w, h)| render::shown((w as f64, h as f64), &s));
        let keep = !reference(&s).is_some_and(|r| r.awaiting_base);
        self.screens.placed(index, full, crate::screen::Turn::of(&s), keep)
    }

    /// Photo `index` asked by the hand, ahead of its open: the work for any photo left is called off, its decodes with it.
    /// Never waits on a step under way, so it is asked as the hand moves.
    pub fn ask_photo(&self, index: u32) {
        self.screens.asking.ask(index);
        *self.screens.asked_at.lock().unwrap_or_else(|e| e.into_inner()) = Some((index, std::time::Instant::now()));
    }

    /// The open photo developed, `side` on its long side; with `compare`, its reference before any edit.
    pub fn render(&self, side: u32, compare: bool) -> Done<Picture> {
        let mut st = self.lock();
        let s = if compare { oni_core::compare::reference(st.settings()) } else { st.settings().clone() };
        st.developed(&s, side)
    }

    /// The open photo developed with control `id` alone at rest, `side` on its long side: Compare's reference of that
    /// control; none where it already stands at rest.
    pub fn render_without(&self, side: u32, id: String) -> Done<Option<Picture>> {
        let mut st = self.lock();
        let rested = match id.as_str() {
            crate::dust::KEY => Some(PipelineSettings { corrections: Vec::new(), ..st.settings().clone() }).filter(|s| s != st.settings()),
            id => oni_params::get(id).ok_or_else(|| failed(format!("No parameter {id}.")))?.rested(st.settings()),
        };
        let Some(s) = rested else { return Ok(None) };
        st.developed(&s, side).map(Some)
    }

    /// Photo `index` as choice `id` would leave it on the option keyed `key`, `side` on its long side, nothing laid; none
    /// once another photo is open.
    pub fn choice_picture(&self, index: u32, id: String, key: Option<String>, side: u32) -> Done<Option<Picture>> {
        let p = oni_params::get(&id).ok_or_else(|| failed(format!("No parameter {id}.")))?;
        let oni_params::Control::Choice(c) = &p.control else { return Err(failed(tr("Not a choice."))) };
        self.screens.viewing.yielded(base::PICTURE_YIELD);
        let mut st = self.lock();
        if st.open != Some(index as usize) {
            return Ok(None);
        }
        let on = (c.choose)(st.settings(), key.as_deref());
        st.developed(&on, side).map(Some)
    }

    /// Photo `index` as `mirror` would leave it where it stands otherwise than `mirrored`, else as it stands, `side` on its
    /// long side, nothing laid; none once another photo is open.
    pub fn mirror_picture(&self, index: u32, mirrored: bool, side: u32) -> Done<Option<Picture>> {
        self.screens.viewing.yielded(base::PICTURE_YIELD);
        let mut st = self.lock();
        if st.open != Some(index as usize) {
            return Ok(None);
        }
        let mut on = st.settings().clone();
        if on.geometry.mirrored != mirrored {
            on.geometry.mirror();
        }
        st.developed(&on, side).map(Some)
    }

    /// The open photo's size in full-resolution pixels, cut and turned as shown: a picture's zoom reaches 100 % at it.
    pub fn extent(&self) -> Done<Extent> {
        let mut st = self.lock();
        let (width, height) = st.negative()?.shown(st.settings());
        Ok(Extent { width, height })
    }
}

impl Core {
    /// Photo `index`'s tile, `dressed` laid over the settings its sidecar holds.
    fn strip_tile(&self, index: u32, dressed: impl FnOnce(PipelineSettings) -> PipelineSettings) -> Done<Picture> {
        let (path, key) = {
            let mut st = self.lock();
            if st.open == Some(index as usize) {
                st.store.flush();
            }
            let path = st.photos.get(index as usize).cloned().ok_or_else(|| failed(tr("No such photo.")))?;
            let key = tile_key(&path, st.folder.as_deref().filter(|_| st.stands_alone()));
            (path, key)
        };
        let read = oni_settings::sidecar::read(Path::new(&path), oni_decode::decodes_via_mosaic(Path::new(&path)));
        let settings = read.map_err(|_| failed(tr("The photo cannot be read.")))?.settings;
        self.tile(&path, &key, &dressed(settings), oni_engine::thumbnails::SIDE)
    }

    /// The tile of `path` as `settings` develop it, `side` on its long side, read back from the file `key` names while that
    /// still depicts it.
    pub(crate) fn tile(&self, path: &str, key: &str, settings: &PipelineSettings, side: usize) -> Done<Picture> {
        // A tile drawn while a hand moves the photo or a control would share its GPU queue: it waits for a still frame.
        self.screens.viewing.stilled(TILE_YIELD);
        let began = std::time::Instant::now();
        // The decode a tile is first drawn on kept for the photo's opening; drawn again, it reads its copy and no RAW.
        if !oni_engine::thumbnails::stands((&self.support, key), settings) {
            own::copied(path, settings);
        }
        let settings = &own::settled(path, settings.clone(), &self.scanned());
        let (jpeg, tile) = oni_engine::thumbnails::drawn_on(&self.apart, &self.previews, path, (settings, side), Screen::Srgb, 0, (&self.support, key))
            .map_err(|_| failed(tr("The photo cannot be read.")))?;
        let drawn = jpeg.is_some();
        if let Some(jpeg) = jpeg
            && let Err(e) = oni_engine::thumbnails::persist(&self.support, key, &jpeg)
        {
            oni_engine::timing::line(&format!("strip: a tile is not kept: {e}"));
        }
        self.screens.waits.took(crate::pace::Wait::Tile, began.elapsed());
        // A photo decoded is measured on the copy that decode left, behind its tile: its roll's measure then reads no photo.
        if drawn && reference(settings).is_some() {
            self.behind.lights(path, self.scanned());
        }
        Ok(Picture::of(tile))
    }

    /// Photo `index`'s path and the settings Prepare reads it on with `film` and the flat-field chosen.
    pub(super) fn prepared_on(&self, index: u32, film: Film) -> Done<(String, PipelineSettings)> {
        let (path, flat) = {
            let st = self.lock();
            (st.photos.get(index as usize).cloned().ok_or_else(|| failed(tr("No such photo.")))?, st.flat.clone())
        };
        let mut s = oni_engine::prepare::uncropped(&kept(&path)).carried(film.mode());
        s.flat_field = flat.map_or_else(FlatField::default, |(_, flat)| flat);
        Ok((path, s))
    }

    /// The folder keeping the single photos while they are open, none for a roll, read without `state`.
    pub(crate) fn apart_folder(&self) -> Option<PathBuf> {
        self.loose.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// `photos` as the screen reads them ahead, each with its pictures' name.
    pub(crate) fn named<'a>(&self, photos: impl Iterator<Item = &'a String>) -> Vec<Neighbour> {
        let apart = self.apart_folder();
        photos.map(|p| Neighbour { path: p.clone(), key: tile_key(p, apart.as_deref()) }).collect()
    }

    /// Photo `index`'s path, read without `state`.
    pub(crate) fn path_of(&self, index: u32) -> Option<String> {
        self.paths.lock().unwrap_or_else(|e| e.into_inner()).get(index as usize).cloned()
    }
}

/// The phone keeps no library and no fingerprint: a tile is named by its photo's path, and by the folder keeping the
/// single photos where it stands among them, since a photo of a roll too is converted otherwise there.
pub(crate) fn tile_key(path: &str, apart: Option<&Path>) -> String {
    let kept = apart.map(|a| a.as_os_str().as_encoded_bytes()).unwrap_or_default();
    format!("phone-{:016x}", fnv(path.bytes().chain(kept.iter().copied())))
}

/// A Prepare glimpse's name: its photo, its film, its flat-field, its turn and the reading of its decode, so any of them
/// changed finds none.
fn glimpse_key(path: &str, s: &PipelineSettings) -> String {
    let flat = s.flat_field.custom.as_deref().filter(|_| s.flat_field.mask == oni_settings::frame::FlatFieldMask::Custom).unwrap_or("");
    let turn = (s.geometry.quarter_turns.rem_euclid(4), s.geometry.mirrored);
    let said = format!("{path}\0{:?}\0{flat}\0{turn:?}\0{}", s.mode, render::Reading::of(s).stamp());
    format!("phone-glimpse-{:016x}", fnv(said.bytes()))
}

/// A glimpse's long side, in pixels.
const GLIMPSE: usize = 384;

/// The longest a tile waits on the screen's frames, so a long pan still lets the strip go on.
const TILE_YIELD: std::time::Duration = std::time::Duration::from_millis(500);

/// A picture of `w` by `h` brought to `most` on its long side, its shape kept; a smaller one kept as it is.
fn within(w: usize, h: usize, most: usize) -> (usize, usize) {
    let long = w.max(h).max(1);
    if long <= most {
        return (w, h);
    }
    let side = |n: usize| ((n * most) as f64 / long as f64).round().max(1.0) as usize;
    (side(w), side(h))
}

/// RGBA `rgba` of `w` by `h` averaged over boxes into `sw` by `sh`.
fn reduced(rgba: &[u8], w: usize, h: usize, sw: usize, sh: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(sw * sh * 4);
    for y in 0..sh {
        let (y0, y1) = (y * h / sh, ((y + 1) * h / sh).max(y * h / sh + 1));
        for x in 0..sw {
            let (x0, x1) = (x * w / sw, ((x + 1) * w / sw).max(x * w / sw + 1));
            let mut sum = [0u32; 4];
            for row in y0..y1 {
                for p in rgba[(row * w + x0) * 4..(row * w + x1) * 4].chunks_exact(4) {
                    sum.iter_mut().zip(p).for_each(|(s, v)| *s += u32::from(*v));
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(sum.map(|s| ((s + n / 2) / n) as u8));
        }
    }
    out
}

/// The photo at `path` as its tile shows it, from its header and its sidecar alone.
pub(super) fn frame_size(path: &str) -> Option<Extent> {
    let (w, h) = oni_decode::full_size(Path::new(path))?;
    let (width, height) = render::shown((w as f64, h as f64), &kept(path));
    Some(Extent { width, height })
}
