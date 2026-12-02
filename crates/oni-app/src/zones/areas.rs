//! A zone map's areas, cells of one zone joined by their sides, the lines between them and where each one's numeral sits.

use super::ZoneMap;
use std::collections::VecDeque;
use std::fmt::Write;

/// A numeral's place: the centre of its cell in cells, and the side of the square of cells around it its area holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    pub zone: u8,
    pub x: f32,
    pub y: f32,
    pub room: u32,
}

/// Each cell's area, numbered in row order of their first cell; none for a clear cell.
pub fn areas(map: &ZoneMap) -> (Vec<Option<usize>>, usize) {
    let [cols, rows] = map.grid.map(|v| v as usize);
    let mut area = vec![None; cols * rows];
    let mut count = 0;
    for start in 0..cols * rows {
        let Some(zone) = map.cells[start].filter(|_| area[start].is_none()) else { continue };
        area[start] = Some(count);
        let mut queue = VecDeque::from([start]);
        while let Some(at) = queue.pop_front() {
            for next in sides(at, cols, rows) {
                if area[next].is_none() && map.cells[next] == Some(zone) {
                    area[next] = Some(count);
                    queue.push_back(next);
                }
            }
        }
        count += 1;
    }
    (area, count)
}

/// The cells sharing a side with `at`.
fn sides(at: usize, cols: usize, rows: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (at % cols, at / cols);
    [(x > 0).then(|| at - 1), (x + 1 < cols).then(|| at + 1), (y > 0).then(|| at - cols), (y + 1 < rows).then(|| at + cols)].into_iter().flatten()
}

/// The lines between cells of different zones, in cells, as path commands: each run along a row or a column one
/// segment. A clear cell draws no line, the picture's own edge standing there.
pub fn outline(map: &ZoneMap) -> String {
    let [cols, rows] = map.grid.map(|v| v as usize);
    let cell = |x: usize, y: usize| map.cells[y * cols + x];
    let parts = |a: Option<u8>, b: Option<u8>| a.is_some() && b.is_some() && a != b;
    let mut out = String::new();
    // Across, between row y − 1 and row y; then down, between column x − 1 and column x.
    for y in 1..rows {
        for (a, b) in runs(cols, |x| parts(cell(x, y - 1), cell(x, y))) {
            let _ = write!(out, "M {a} {y} L {b} {y} ");
        }
    }
    for x in 1..cols {
        for (a, b) in runs(rows, |y| parts(cell(x - 1, y), cell(x, y))) {
            let _ = write!(out, "M {x} {a} L {x} {b} ");
        }
    }
    out.truncate(out.trim_end().len());
    out
}

/// The runs of consecutive indices under `n` where `cut` holds, each from its first to past its last.
fn runs(n: usize, cut: impl Fn(usize) -> bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    for i in 0..=n {
        match (i < n && cut(i), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// Each area's numeral at the cell farthest from its edge, ties going to the cell nearest the area's centroid, then
/// to the first in row order; the grid's border counts as an edge.
pub fn labels(map: &ZoneMap) -> Vec<Label> {
    let [cols, rows] = map.grid.map(|v| v as usize);
    let (area, count) = areas(map);
    // Each cell's distance to its area's edge in cells, by rings: a cell beside another area or the border is 1.
    let mut depth = vec![0u32; cols * rows];
    let mut queue = VecDeque::new();
    for at in 0..cols * rows {
        let Some(a) = area[at] else { continue };
        let (x, y) = (at % cols, at / cols);
        if ring(x, y, cols, rows).any(|n| n.is_none_or(|n| area[n] != Some(a))) {
            depth[at] = 1;
            queue.push_back(at);
        }
    }
    while let Some(at) = queue.pop_front() {
        let (x, y) = (at % cols, at / cols);
        for n in ring(x, y, cols, rows).flatten() {
            if area[n] == area[at] && depth[n] == 0 {
                depth[n] = depth[at] + 1;
                queue.push_back(n);
            }
        }
    }
    let mut centroid = vec![(0.0f64, 0.0f64, 0usize); count];
    for (at, a) in area.iter().enumerate() {
        if let Some(a) = *a {
            let c = &mut centroid[a];
            (c.0, c.1, c.2) = (c.0 + (at % cols) as f64, c.1 + (at / cols) as f64, c.2 + 1);
        }
    }
    let mut best: Vec<Option<(usize, u32, f64)>> = vec![None; count];
    for (at, a) in area.iter().enumerate() {
        let Some(a) = *a else { continue };
        let c = centroid[a];
        let (dx, dy) = ((at % cols) as f64 - c.0 / c.2 as f64, (at / cols) as f64 - c.1 / c.2 as f64);
        let near = dx * dx + dy * dy;
        let better = best[a].is_none_or(|(_, d, n)| depth[at] > d || (depth[at] == d && near < n));
        if better {
            best[a] = Some((at, depth[at], near));
        }
    }
    best.into_iter()
        .flatten()
        .map(|(at, d, _)| Label { zone: map.cells[at].expect("an area's cell holds its zone"), x: (at % cols) as f32 + 0.5, y: (at / cols) as f32 + 0.5, room: 2 * d - 1 })
        .collect()
}

/// The eight cells around (`x`, `y`), none for each one past the grid's border.
fn ring(x: usize, y: usize, cols: usize, rows: usize) -> impl Iterator<Item = Option<usize>> {
    let (x, y) = (x as i64, y as i64);
    [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)].into_iter().map(move |(dx, dy)| {
        let (nx, ny) = (x + dx, y + dy);
        (nx >= 0 && ny >= 0 && nx < cols as i64 && ny < rows as i64).then(|| (ny * cols as i64 + nx) as usize)
    })
}
