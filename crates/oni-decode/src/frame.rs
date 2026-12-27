//! A picture decoded, its samples held as its file gives them and turned into floats a run of rows at a time: whole in
//! floats, a 47 MP photo weighs 750 MB beside them.

use crate::Linear;

/// Writes the rows from one on, each `width` pixels long, into the run it is given.
type Rows = Box<dyn Fn(usize, &mut [[f32; 4]]) + Send + Sync>;

/// A picture as `Linear` holds it, each run of its rows made when it is asked.
pub struct Frame {
    pub width: usize,
    pub height: usize,
    rows: Rows,
}

impl Frame {
    pub fn new(width: usize, height: usize, rows: impl Fn(usize, &mut [[f32; 4]]) + Send + Sync + 'static) -> Frame {
        Frame { width, height, rows: Box::new(rows) }
    }

    /// The rows from `from` on into `out`, whole rows of the picture.
    pub fn read(&self, from: usize, out: &mut [[f32; 4]]) {
        (self.rows)(from, out);
    }

    /// The same picture, each run of its rows passed through `then`, which reads a pixel alone.
    pub fn then(self, then: impl Fn(&mut [[f32; 4]]) + Send + Sync + 'static) -> Frame {
        let Frame { width, height, rows } = self;
        Frame::new(width, height, move |from, out| {
            rows(from, out);
            then(out);
        })
    }

    /// Every row at once.
    pub fn whole(self) -> Linear {
        let mut pixels = vec![[0.0f32; 4]; self.width * self.height];
        self.read(0, &mut pixels);
        Linear { width: self.width, height: self.height, pixels }
    }
}

impl From<Linear> for Frame {
    fn from(l: Linear) -> Frame {
        let Linear { width, height, pixels } = l;
        Frame::new(width, height, move |from, out| out.copy_from_slice(&pixels[from * width..][..out.len()]))
    }
}

/// The pixels a thread is worth starting for.
const ALONE: usize = 1 << 17;

/// `run` over `out`, rows `width` long, split among the cores: each share with the place of its first row.
pub(crate) fn shared(width: usize, out: &mut [[f32; 4]], run: impl Fn(usize, &mut [[f32; 4]]) + Sync) {
    let width = width.max(1);
    let rows = out.len() / width;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(out.len().div_ceil(ALONE)).clamp(1, rows.max(1));
    let share = rows.div_ceil(threads).max(1);
    if threads == 1 {
        return run(0, out);
    }
    std::thread::scope(|scope| {
        for (i, part) in out.chunks_mut(share * width).enumerate() {
            let run = &run;
            scope.spawn(move || run(i * share, part));
        }
    });
}
