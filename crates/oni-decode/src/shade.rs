//! The gain map a DNG lays over its sensor (OpcodeList2's GainMap): what its lens darkens toward the corners, given back.

/// The specification's number for a GainMap among a DNG's opcodes.
const GAIN_MAP: u32 = 9;

/// Each channel's gain on a grid over the frame, bilinear between its points and held past its edges.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shade {
    /// The grid's columns; its rows are what `gains` holds of them.
    pub(crate) columns: usize,
    /// The grid's place of a frame's pixel, across then down: its index times the first, plus the second.
    pub(crate) place: [[f32; 2]; 2],
    pub(crate) gains: Vec<[f32; 3]>,
}

/// One map as its file writes it: the sites it covers, its grid over the frame's unit square, its gains by planes.
struct Map {
    top: u32,
    left: u32,
    plane: u32,
    planes: u32,
    pitch: [u32; 2],
    points: [usize; 2],
    spacing: [f64; 2],
    origin: [f64; 2],
    deep: usize,
    gains: Vec<f32>,
}

/// Big-endian whatever the file's own order, as the specification has every opcode list.
struct Words<'a>(&'a [u8]);

impl<'a> Words<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn long(&mut self) -> Option<u32> {
        self.bytes(4)?.try_into().ok().map(u32::from_be_bytes)
    }

    fn double(&mut self) -> Option<f64> {
        self.bytes(8)?.try_into().ok().map(f64::from_be_bytes)
    }
}

impl Map {
    /// None for a map cut short, one of no point, or one a gain of which is no gain.
    fn read(words: &mut Words, (w, h): (usize, usize)) -> Option<Map> {
        let [top, left, bottom, right, plane, planes, down, across, rows, columns] = long_array(words)?;
        let [v, h_step, v0, h0] = [words.double()?, words.double()?, words.double()?, words.double()?];
        let deep = words.long()? as usize;
        let (rows, columns) = (rows as usize, columns as usize);
        let count = rows.checked_mul(columns)?.checked_mul(deep)?;
        if count == 0 || down == 0 || across == 0 {
            return None;
        }
        let gains: Vec<f32> = words.bytes(count.checked_mul(4)?)?.chunks_exact(4).map(|b| f32::from_be_bytes([b[0], b[1], b[2], b[3]])).collect();
        // A map of a part of the frame would leave its edge drawn on the picture.
        let far = |edge: u32, pitch: u32| edge as usize + 2 * pitch as usize;
        let whole = top < down && left < across && far(bottom, down) >= h && far(right, across) >= w;
        let sound = gains.iter().all(|g| g.is_finite() && *g > 0.0) && [v, h_step, v0, h0].iter().all(|s| s.is_finite());
        (whole && sound).then_some(Map { top, left, plane, planes, pitch: [down, across], points: [rows, columns], spacing: [v, h_step], origin: [v0, h0], deep, gains })
    }

    /// Whether the map covers the site at (`row`, `column`) of the sensor's pattern, its plane `plane`.
    fn covers(&self, row: u32, column: u32, plane: u32) -> bool {
        row % self.pitch[0] == self.top % self.pitch[0] && column % self.pitch[1] == self.left % self.pitch[1] && (self.plane..self.plane.saturating_add(self.planes)).contains(&plane)
    }

    /// The gain at (`v`, `h`) of the frame's unit square; the last plane of a map serves those past it.
    fn at(&self, v: f64, h: f64, plane: u32) -> f32 {
        let place = |axis: usize, at: f64| {
            let last = self.points[axis] - 1;
            let p = if self.spacing[axis] > 0.0 { ((at - self.origin[axis]) / self.spacing[axis]).clamp(0.0, last as f64) } else { 0.0 };
            let i = (p as usize).min(last);
            (i, (i + 1).min(last), (p - i as f64) as f32)
        };
        let ((r0, r1, y), (c0, c1, x)) = (place(0, v), place(1, h));
        let deep = ((plane - self.plane) as usize).min(self.deep - 1);
        let g = |r: usize, c: usize| self.gains[(r * self.points[1] + c) * self.deep + deep];
        let across = |r: usize| g(r, c0) + (g(r, c1) - g(r, c0)) * x;
        across(r0) + (across(r1) - across(r0)) * y
    }
}

fn long_array<const N: usize>(words: &mut Words) -> Option<[u32; N]> {
    let mut out = [0; N];
    for v in &mut out {
        *v = words.long()?;
    }
    Some(out)
}

/// The gain maps of `list`, an OpcodeList2, for a frame of `size`; none when one cannot be read, half a correction being none.
fn maps(list: &[u8], size: (usize, usize)) -> Option<Vec<Map>> {
    let mut words = Words(list);
    let mut maps = Vec::new();
    for _ in 0..words.long()? {
        let [opcode, _version, _flags, length] = long_array(&mut words)?;
        let mut told = Words(words.bytes(length as usize)?);
        if opcode == GAIN_MAP {
            maps.push(Map::read(&mut told, size)?);
        }
    }
    Some(maps)
}

impl Shade {
    /// What `list` lays over a frame of `size` sensor pixels whose decode holds one in `every` a side; `filters` is LibRaw's
    /// pattern of its `colors`, 0 where a pixel holds them all. None where nothing is laid.
    pub(crate) fn of(list: &[u8], size: (usize, usize), every: usize, filters: u32, colors: u32) -> Option<Shade> {
        // LibRaw's codes under 1000 name a pattern wider than a pair of pixels, which no gain map of a pair describes.
        if (1..1000).contains(&filters) {
            return None;
        }
        let maps = maps(list, size)?;
        let first = maps.first()?;
        let sites: Vec<(u32, u32, u32, usize)> = if filters == 0 {
            (0..3).map(|c| (0, 0, c.min(colors.saturating_sub(1)), c as usize)).collect()
        } else {
            (0..2).flat_map(|r| (0..2).map(move |c| (r, c, 0, crate::mosaic::colour(filters, c as usize, r as usize)))).collect()
        };
        let [rows, columns] = first.points;
        let gains = (0..rows * columns)
            .map(|i| {
                let (v, h) = (first.origin[0] + (i / columns) as f64 * first.spacing[0], first.origin[1] + (i % columns) as f64 * first.spacing[1]);
                let mut gain = [(0.0f32, 0.0f32); 3];
                for &(r, c, plane, colour) in &sites {
                    let site: f32 = maps.iter().filter(|m| m.covers(r, c, plane)).map(|m| m.at(v, h, plane)).product();
                    gain[colour] = (gain[colour].0 + site, gain[colour].1 + 1.0);
                }
                gain.map(|(sum, n)| if n > 0.0 { sum / n } else { 1.0 })
            })
            .collect();
        // A pixel's middle, in the frame's unit square, then on the grid.
        let place = |axis: usize, pixels: usize| {
            let step = if first.spacing[axis] > 0.0 { 1.0 / first.spacing[axis] } else { 0.0 };
            let side = every as f64 / pixels as f64;
            [(step * side) as f32, ((0.5 * side - first.origin[axis]) * step) as f32]
        };
        Some(Shade { columns, place: [place(1, size.0), place(0, size.1)], gains })
    }

    /// The same gains for the part of the frame that starts at (`x`, `y`), its pixels counted from there.
    pub(crate) fn from(&self, x: usize, y: usize) -> Shade {
        let moved = |[step, at]: [f32; 2], by: usize| [step, at + step * by as f32];
        Shade { place: [moved(self.place[0], x), moved(self.place[1], y)], ..self.clone() }
    }

    /// The two points of the grid's `axis` either side of pixel `i`, and its share of the second.
    fn between(&self, axis: usize, i: usize) -> (usize, usize, f32) {
        let last = if axis == 0 { self.columns - 1 } else { self.gains.len() / self.columns - 1 };
        let p = (i as f32 * self.place[axis][0] + self.place[axis][1]).clamp(0.0, last as f32);
        let a = (p as usize).min(last);
        (a, (a + 1).min(last), p - a as f32)
    }

    /// Each channel's gain at the pixel (`x`, `y`).
    pub(crate) fn at(&self, x: usize, y: usize) -> [f32; 3] {
        let ((a, b, t), (top, bottom, u)) = (self.between(0, x), self.between(1, y));
        let across = |row: usize| mixed(self.gains[row * self.columns + a], self.gains[row * self.columns + b], t);
        mixed(across(top), across(bottom), u)
    }
}

fn mixed(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// LibRaw's pattern of a sensor whose first site is red, its second green.
    const RGGB: u32 = 0x9494_9494;
    const SIZE: (usize, usize) = (80, 60);

    /// A map of 2 × 2 points over the whole frame for the sites at `site` (row, column), its gains by rows.
    fn map(site: [u32; 2], gains: [f32; 4]) -> Vec<u8> {
        let mut out: Vec<u8> = [GAIN_MAP, 0x0103_0000, 0, 92].iter().flat_map(|v| v.to_be_bytes()).collect();
        out.extend([site[0], site[1], 60, 80, 0, 1, 2, 2, 2, 2].iter().flat_map(|v| v.to_be_bytes()));
        out.extend([1.0f64, 1.0, 0.0, 0.0].iter().flat_map(|v| v.to_be_bytes()));
        out.extend(1u32.to_be_bytes());
        out.extend(gains.iter().flat_map(|v| v.to_be_bytes()));
        out
    }

    fn list(maps: &[Vec<u8>]) -> Vec<u8> {
        [(maps.len() as u32).to_be_bytes().to_vec(), maps.concat()].concat()
    }

    fn bayer() -> Vec<u8> {
        list(&[map([0, 0], [4.0, 1.0, 1.0, 1.0]), map([0, 1], [3.0, 1.0, 1.0, 1.0]), map([1, 0], [2.0, 1.0, 1.0, 1.0]), map([1, 1], [1.5, 1.0, 1.0, 2.0])])
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|c| (a[c] - b[c]).abs() < 0.06)
    }

    #[test]
    fn each_channel_takes_the_gain_of_its_own_sites() {
        let of = |filters: u32| Shade::of(&bayer(), SIZE, 1, filters, 3).unwrap();
        let shade = of(RGGB);
        // The first corner's green lies midway between its two sites'; the last corner's blue is its own.
        assert!(near(shade.at(0, 0), [4.0, 2.5, 1.5]), "{:?}", shade.at(0, 0));
        assert!(near(shade.at(79, 59), [1.0, 1.0, 2.0]), "{:?}", shade.at(79, 59));
        assert!(near(shade.at(39, 29), [1.75, 1.375, 1.375]), "{:?}", shade.at(39, 29));
        // Twin: a sensor whose first site is blue gives red and blue each other's gain.
        assert!(near(of(0x1616_1616).at(0, 0), [1.5, 2.5, 4.0]), "{:?}", of(0x1616_1616).at(0, 0));
    }

    #[test]
    fn a_part_and_a_half_read_the_frames_own_place() {
        let whole = Shade::of(&bayer(), SIZE, 1, RGGB, 3).unwrap();
        let part = whole.from(20, 10);
        assert!((0..3).all(|c| (part.at(5, 7)[c] - whole.at(25, 17)[c]).abs() < 1e-5));
        // Twin: the frame's own pixel of that number is elsewhere.
        assert!((part.at(5, 7)[0] - whole.at(5, 7)[0]).abs() > 0.1);
        // A pixel of a half decode lies in the middle of its four.
        let half = Shade::of(&bayer(), SIZE, 2, RGGB, 3).unwrap();
        let middle = (whole.at(24, 12)[0] + whole.at(25, 13)[0] + whole.at(24, 13)[0] + whole.at(25, 12)[0]) / 4.0;
        assert!((half.at(12, 6)[0] - middle).abs() < 1e-3);
    }

    #[test]
    fn a_list_that_cannot_be_read_whole_lays_nothing() {
        let read = |list: &[u8], size: (usize, usize)| Shade::of(list, size, 1, RGGB, 3).is_some();
        assert!(read(&bayer(), SIZE));
        assert!(!read(&bayer()[..bayer().len() - 1], SIZE), "cut short");
        assert!(!read(&list(&[map([0, 0], [1.0, 0.0, 1.0, 1.0])]), SIZE), "a gain of nothing");
        assert!(!read(&list(&[map([0, 0], [1.0, f32::NAN, 1.0, 1.0])]), SIZE), "no number");
        assert!(!read(&bayer(), (160, 120)), "a map of a part of the frame");
        assert!(!read(&[], SIZE) && !read(&0u32.to_be_bytes(), SIZE) && !read(&u32::MAX.to_be_bytes(), SIZE));
        // Another opcode beside the maps is passed over.
        let other: Vec<u8> = [8u32, 0x0103_0000, 0, 4, 7].iter().flat_map(|v| v.to_be_bytes()).collect();
        assert!(read(&list(&[other, map([0, 0], [2.0; 4])]), SIZE));
    }
}
