//! A roll's pictures brought to agree: one camera and one holder give them one size, so a photo read off it is put right by
//! the others, no pixel read again.

/// A photo's picture as shares of its scan, left, top, right and bottom, and how many times longer than high the scan is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Read {
    pub sides: [f64; 4],
    pub shape: f64,
}

/// How far two readings of one length may part, a share of the scan's long side.
const SAME: f64 = 0.012;
/// The long side over the short one of the frames cameras make, how far in its logarithm a gate stands from its own, and how
/// much more a length that makes one is heard: the holder's opening, taken for the picture on dark photos, makes none.
const GATES: [f64; 10] = [1.0, 1.235, 1.257, 1.333, 1.36, 1.5, 2.0, 2.4, 2.7, 3.0];
const GATE: f64 = 0.015;
const HEARD: f64 = 1.5;
/// The photos of one shape under which none speaks for the others.
const FEWEST: usize = 3;
/// The share of a roll's photos that make a length its own.
const OWN: usize = 6;

/// `reads` as their roll holds them: each length its photos do not share put to the one most do, from the side read right.
pub(super) fn agreed(reads: &[Read]) -> Vec<[f64; 4]> {
    let mut out: Vec<[f64; 4]> = reads.iter().map(|r| r.sides).collect();
    let mut left: Vec<usize> = (0..reads.len()).collect();
    while let Some(&first) = left.first() {
        // Photos of one shape, lying or upright, come from one camera and one holder.
        let shape = long(&reads[first]);
        let (own, rest): (Vec<usize>, Vec<usize>) = left.iter().partition(|&&i| (long(&reads[i]) / shape - 1.0).abs() < 0.01);
        left = rest;
        if own.len() < FEWEST {
            continue;
        }
        let ways = ways(&own.iter().map(|&i| reads[i]).collect::<Vec<_>>());
        let laid: Vec<[f64; 4]> = own.iter().zip(&ways).map(|(&i, way)| way.lay(reads[i].sides)).collect();
        // Along the short side, then the long one, both in shares of the long one: a film's width is the surer.
        let (down, high) = settled(laid.iter().map(|r| (r[1] / shape, r[3] / shape)).collect(), 1.0 / shape, None);
        let (across, _) = settled(laid.iter().map(|r| (r[0], r[2])).collect(), 1.0, high);
        for (((&i, way), x), y) in own.iter().zip(&ways).zip(across).zip(down) {
            out[i] = way.back([x.0, y.0 * shape, x.1, y.1 * shape]);
        }
    }
    out
}

fn long(r: &Read) -> f64 {
    r.shape.max(1.0 / r.shape)
}

/// How a scan lies: down, or upright and turned one way or the other to lie as the others.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Lying,
    Left,
    Right,
}

impl Way {
    fn lay(self, r: [f64; 4]) -> [f64; 4] {
        match self {
            Way::Lying => r,
            Way::Left => [r[1], 1.0 - r[2], r[3], 1.0 - r[0]],
            Way::Right => [1.0 - r[3], r[0], 1.0 - r[1], r[2]],
        }
    }

    fn back(self, r: [f64; 4]) -> [f64; 4] {
        match self {
            Way::Lying => r,
            Way::Left => Way::Right.lay(r),
            Way::Right => Way::Left.lay(r),
        }
    }
}

/// The way each of `own` is laid: an upright one the way that brings its picture nearest to the lying ones'.
fn ways(own: &[Read]) -> Vec<Way> {
    let lying: Vec<[f64; 4]> = own.iter().filter(|r| r.shape >= 1.0).map(|r| r.sides).collect();
    let home: [f64; 4] = std::array::from_fn(|s| if lying.is_empty() { 0.0 } else { median(lying.iter().map(|r| r[s]).collect()) });
    let far = |r: &Read, way: Way| way.lay(r.sides).iter().zip(home).map(|(a, b)| (a - b).abs()).sum::<f64>();
    let way = |r: &Read| match r.shape >= 1.0 {
        true => Way::Lying,
        false if lying.is_empty() || far(r, Way::Left) <= far(r, Way::Right) => Way::Left,
        false => Way::Right,
    };
    own.iter().map(way).collect()
}

/// One direction's `spans`, each a start and an end: those off the length most share laid at it, up to `end`, the scan's, and
/// that length; a length that makes a camera's frame with `facing`, the other direction's, is heard louder.
fn settled(mut spans: Vec<(f64, f64)>, end: f64, facing: Option<f64>) -> (Vec<(f64, f64)>, Option<f64>) {
    let length: Vec<f64> = spans.iter().map(|s| s.1 - s.0).collect();
    // A picture that reaches the scan's edge may be cut there: it speaks only where most do.
    let whole: Vec<usize> = (0..spans.len()).filter(|&i| spans[i].0 > 1e-3 && spans[i].1 < end - 1e-3).collect();
    let heard = if whole.len() * 2 >= spans.len() { whole } else { (0..spans.len()).collect() };
    let gated = |l: f64| facing.is_some_and(|f| GATES.iter().any(|g| ((l / f).ln().abs() - g.ln()).abs() < GATE));
    let votes = |l: f64| if gated(l) { HEARD } else { 1.0 } * heard.iter().map(|&i| (1.0 - (length[i] - l).abs() / SAME).max(0.0)).sum::<f64>();
    let Some(lead) = heard.iter().map(|&i| length[i]).max_by(|a, b| votes(*a).total_cmp(&votes(*b)).then(a.total_cmp(b))) else { return (spans, None) };
    let good: Vec<usize> = heard.iter().copied().filter(|&i| (length[i] - lead).abs() < SAME / 2.0).collect();
    if good.len() < 2.max(spans.len().div_ceil(OWN)) {
        return (spans, None);
    }
    let shared = median(good.iter().map(|&i| length[i]).collect());
    let middle = |i: usize| (spans[i].0 + spans[i].1) / 2.0;
    let home = median(good.iter().map(|&i| middle(i)).collect());
    let reach = (3.0 * median(good.iter().map(|&i| (middle(i) - home).abs()).collect())).max(SAME);
    for (span, own) in spans.iter_mut().zip(length) {
        if (own - shared).abs() < SAME / 2.0 {
            continue;
        }
        // The side read right leaves the picture where the others lie; where neither does, it lies where they do.
        let (from, to) = (span.0 + shared / 2.0, span.1 - shared / 2.0);
        let nearest = if (from - home).abs() <= (to - home).abs() { from } else { to };
        let at = if (nearest - home).abs() < reach { nearest } else { home };
        *span = ((at - shared / 2.0).max(0.0), (at + shared / 2.0).min(end));
    }
    (spans, Some(shared))
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    (values[values.len() / 2] + values[(values.len() - 1) / 2]) / 2.0
}
