//! The loupe: a square of the photo developed as the screen shows it, larger.

use super::*;

#[uniffi::export]
impl Core {
    /// The open photo as shown, Compare left out: a square of `side` pixels centred on its point `x`, `y`, fractions from
    /// its top left, at `magnify` times the scale shown. It reads what is resident, never building the full resolution.
    pub fn loupe(&self, x: f64, y: f64, magnify: f64, side: u32) -> Done<Picture> {
        let (look, side) = (self.screens.look(), side.max(1));
        if look.stage.size.0 < 1.0 || look.stage.size.1 < 1.0 {
            return Err(failed(tr("The photo is not on the screen.")));
        }
        let mut st = self.lock();
        let (path, settings) = (st.path()?, st.settings().clone());
        let negative = st.negative()?;
        let full = negative.shown(&settings);
        let scale = magnify * Framing { full, ..look.framing() }.scale(&look.viewport);
        let reading = Reading::of(&settings);
        let whole = self.screens.whole.lock().ok().and_then(|w| w.as_ref().filter(|(p, r, _)| *p == path && *r == reading).map(|(.., s)| s.clone()));
        let at = Square { x, y, scale, side };
        let (source, placed) = st.engine.lock()?.magnified(&negative, &settings, &at.view(full, whole))?;
        drop(st);
        self.square(&source, placed, side)
    }
}

/// A square of `side` pixels centred on a photo's point `x`, `y`, in fractions, at `scale`, 1 a full-resolution pixel each.
pub(crate) struct Square {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub side: u32,
}

impl Square {
    /// The view of a photo of `full` pixels that shows it, read on `whole` where one is held.
    pub fn view(&self, full: (f64, f64), whole: Option<Source>) -> render::View {
        let viewport = Viewport { scale: Some(self.scale), offset: ((0.5 - self.x) * full.0 * self.scale, (0.5 - self.y) * full.1 * self.scale) };
        let size = f64::from(self.side);
        render::View { viewport, size: (size, size), full: whole, coarse: false, edit: false }
    }
}

impl Core {
    /// A square's render read back as the screen encodes it, `placed` in its `side` pixels.
    pub(crate) fn square(&self, source: &Source, placed: Option<render::Placed>, side: u32) -> Done<Picture> {
        let e = source.extent();
        let picture = source.view().ok_or_else(|| failed(tr("A loupe's region is one texture.")))?;
        let s = &self.screens;
        let target = display::Gpu::target(&s.device, e.w, e.h);
        {
            let mut kernel = s.loupe.lock().unwrap_or_else(PoisonError::into_inner);
            let kernel = kernel.get_or_insert_with(|| display::Gpu::new(&s.device));
            kernel.run(&s.device, &s.queue, picture, &Params::new(Screen::Srgb, e.w, e.h, 0), &target);
        }
        let region = display::read_back(&s.device, &s.queue, &target, e.w, e.h).ok_or_else(|| failed(tr("The loupe could not be read back.")))?;
        let size = f64::from(side);
        let laid = placed.map_or((0.0, 0.0, size, size), |p| (p.x, p.y, p.width, p.height));
        let side = side as usize;
        Ok(Picture::of((laid_on_ground(&region, (e.w as usize, e.h as usize), laid, side), side, side)))
    }
}

/// `region`'s RGBA pixels of `size` laid at `laid`, `x`, `y`, `w`, `h` in a square of `side` pixels, each pixel the
/// nearest the region holds, the rest ONI's ground.
fn laid_on_ground(region: &[u8], size: (usize, usize), (x, y, w, h): (f64, f64, f64, f64), side: usize) -> Vec<u8> {
    let ground = (GROUND * 255.0).round() as u8;
    let mut out = Vec::with_capacity(side * side * 4);
    for row in 0..side {
        for column in 0..side {
            let (u, v) = ((column as f64 + 0.5 - x) / w, (row as f64 + 0.5 - y) / h);
            if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                let (i, j) = (((u * size.0 as f64) as usize).min(size.0 - 1), ((v * size.1 as f64) as usize).min(size.1 - 1));
                out.extend_from_slice(&region[(j * size.0 + i) * 4..][..4]);
            } else {
                out.extend([ground, ground, ground, 255]);
            }
        }
    }
    out
}
