//! The Details tab's loupe: the full resolution's region about the view's centre at the loupe's ratio, rendered beside
//! the canvas's render and encoded by its display kernel.

use super::{Buffer, Gpu, Job};
use crate::ds::theme;
use oni_engine::display::{self, Params, Screen};
use oni_engine::render::Negative;

/// The loupe's picture: its buffer, its size in drawable pixels and the ratio it is shown at.
pub type Band = (Buffer, (u32, u32), f64);

impl Gpu {
    /// The job's loupe, once the full resolution is built; none while it is not, or where the job asks none.
    pub(super) fn loupe(&mut self, negative: &Negative, whole: Option<&oni_graph::Source>, job: &Job, seq: u64) -> Result<Option<Band>, String> {
        let (Some((drawable, m)), Some(full)) = (job.loupe, whole) else { return Ok(None) };
        let Some((source, _)) = self.engine.lock()?.loupe((full, negative.seed), &job.settings, &job.viewport, drawable, m)? else { return Ok(None) };
        let e = source.extent();
        let (buffer, texture) = self.loupes.next(&self.device.device, (e.w, e.h))?;
        let k = Params { ground: display::ground(theme::canvas_codes()), ..Params::new(Screen::DisplayP3, e.w, e.h, seq as u32) };
        let view = source.view().ok_or("a loupe is one texture")?;
        self.display.run(&self.device.device, &self.device.queue, view, &k, &texture);
        Ok(Some((buffer, (e.w, e.h), m)))
    }
}
