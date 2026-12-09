//! Edit Together as a contact sheet: the sheet's black under its frames, its logo, and each
//! frame's place on its roll, in amber under its picture as a film's edge print.

use super::*;
use crate::{EdgeNumber, SheetBox};
use super::plate::{Inks, Lettering};

impl Ctl {
    /// Each frame's place on its roll, read off this thread.
    pub(super) fn number_frames(&self, id: &Asked) {
        let Some(paths) = self.state.borrow().together.as_ref().map(|g| g.paths.clone()) else { return };
        let folders = self.roll_folders(&paths);
        if let Some(w) = self.window() {
            w.global::<Canvas>().set_together(true);
        }
        let id = id.clone();
        std::thread::spawn(move || {
            let numbers = ranks(&paths, &folders);
            with_shell(move |c| c.numbers_landed(id, numbers));
        });
    }

    /// The sheet's inks as the canvas sets them.
    pub(in crate::app) fn inks(&self) -> Option<Inks> {
        let w = self.window()?;
        let c = w.global::<Canvas>();
        let set = c.get_inks();
        let srgb = |ink: slint::Color| [ink.red(), ink.green(), ink.blue()].map(|v| f32::from(v) / 255.0);
        let numbers = Lettering { ink: srgb(set.number), weight: c.get_number_weight() as f32 };
        Some(Inks { ground: srgb(set.ground), numbers, logo: srgb(set.logo) })
    }

    /// The logo of a sheet whose band is `band` wide, drawn off this thread; none under fewer than a row.
    pub(super) fn draw_logo(&self, id: &Asked, band: Option<usize>) {
        if let Some(w) = self.window() {
            w.global::<Canvas>().set_logo(slint::Image::default());
        }
        let (Some(band), Some(inks)) = (band, self.inks()) else { return };
        let id = id.clone();
        std::thread::spawn(move || {
            let plate = super::logo::drawn(band, inks.logo);
            let logo = (plate.rgba8(), plate.width, plate.height);
            with_shell(move |c| c.logo_landed(id, logo));
        });
    }

    fn logo_landed(&self, id: Asked, (bytes, width, height): (Vec<u8>, usize, usize)) {
        let current = self.state.borrow().together.as_ref().is_some() && id.current();
        if let (true, Some(w)) = (current, self.window()) {
            w.global::<Canvas>().set_logo(image(&bytes, width, height));
        }
    }

    /// Each folder of `paths` with its photos in shooting order, which `ranks` numbers them by.
    pub(in crate::app) fn roll_folders(&self, paths: &[String]) -> HashMap<String, Vec<String>> {
        let s = self.state.borrow();
        let folders: HashSet<String> = paths.iter().map(|p| oni_library::paths::parent(p)).collect();
        folders.into_iter().map(|f| (f.clone(), s.archive.as_ref().map(|a| a.folder_photos(&f)).unwrap_or_default())).collect()
    }

    fn numbers_landed(&self, id: Asked, numbers: Vec<Option<usize>>) {
        let shown = match self.state.borrow_mut().together.as_mut() {
            Some(g) if id.current() => {
                g.numbers = numbers;
                Some(g.shown)
            }
            _ => None,
        };
        let Some(shown) = shown else { return };
        if let Some(shown) = shown {
            self.lay_sheet(shown);
        }
    }

    /// The sheet's black where the view lays the full sheet (`sheet`, in canvas pixels), and each
    /// number under its picture, sized as the sheet is; those off the canvas are left out.
    pub(super) fn publish_numbers(&self, sheet: Area, full_width: f64) {
        let (Some(w), Some(view)) = (self.window(), self.canvas_size()) else { return };
        let density = f64::from(w.window().scale_factor());
        let k = sheet.2 / full_width.max(1.0);
        let (laid, band) = {
            let s = self.state.borrow();
            let Some(g) = s.together.as_ref() else { return };
            (under(&g.numbers, &g.sheet.pictures), g.sheet.band)
        };
        let (size, number_band) = (NUMBER as f64 * k, MARGIN as f64 * k);
        let points = |v: f64| (v / density) as f32;
        let numbers: Vec<EdgeNumber> = laid
            .into_iter()
            .map(|(x, y, n)| (sheet.0 + x * k, sheet.1 + y * k, n))
            .filter(|(x, y, _)| *x < view.0 && *y < view.1 && *x + 4.0 * size > 0.0 && *y + number_band > 0.0)
            .map(|(x, y, n)| EdgeNumber { x: points(x), y: points(y), text: n.to_string().into() })
            .collect();
        let c = w.global::<Canvas>();
        c.set_sheet(SheetBox { x: points(sheet.0), y: points(sheet.1), width: points(sheet.2), height: points(sheet.3) });
        c.set_number_size(points(size));
        c.set_number_band(points(number_band));
        let (hx, hy, hw, hh) = band.unwrap_or_default();
        c.set_logo_box(SheetBox { x: points(sheet.0 + hx * k), y: points(sheet.1 + hy * k), width: points(hw * k), height: points(hh * k) });
        if let Some(m) = moved_to(&c.get_numbers(), numbers) {
            c.set_numbers(m);
        }
    }

    /// Back to one frame: the canvas's own ground, no numbers.
    pub(super) fn unnumbered(&self) {
        let Some(w) = self.window() else { return };
        let c = w.global::<Canvas>();
        c.set_together(false);
        c.set_numbers(ModelRc::default());
        c.set_logo(slint::Image::default());
    }
}

/// The model rewritten in place when it holds as many numbers, so a pan keeps every label; else a new one.
fn moved_to(model: &ModelRc<EdgeNumber>, numbers: Vec<EdgeNumber>) -> Option<ModelRc<EdgeNumber>> {
    match model.as_any().downcast_ref::<VecModel<EdgeNumber>>() {
        Some(kept) if kept.row_count() == numbers.len() => {
            for (i, n) in numbers.into_iter().enumerate() {
                if kept.row_data(i).as_ref() != Some(&n) {
                    kept.set_row_data(i, n);
                }
            }
            None
        }
        _ => Some(ModelRc::new(VecModel::from(numbers))),
    }
}
