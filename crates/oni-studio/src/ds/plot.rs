//! An editor's drawing over its plot: lines traced as paths and points as discs, in the plot's own points.

use gpui::{BorderStyle, Bounds, Corners, Edges, Hsla, IntoElement, PathBuilder, Styled, canvas, point, quad, size};

/// A line through `points`, dashed when `dash` names its length.
pub struct Stroke {
    pub points: Vec<(f64, f64)>,
    pub colour: Hsla,
    pub width: f32,
    pub dash: Option<f32>,
}

/// A point: a disc of `size`, its edge drawn inside it when it has one.
pub struct Disc {
    pub at: (f64, f64),
    pub size: f32,
    pub fill: Hsla,
    pub edge: Option<(Hsla, f32)>,
}

impl Stroke {
    pub fn new(points: Vec<(f64, f64)>, colour: Hsla, width: f32) -> Stroke {
        Stroke { points, colour, width, dash: None }
    }
}

/// The plot's quarter lines across and down, under every curve.
pub fn quarters(w: f64, h: f64, colour: Hsla) -> Vec<Stroke> {
    let lines = (1..4).map(|i| f64::from(i) / 4.0).flat_map(|f| [vec![(f * w, 0.0), (f * w, h)], vec![(0.0, f * h), (w, f * h)]]);
    lines.map(|l| Stroke::new(l, colour, 1.0)).collect()
}

/// A ring of `radius` around `centre`, as a closed line.
pub fn ring(centre: (f64, f64), radius: f64) -> Vec<(f64, f64)> {
    (0..=96).map(|i| f64::from(i) / 96.0 * std::f64::consts::TAU).map(|a| (centre.0 + radius * a.cos(), centre.1 + radius * a.sin())).collect()
}

/// The drawing laid over its parent, whose size it fills.
pub fn overlay(strokes: Vec<Stroke>, discs: Vec<Disc>) -> impl IntoElement {
    let paint = move |bounds: Bounds<gpui::Pixels>, (): (), window: &mut gpui::Window, _: &mut gpui::App| {
        let o = bounds.origin;
        let at = |(x, y): (f64, f64)| point(o.x + gpui::px(x as f32), o.y + gpui::px(y as f32));
        for s in &strokes {
            let mut path = PathBuilder::stroke(gpui::px(s.width));
            if let Some(d) = s.dash {
                path = path.dash_array(&[gpui::px(d), gpui::px(d)]);
            }
            let Some((first, rest)) = s.points.split_first() else { continue };
            path.move_to(at(*first));
            rest.iter().for_each(|p| path.line_to(at(*p)));
            if let Ok(path) = path.build() {
                window.paint_path(path, s.colour);
            }
        }
        for d in &discs {
            let (c, r) = (at(d.at), gpui::px(d.size / 2.0));
            let laid = Bounds::new(point(c.x - r, c.y - r), size(gpui::px(d.size), gpui::px(d.size)));
            let (edge, width) = d.edge.unwrap_or((d.fill, 0.0));
            window.paint_quad(quad(laid, Corners::all(r), d.fill, Edges::all(gpui::px(width)), edge, BorderStyle::Solid));
        }
    };
    canvas(|_, _, _| (), paint).absolute().top_0().left_0().size_full()
}
