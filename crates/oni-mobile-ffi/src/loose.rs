//! Photos opened one at a time, from the gallery or the files: no roll of their own, their list and their sidecars kept
//! in a folder of the app's, each read in place, its film read off its preview and laid with no frame read.

use crate::roll::{Film, Photo, Roll, filmed};
use crate::{Core, Done, Picture, failed};
use oni_core::auto::Modes;
use oni_engine::prepare::{film_read, roll_measure};
use oni_i18n::tr;
use oni_settings::cg::Rect;
use oni_settings::{ConversionMode, VirtualStock};
use std::path::{Path, PathBuf};

/// The file naming the loose photos, the latest opened first, in the folder that keeps their sidecars.
const LIST: &str = "photos.json";

/// Whether `folder` keeps loose photos rather than holding a roll.
pub(crate) fn is_loose(folder: &Path) -> bool {
    folder.join(LIST).is_file()
}

fn listed(folder: &Path) -> Vec<String> {
    std::fs::read(folder.join(LIST)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The list written whole beside itself, then moved over the last, so a write cut short never loses it.
fn list(folder: &Path, photos: &[String]) -> Done<()> {
    let (at, beside) = (folder.join(LIST), folder.join(format!("{LIST}.new")));
    let bytes = serde_json::to_vec(photos).map_err(|e| failed(e.to_string()))?;
    std::fs::write(&beside, bytes).and_then(|()| std::fs::rename(&beside, &at)).map_err(|e| failed(crate::roll::system(&e)))
}

/// The loose photos kept in `apart`, the latest opened first, read off their list alone; one whose file is gone is left
/// out, its place on the list kept for the day it is back.
#[uniffi::export]
pub fn loose_photos(apart: String) -> Vec<String> {
    listed(Path::new(&apart)).into_iter().filter(|p| Path::new(p).is_file()).collect()
}

/// `photos` taken out of the loose photos kept in `apart`, no photo touched; their sidecars stay, so one added again
/// finds its edits.
#[uniffi::export]
pub fn forget_photos(apart: String, photos: Vec<String>) -> Done<()> {
    let folder = Path::new(&apart);
    let mut left = listed(folder);
    left.retain(|p| !photos.contains(p));
    list(folder, &left)
}

#[uniffi::export]
impl Core {
    /// The tile of the loose photo at `photo`, whatever roll is open, `side` on its long side, drawn and kept as `thumbnail`
    /// does: on the sidecar `apart` keeps of it, even while a roll holding it too is open.
    pub fn loose_tile(&self, apart: String, photo: String, side: u32) -> Done<Picture> {
        let (folder, path) = (Path::new(&apart), Path::new(&photo));
        self.lock().store.flush();
        let read = oni_settings::sidecar::read_apart(folder, path, oni_decode::decodes_via_mosaic(path));
        let settings = read.map_err(|_| failed(tr("The photo cannot be read.")))?.settings;
        let key = format!("{}-{side}", crate::roll::tile_key(&photo, Some(folder)));
        self.tile(&photo, &key, &settings, side.max(1) as usize)
    }

    /// The loose photos listed in `apart`, `added` leading, opened as the phone's roll: each read in place, its sidecar in
    /// `apart`; a new one is laid as its preview reads, a negative on its generic film, a digital photo on the neutral one.
    pub fn open_photos(&self, apart: String, added: Vec<String>) -> Done<Roll> {
        let folder = PathBuf::from(apart);
        std::fs::create_dir_all(&folder).map_err(|e| failed(crate::roll::system(&e)))?;
        let fresh: Vec<String> = added
            .into_iter()
            .filter(|p| Path::new(p).is_file() && oni_library::library::is_importable(Path::new(p)))
            .collect();
        // A file away, its card out, keeps its place on the list and is only left out of the photos opened.
        let mut photos = listed(&folder);
        photos.retain(|p| !fresh.contains(p));
        photos.splice(0..0, fresh);
        list(&folder, &photos)?;
        photos.retain(|p| Path::new(p).is_file());
        let mut roll = self.opened_as_roll(folder, photos.clone(), true)?;
        let read: Vec<(String, ConversionMode)> = photos
            .iter()
            .zip(&roll.prepared)
            .filter(|(_, ready)| !**ready)
            .map(|(p, _)| (p.clone(), film_read::film_of(Path::new(p)).unwrap_or(ConversionMode::Negative)))
            .collect();
        let (digital, negatives): (Vec<_>, Vec<_>) = read.into_iter().partition(|(_, film)| *film == ConversionMode::Digital);
        let digital: Vec<String> = digital.into_iter().map(|(p, _)| p).collect();
        let written: Vec<_> = negatives.into_iter().flat_map(|(p, film)| generic(p, film)).collect();
        if !written.is_empty() || !digital.is_empty() {
            let mut st = self.lock();
            st.store.land_roll(&written, None, None).map_err(|_| failed(tr("The photos could not be written.")))?;
            st.store.make_digital(&digital, VirtualStock::NEUTRAL).map_err(|_| failed(tr("The photos could not be written.")))?;
            let refused = st.store.flush();
            if let Some(why) = st.store.failure.take().or(refused) {
                return Err(failed(why));
            }
        }
        roll.prepared = photos.iter().map(|p| oni_engine::prepare::prepared(p)).collect();
        roll.name = tr("Single photos").to_string();
        Ok(roll)
    }

    /// The open photo's film named `stock`: a digital photo shot on its virtual film; a negative laid on its sheet where its
    /// file keeps one for rolls, else on the generic film, its base kept, every photo sharing its reference following.
    pub fn set_stock(&self, stock: String) -> Done<Photo> {
        if self.lock().settings().mode == ConversionMode::Digital {
            self.choose("film.stock".into(), Some(oni_engine::prepare::digital_base(Some(&stock)).key().to_string()))?;
            return self.lock().photo();
        }
        let mut st = self.lock();
        let s = st.settings().clone();
        let r = filmed(&s).ok_or_else(|| failed(tr("This photo has no film to choose.")))?;
        let to = oni_measure::roll::filmed(r.clone(), Some(&stock), s.mode).ok_or_else(|| failed(tr("This photo has no film to choose.")))?;
        if to != *r {
            self.laid_on_roll(&mut st, |st| st.lay_carried(r.id, &to, Some(stock), oni_i18n::marked("Film")))?;
        }
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }
}

/// `path` laid on `film`'s generic reference, no frame read: a reference of its own, so a base picked on it lays on it alone.
fn generic(path: String, film: ConversionMode) -> Vec<oni_core::store::roll::WrittenFrame> {
    let asked = roll_measure::Asked {
        frames: vec![path],
        film,
        window: Rect { x: 0.0, y: 0.0, width: 1.0, height: 1.0 },
        mask: None,
        stock: None,
        modes: Modes::current(),
        open: None,
        whites: oni_settings::frame::Whites::Film,
        on: None,
    };
    roll_measure::generic(asked).written.unwrap_or_default()
}

#[uniffi::export]
impl Core {
    /// The open single photo read as `film` where its preview misread it: a negative laid on that film's generic
    /// reference, its base asked again, a digital photo on the neutral film; one step.
    pub fn set_film(&self, film: Film) -> Done<Photo> {
        let mut st = self.lock();
        let path = st.path()?;
        if Film::of_photo(st.settings()) == Some(film) {
            return st.photo();
        }
        let refused = st.store.flush();
        if let Some(why) = st.store.failure.take().or(refused) {
            return Err(failed(why));
        }
        let laid = match film {
            Film::Digital => st.store.make_digital(&[path], VirtualStock::NEUTRAL).map(|_| ()),
            _ => st.store.land_roll(&generic(path, film.mode()), None, None).map(|_| ()),
        };
        laid.map_err(|_| failed(tr("The photos could not be written.")))?;
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }
}

#[cfg(test)]
mod tests {
    use crate::roll::tests::roll;

    /// Loose photos open with no roll of their own: each laid on its film as its preview reads, colour or black and
    /// white, its sidecar in the app's folder and none beside it; a film named keeps the base picked.
    #[test]
    fn loose_photos_lay_each_on_its_film_and_keep_their_sidecars_apart() {
        let Some((root, core)) = roll("loose", 0, None) else { return crate::skipped("SKIPPED loose photos: no device") };
        let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
        std::fs::create_dir_all(&scans).unwrap();
        let colour = scans.join("C.png");
        let mono = scans.join("M.png");
        image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
            true => image::Rgb([214, 140, 96]),
            false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
        })
        .save(&colour)
        .unwrap();
        image::RgbImage::from_fn(300, 200, |x, y| {
            let v = 40.0 + (f64::from(x) + f64::from(y)) / 3.0;
            image::Rgb([v as u8, (v * 0.9) as u8, (v * 0.8) as u8])
        })
        .save(&mono)
        .unwrap();
        // A positive: varied hues, its lights white.
        let digital = scans.join("D.png");
        image::RgbImage::from_fn(300, 200, |x, y| match x > 270 {
            true => image::Rgb([255, 255, 255]),
            false => image::Rgb([(40 + x * 2 / 3) as u8, (60 + y) as u8, (220 - x * 2 / 3) as u8]),
        })
        .save(&digital)
        .unwrap();
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let opened = core.open_photos(path(&apart), vec![path(&digital), path(&mono), path(&colour)]).expect("the loose photos");
        assert_eq!(opened.photos, ["D.png", "M.png", "C.png"]);
        assert!(opened.prepared.iter().all(|p| *p), "{:?}", opened.prepared);
        let modes: Vec<_> = [&digital, &mono, &colour].map(|p| crate::roll::kept(&path(p)).mode).into();
        use oni_settings::ConversionMode::{Digital, Monochrome, Negative};
        assert_eq!(modes, [Digital, Monochrome, Negative]);
        assert!(["C", "M", "D"].iter().all(|n| !scans.join(format!("{n}.png.json")).exists()), "nothing written beside the photos");
        assert!(std::fs::read_dir(&apart).unwrap().filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "json")).count() >= 3);
        // Reopened by its folder, as a cold launch does: the same photos, already laid.
        let again = core.open_roll(path(&apart)).expect("reopened");
        assert_eq!(again.photos, ["D.png", "M.png", "C.png"]);
        // The digital photo: no base, shot on the neutral film, then on the film a stock names.
        core.ask_photo(0);
        let shot = core.open_photo(0).expect("the digital photo");
        assert!(!shot.has_base && shot.laid_film == Some(crate::roll::Film::Digital), "{:?}", shot.stock);
        let on = core.set_stock("kodak-portra400".into()).expect("a virtual film");
        assert_eq!(on.stock.as_deref(), Some("kodak-portra400"));
        // Misread, it is read as a colour negative, its base asked, and back.
        let negative = core.set_film(crate::roll::Film::Colour).expect("read as a negative");
        assert!(negative.laid_film == Some(crate::roll::Film::Colour), "{:?}", negative.laid_film);
        assert!(negative.awaiting_base, "base asked");
        let back = core.set_film(crate::roll::Film::Digital).expect("read as digital again");
        assert!(!back.has_base && back.laid_film == Some(crate::roll::Film::Digital));
        core.ask_photo(2);
        let photo = core.open_photo(2).expect("the colour photo");
        assert!(photo.awaiting_base && photo.stock.is_none());
        let picked = core.pick_base(0.1, 0.5).expect("a pick");
        assert!(!picked.awaiting_base);
        let sheet = |core: &crate::Core| core.lock().settings().roll_reference.as_ref().is_some_and(|r| r.sheet);
        let on = core.set_stock("kodak-gold200".into()).expect("a film named");
        assert!(!on.awaiting_base && sheet(&core) && on.stock.as_deref() == Some("kodak-gold200"), "the base kept, the sheet laid");
        // Twin: a stock with no sheet for rolls stays on the generic film.
        let generic = core.set_stock("kodak-portra400".into()).expect("another film");
        assert!(!sheet(&core) && !generic.awaiting_base);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A roll's photo opened among the single photos has a sidecar in each place: edited alone it moves only its own,
    /// and back on its roll it reads the roll's, never the other's.
    #[test]
    fn a_rolls_photo_opened_alone_keeps_a_sidecar_of_its_own() {
        let Some((root, core)) = crate::roll::tests::prepared("loose-of-roll") else {
            return crate::skipped("SKIPPED a roll's photo alone: no device or nothing read");
        };
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let (folder, apart) = (root.join("roll"), root.join("support").join("Photos"));
        let photo = path(&folder.join("N1.png"));
        let on_roll = crate::roll::kept(&photo);
        let beside = std::fs::read(folder.join("N1.png.json")).expect("the roll's sidecar");
        let opened = core.open_photos(path(&apart), vec![photo.clone()]).expect("opened alone");
        assert_eq!(opened.prepared, [true], "laid on its own film");
        core.ask_photo(0);
        let alone = core.open_photo(0).expect("the photo alone");
        assert!(!alone.measured && alone.awaiting_base, "nothing of the roll's measure or base");
        let laid = crate::roll::kept(&photo);
        core.set_slider("lighting.exposure".into(), 0.8).expect("edited alone");
        // Back on its roll, the edit written as the photo closed: the roll's sidecar is as it was and reads its own.
        core.open_roll(path(&folder)).expect("back on the roll");
        assert_eq!(std::fs::read(folder.join("N1.png.json")).unwrap(), beside, "the roll's sidecar untouched");
        assert_eq!(crate::roll::kept(&photo), on_roll, "the roll reads its own");
        // Twin: the single photos opened again read the edit made alone.
        core.open_roll(path(&apart)).expect("the single photos again");
        let edited = crate::roll::kept(&photo);
        assert_ne!(edited.print.exposure, laid.print.exposure, "the edit alone kept in its own sidecar");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A base picked again after a channel's gain moved keeps that gain and re-lays the black at it: the picture does not
    /// move, the gain being a translation the black follows.
    #[test]
    fn a_base_picked_again_keeps_the_gains_in_hand_and_the_picture() {
        let Some((root, core)) = roll("loose-gains", 0, None) else { return crate::skipped("SKIPPED gains and pick: no device") };
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
        std::fs::create_dir_all(&scans).unwrap();
        let negative = scans.join("C.png");
        image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
            true => image::Rgb([214, 140, 96]),
            false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
        })
        .save(&negative)
        .unwrap();
        core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
        core.ask_photo(0);
        core.open_photo(0).expect("opened");
        core.pick_base(0.1, 0.5).expect("a first pick");
        let first = core.lock().settings().clone();
        let stops = |core: &crate::Core| core.lock().settings().gains.stops;
        let (rest, shown) = (stops(&core), core.render(96, false).expect("a render"));
        core.set_slider("filtration.red".into(), 0.4).expect("a gain moved by hand");
        let moved = stops(&core);
        assert_ne!(moved[0], rest[0], "the gain moved");
        assert_ne!(core.render(96, false).unwrap().rgba, shown.rgba, "moved alone, the gain moves the picture");
        core.pick_base(0.1, 0.5).expect("picked again");
        assert_eq!(stops(&core), moved, "the pick keeps the gains in hand");
        let near = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
        // The balance is read again with the pick, which a frame's own light may settle elsewhere: the first one's is kept
        // here, so the picture compared is the windows' and the gains' alone.
        let mut same = core.lock().settings().clone();
        (same.print, same.balance_filters) = (first.print.clone(), first.balance_filters);
        let again = core.lock().developed(&same, 96).expect("a render");
        assert!(near(&again.rgba, &shown.rgba) <= 2, "picked at its gains, the picture is the one it was: {}", near(&again.rgba, &shown.rgba));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The camera's matrix turned off lays the photo on the RAW's own channels and asks the base again, the pick keeping the
    /// decode; turned on, the matrix is back with the pick made on it.
    #[test]
    fn the_camera_matrix_turned_asks_the_base_again_on_the_decode_it_lays() {
        let Some((root, core)) = roll("loose-matrix", 0, None) else { return crate::skipped("SKIPPED the camera matrix: no device") };
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
        std::fs::create_dir_all(&scans).unwrap();
        let negative = scans.join("M.png");
        image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
            true => image::Rgb([214, 140, 96]),
            false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
        })
        .save(&negative)
        .unwrap();
        core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
        core.ask_photo(0);
        core.open_photo(0).expect("opened");
        let picked = core.pick_base(0.1, 0.5).expect("a pick");
        assert!(!picked.awaiting_base && !core.lock().settings().camera_channels);
        let off = core.set_camera_matrix(false).expect("the matrix off");
        assert!(off.awaiting_base, "the base is asked again");
        assert!(core.lock().settings().camera_channels, "the frame reads the RAW's own channels");
        let again = core.pick_base(0.1, 0.5).expect("the pick again");
        assert!(!again.awaiting_base && core.lock().settings().camera_channels, "the pick keeps the decode");
        let reference = core.lock().settings().roll_reference.clone().expect("the reference");
        assert!(reference.camera_channels && reference.generic);
        // Turned back, each decode finds its own pick.
        let on = core.set_camera_matrix(true).expect("the matrix on");
        assert!(!on.awaiting_base && !core.lock().settings().camera_channels, "the first pick found again");
        let off = core.set_camera_matrix(false).expect("the matrix off again");
        assert!(!off.awaiting_base && core.lock().settings().camera_channels);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The first pick on a photo standing alone fits its whites onto its own lights, its film's proportions kept; the
    /// extremes set each on its light, and the film's way sets them back.
    #[test]
    fn the_first_pick_fits_the_whites_on_the_photos_own_lights() {
        use crate::roll::Whites;
        let Some((root, core)) = roll("loose-span", 0, None) else { return crate::skipped("SKIPPED the whites: no device") };
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
        std::fs::create_dir_all(&scans).unwrap();
        let negative = scans.join("S.png");
        image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
            true => image::Rgb([214, 140, 96]),
            false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
        })
        .save(&negative)
        .unwrap();
        core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
        core.ask_photo(0);
        core.open_photo(0).expect("opened");
        let spans = |core: &crate::Core| {
            let w = core.lock().settings().levels.windows();
            [0, 1, 2].map(|c| w[c].white - w[c].black)
        };
        let film = oni_settings::virtual_film::StockReference::laid_roll(None, false).expect("the generic film");
        let preset = film.0.spans();
        let proportion = |v: [f32; 3]| [v[0] / v[1], v[2] / v[1]];
        let picked = core.pick_base(0.1, 0.5).expect("a pick");
        assert_eq!((picked.whites, picked.measured), (Some(Whites::Film), true), "the first pick places the whites the film's way");
        let fitted = spans(&core);
        for (a, b) in proportion(fitted).into_iter().zip(proportion(preset)) {
            assert!((a - b).abs() < 1e-3, "the film's proportions are kept: {a} against {b}");
        }
        let axis = oni_settings::axis::graduation::span();
        assert!((fitted[1] - preset[1] * axis).abs() > 1e-3, "twin: a preset left as it came differs from a fitted one");
        let extremes = core.set_whites(Whites::Extremes).expect("the extremes");
        assert_eq!(extremes.whites, Some(Whites::Extremes));
        let own = proportion(spans(&core));
        assert!(own.into_iter().zip(proportion(preset)).any(|(a, b)| (a - b).abs() > 1e-3), "twin: each white on its own light leaves the proportions");
        core.set_whites(Whites::Film).expect("the preset");
        let back = spans(&core);
        assert!((0..3).all(|c| (back[c] - fitted[c]).abs() < 1e-4), "the preset's way comes back to what the pick laid: {back:?} for {fitted:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A photo shot with its holder in the frame has its whites on its own lights, as the same photo without it has: the
    /// holder, opaque, is no light of the film.
    #[test]
    fn a_holder_round_the_photo_never_stands_for_its_lights() {
        let Some((root, core)) = roll("loose-holder", 0, None) else { return crate::skipped("SKIPPED the holder: no device") };
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let scans = root.join("dcim");
        std::fs::create_dir_all(&scans).unwrap();
        let whites = |name: &str, holder: u32| {
            let file = scans.join(name);
            image::RgbImage::from_fn(300, 200, |x, y| {
                if x < holder || y < holder || x >= 300 - holder || y >= 200 - holder {
                    return image::Rgb([0, 0, 0]);
                }
                match x < 60 {
                    true => image::Rgb([214, 140, 96]),
                    false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
                }
            })
            .save(&file)
            .unwrap();
            core.open_photos(path(&root.join(name).join("Photos")), vec![path(&file)]).expect("a loose negative");
            core.ask_photo(0);
            core.open_photo(0).expect("opened");
            core.pick_base(0.15, 0.5).expect("a pick");
            let s = core.lock().settings().clone();
            (path(&file), s.levels.windows().map(|w| w.white), s)
        };
        let (_, bare, _) = whites("B.png", 0);
        let (held, framed, s) = whites("H.png", 9);
        assert!((0..3).all(|c| (bare[c] - framed[c]).abs() < 0.02), "{framed:?} with the holder, {bare:?} without");
        // Twin: read to the frame's edges, the holder stands for its lights on every channel.
        let mut whole = crate::roll::start(&s);
        whole.geometry.measure_window = Some(s.geometry.crop);
        let read = oni_engine::measuring::measurer().unwrap().tails(&held, &whole).expect("the whole frame");
        let Some(oni_settings::frame::Lights::At(own)) = s.roll_reference.and_then(|r| r.lights) else { panic!("no light read") };
        assert!((0..3).all(|c| read[c] > own[c] + 0.1), "{read:?} for {own:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Photos standing alone read together: the open one and the one chosen take the same spans over their own blacks, each
    /// on a reference of its own, the other's sidecar written; one whose base is not answered is not offered.
    #[test]
    fn photos_standing_alone_read_together_take_the_same_spans_each_on_its_own_reference() {
        let Some((root, core)) = roll("loose-together", 0, None) else { return crate::skipped("SKIPPED the widths together: no device") };
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
        std::fs::create_dir_all(&scans).unwrap();
        let make = |name: &str, bright: u32| {
            let file = scans.join(name);
            image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
                true => image::Rgb([214, 140, 96]),
                false => image::Rgb([(220 - (x + y) / 4 - bright).min(255) as u8, (60 + x / 3 + bright / 2) as u8, (40 + y / 2) as u8]),
            })
            .save(&file)
            .unwrap();
            path(&file)
        };
        let (a, b, c) = (make("A.png", 0), make("B.png", 14), make("C.png", 7));
        let roll = core.open_photos(path(&apart), vec![a.clone(), b.clone(), c.clone()]).expect("loose negatives");
        let index = |p: &str| roll.photos.iter().position(|x| p.ends_with(x.as_str())).expect("listed") as u32;
        let (ia, ib, ic) = (index(&a), index(&b), index(&c));
        for i in [ia, ib] {
            core.ask_photo(i);
            core.open_photo(i).expect("opened");
            core.pick_base(0.1, 0.5).unwrap_or_else(|e| panic!("pick on {i} of {:?}: {e:?}", (ia, ib, ic)));
        }
        core.ask_photo(ia);
        core.open_photo(ia).expect("back on the first");
        assert_eq!(core.readable_together()[ic as usize], false, "a photo whose base is not answered is not offered");
        assert!(core.readable_together()[ib as usize]);
        let spans = |p: &str| {
            let w = crate::roll::kept(p).levels.windows();
            [0, 1, 2].map(|c| w[c].white - w[c].black)
        };
        let before = (spans(&a), spans(&b));
        core.read_together(vec![ib]).expect("read together");
        let (sa, sb) = (spans(&a), spans(&b));
        let live = core.lock().settings().levels.windows().map(|w| w.white - w.black);
        assert!((0..3).all(|k| (live[k] - sb[k]).abs() < 1e-3 || (live[k] - sa[k]).abs() < 1e-3), "the open photo's windows stand where its sidecar's do");
        assert!((0..3).all(|k| (sa[k] - sb[k]).abs() < 1e-3), "the same spans over each photo's own black: {sa:?} {sb:?}");
        // Twin: read alone, the two stood on spans of their own.
        assert!((0..3).any(|k| (before.0[k] - before.1[k]).abs() > 1e-3), "{before:?}");
        let (ra, rb) = (crate::roll::kept(&a).roll_reference.unwrap(), crate::roll::kept(&b).roll_reference.unwrap());
        assert_ne!(ra.id, rb.id, "each on a reference of its own: no roll is made");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// One pick and one choice always lay one picture, whatever was picked, chosen or stretched back in between: the densest
    /// film picked as the base, where the axis stops the whites, leaves no trace.
    #[test]
    fn a_base_picked_where_it_was_lays_the_same_picture_whatever_came_between() {
        use crate::roll::Whites;
        let Some((root, core)) = roll("loose-ratchet", 0, None) else { return crate::skipped("SKIPPED the picks: no device") };
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
        std::fs::create_dir_all(&scans).unwrap();
        let negative = scans.join("R.png");
        image::RgbImage::from_fn(300, 200, |x, y| match x {
            0..60 => image::Rgb([214, 140, 96]),
            240.. => image::Rgb([3, 2, 1]),
            _ => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
        })
        .save(&negative)
        .unwrap();
        core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
        core.ask_photo(0);
        core.open_photo(0).expect("opened");
        let ends = |core: &crate::Core| {
            let s = core.lock().settings().clone();
            (s.roll_reference.map(|r| (r.black, r.white)).unwrap(), s.levels.windows())
        };
        let near = |a: &oni_settings::levels::Levels, b: &oni_settings::levels::Levels| (a.black - b.black).abs() < 1e-4 && (a.white - b.white).abs() < 1e-4;
        let (film, dense) = ((0.1, 0.5), (0.95, 0.5));
        core.pick_base(film.0, film.1).expect("bare film");
        let first = ends(&core);
        core.set_whites(Whites::Extremes).expect("its lights");
        let first_lights = ends(&core);
        for _ in 0..4 {
            core.pick_base(dense.0, dense.1).expect("the densest");
            // Twin: the densest film picked lays another picture, so the first one found again is laid anew.
            assert!((ends(&core).0.0[1] - first.0.0[1]).abs() > 0.1);
            core.set_whites(Whites::Film).unwrap();
            core.set_camera_matrix(false).expect("the other decode");
            core.pick_base(dense.0, dense.1).expect("the densest there");
            core.set_camera_matrix(true).expect("back");
            core.pick_base(film.0, film.1).expect("bare film again");
            let again = ends(&core);
            assert_eq!(again.0, first.0, "on its film");
            assert!(again.1.iter().zip(&first.1).all(|(a, b)| near(a, b)), "{:?} for {:?}", again.1, first.1);
            core.set_whites(Whites::Extremes).unwrap();
            assert_eq!(ends(&core).0, first_lights.0, "on its lights");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A channel stretched by hand narrows from its black alone; a base picked again and the whites placed otherwise keep it
    /// as a share of the span they lay.
    #[test]
    fn a_stretch_stays_a_share_of_the_span_through_picks_and_whites() {
        use crate::roll::Whites;
        let Some((root, core)) = roll("loose-stretch", 0, None) else { return crate::skipped("SKIPPED the stretch: no device") };
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
        std::fs::create_dir_all(&scans).unwrap();
        let negative = scans.join("C.png");
        image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
            true => image::Rgb([214, 140, 96]),
            false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
        })
        .save(&negative)
        .unwrap();
        core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
        core.ask_photo(0);
        core.open_photo(0).expect("opened");
        core.pick_base(0.1, 0.5).expect("a pick");
        let spans = |core: &crate::Core| core.lock().settings().levels.windows().map(|w| w.white - w.black);
        let share = |core: &crate::Core| {
            let r = core.lock().settings().roll_reference.clone().unwrap();
            let own = spans(core);
            [0, 1, 2].map(|c| own[c] / ((r.white[c] - r.black[c]) * oni_settings::axis::graduation::span()))
        };
        let panel = core.panel().expect("the panel");
        assert!(panel.iter().flat_map(|b| &b.controls).any(|c| matches!(c, crate::panel::Control::Slider { id, .. } if id == "stretch.red")), "the stretch is shown");
        let black = core.lock().settings().levels.red.black;
        let (laid, shown) = (spans(&core), core.render(96, false).expect("a render"));
        core.set_slider("stretch.red".into(), 0.9).expect("the stretch moved by hand");
        let (moved, kept) = (spans(&core), share(&core));
        assert!(moved[0] < laid[0] - 1e-3 && moved[1] == laid[1] && moved[2] == laid[2], "{moved:?} from {laid:?}");
        assert_eq!(core.lock().settings().levels.red.black, black, "the anchored black stays");
        assert_ne!(core.render(96, false).unwrap().rgba, shown.rgba, "the stretch moves the picture");
        core.pick_base(0.1, 0.5).expect("picked again");
        assert!(spans(&core).iter().zip(&moved).all(|(a, b)| (a - b).abs() < 1e-4), "the same film, the same windows");
        core.set_whites(Whites::Extremes).expect("its lights");
        let there = share(&core);
        assert!((0..3).all(|c| (there[c] - kept[c]).abs() < 1e-3), "{there:?} for {kept:?}");
        // Twin: the span itself is another there, so its share is what was kept.
        assert!((0..3).any(|c| (spans(&core)[c] - moved[c]).abs() > 1e-3));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The single photos' list outlives a file away and drops only what is forgotten; a photo's tile is drawn at the side
    /// asked on what was made of it alone, whatever roll is open.
    #[test]
    fn the_single_photos_list_keeps_a_file_away_and_draws_each_tile_on_its_own_sidecar() {
        let Some((root, core)) = crate::roll::tests::prepared("loose-list") else {
            return crate::skipped("SKIPPED the single photos' list: no device or nothing read");
        };
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let (folder, apart) = (root.join("roll"), path(&root.join("support").join("Photos")));
        let (one, two) = (path(&folder.join("N1.png")), path(&folder.join("N2.png")));
        assert!(super::loose_photos(apart.clone()).is_empty(), "nothing opened alone yet");
        core.open_photos(apart.clone(), vec![one.clone(), two.clone()]).expect("two alone");
        core.open_roll(path(&folder)).expect("their roll");
        assert_eq!(super::loose_photos(apart.clone()), [one.clone(), two.clone()]);
        // Its card out, the photo leaves the pile; opening another keeps its place, and it is back with its card.
        let away = root.join("away.png");
        std::fs::rename(&two, &away).unwrap();
        assert_eq!(super::loose_photos(apart.clone()), [one.clone()]);
        assert_eq!(core.open_photos(apart.clone(), vec![one.clone()]).expect("the other alone").photos, ["N1.png"]);
        std::fs::rename(&away, &two).unwrap();
        assert_eq!(super::loose_photos(apart.clone()), [one.clone(), two.clone()]);
        core.ask_photo(0);
        core.open_photo(0).expect("the photo alone");
        core.pick_base(0.05, 0.05).expect("a pick");
        core.set_slider("lighting.exposure".into(), 1.5).expect("edited alone");
        core.open_roll(path(&folder)).expect("their roll again");
        let on_roll = core.thumbnail(1, 0).expect("the roll's tile");
        let small = core.loose_tile(apart.clone(), one.clone(), on_roll.width.max(on_roll.height)).expect("its own tile");
        assert_eq!((small.width, small.height), (on_roll.width, on_roll.height));
        assert_ne!(small.rgba, on_roll.rgba, "twin: the roll's tile is another picture");
        assert_eq!(core.loose_tile(apart.clone(), one.clone(), 200).expect("a smaller one").width, 200);
        super::forget_photos(apart.clone(), vec![one.clone()]).expect("one forgotten");
        assert_eq!(super::loose_photos(apart), [two]);
        assert!(std::path::Path::new(&one).is_file(), "the photo itself is never touched");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A gain is a translation the window follows: the photo laid on no gain renders as the one on gains whose shift its
    /// black and white carry, to a code's rounding; the gains alone, their window left, move it.
    #[test]
    fn a_gain_the_window_follows_moves_no_pixel() {
        let Some((root, core)) = roll("loose-no-gain", 0, None) else { return crate::skipped("SKIPPED the gains: no device") };
        let path = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let (scans, apart) = (root.join("dcim"), root.join("support").join("Photos"));
        std::fs::create_dir_all(&scans).unwrap();
        let negative = scans.join("C.png");
        image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
            true => image::Rgb([214, 140, 96]),
            false => image::Rgb([(200 - (x + y) / 3) as u8, (60 + x / 3) as u8, (40 + y / 2) as u8]),
        })
        .save(&negative)
        .unwrap();
        core.open_photos(path(&apart), vec![path(&negative)]).expect("a loose negative");
        core.ask_photo(0);
        core.open_photo(0).expect("opened");
        core.pick_base(0.1, 0.5).expect("a pick");
        let mut st = core.lock();
        let s = st.settings().clone();
        assert_eq!(s.gains.stops, [0.0; 3], "a photo laid on the generic film carries no gain");
        let flat = st.developed(&s, 128).unwrap();
        let gains = [-1.3f32, 0.0, 0.8];
        let by = gains.map(|g| oni_measure::auto_levels::shift(g, s.mode) * oni_settings::axis::graduation::span());
        let mut gained = s.clone();
        gained.gains.stops = gains;
        let mut windows = [&mut gained.levels.red, &mut gained.levels.green, &mut gained.levels.blue];
        for (c, w) in windows.iter_mut().enumerate() {
            w.black += by[c];
            w.white += by[c];
        }
        let furthest = |p: &crate::Picture| p.rgba.iter().zip(&flat.rgba).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(furthest(&st.developed(&gained, 128).unwrap()) <= 1, "the window followed the gains");
        // Twin: the same gains with the window left where it was move the picture.
        let mut lost = s.clone();
        lost.gains.stops = gains;
        assert!(furthest(&st.developed(&lost, 128).unwrap()) > 40);
        drop(st);
        let _ = std::fs::remove_dir_all(&root);
    }
}
