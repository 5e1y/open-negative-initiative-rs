//! The dust searched as the frame is read, band after band from its left: what each band ends is judged at once, so a
//! search tells how far it has gone and what it has found, and holds in the end what one reading of the whole does.

use super::{AROUND, Candidate, LEVELS, Limits, MAX_AREA, PROPOSED, PROPOSED_LEVELS, Speck, alone, gathered, holders, judged, notch, runs_of, shown_at};

/// How far past a shape its judgement reads, in pixels: the hair it is one end of, then the ground and the edges around.
const PAST: usize = 400 + AROUND;

/// A frame read so far up to a column, the pixels past it unread, and the shapes judged on it.
pub struct Search {
    limits: Limits,
    width: usize,
    pixels: Vec<[f32; 4]>,
    read: usize,
    /// The first column of the shapes still open past the last band.
    from: usize,
    /// Each shape judged, and whether it stands alone once that was asked.
    judged: Vec<(Candidate, Option<bool>)>,
}

impl Search {
    pub fn new(width: usize, height: usize, limits: Limits) -> Search {
        // An unread pixel is no number: it is neither past the window nor part of any speck.
        Search { limits, width, pixels: vec![[f32::NAN; 4]; width * height], read: 0, from: 0, judged: Vec::new() }
    }

    /// The share of the frame read.
    pub fn share(&self) -> f32 {
        self.read as f32 / self.width.max(1) as f32
    }

    /// The next `columns` of the frame, their rows top first, and every shape they end judged.
    pub fn band(&mut self, columns: usize, pixels: &[[f32; 4]]) {
        let (before, read) = (self.read, (self.read + columns).min(self.width));
        for (row, line) in self.pixels.chunks_exact_mut(self.width).zip(pixels.chunks_exact(columns.max(1))) {
            row[before..read].copy_from_slice(&line[..read - before]);
        }
        self.read = read;
        // A shape ends in the band that reads all its judgement does: each one in one band, whichever inset shows it.
        let ends = |s: &Speck, read: usize| read == self.width || s.bounds[2] as usize + PAST <= read;
        let mut open = read;
        for level in 0..PROPOSED_LEVELS {
            let runs = runs_of(&self.pixels, self.width, self.from..read, &self.limits.closed_in(LEVELS[level]));
            // A shape cut at the first column was met whole by an earlier band, which judged it or found it too wide.
            let cut = |s: &Speck| self.from > 0 && s.bounds[0] as usize == self.from;
            let shapes = gathered(&runs).into_iter().filter(|s| s.area <= MAX_AREA && !cut(s) && (before == 0 || !ends(s, before)));
            let (ended, left): (Vec<Speck>, Vec<Speck>) = shapes.partition(|s| ends(s, read));
            open = left.iter().map(|s| (s.bounds[0] as usize).saturating_sub(1)).fold(open, usize::min);
            self.judged.extend(judged(&ended, &self.pixels, self.width, &self.limits, level).into_iter().map(|c| (c, None)));
        }
        self.from = open;
        let shown = self.shown();
        let read: Vec<(usize, bool)> = shown.into_iter().filter(|&i| self.judged[i].1.is_none()).map(|i| (i, alone(&self.judged[i].0.speck, &self.pixels, self.width, &self.limits))).collect();
        for (i, stands) in read {
            self.judged[i].1 = Some(stands);
        }
    }

    /// The shapes judged that `PROPOSED` shows.
    fn shown(&self) -> Vec<usize> {
        let n = notch(PROPOSED);
        let candidates: Vec<&Candidate> = self.judged.iter().map(|(c, _)| c).collect();
        let held = holders(&candidates);
        (0..candidates.len()).filter(|&i| shown_at(candidates[i].from, held[i], n)).collect()
    }

    /// The dust found so far, the frame's left first.
    pub fn dust(&self) -> Vec<&Speck> {
        let mut found: Vec<&Speck> = self.shown().into_iter().filter(|&i| self.judged[i].1 == Some(true)).map(|i| &self.judged[i].0.speck).collect();
        found.sort_by_key(|s| (s.bounds[0], s.bounds[1]));
        found
    }
}
