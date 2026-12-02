//! The Zone System's cells on the GPU against oni-render's scalar reference: uneven cells, alpha and the screen's clip.

mod common;

use common::{V4, graph, judge, noise};
use oni_graph::{Image, Rect};
use oni_pipeline::stages::ZoneSums;
use oni_render::{LUMA, ZoneCells, cpu};

/// Display P3's way in from linear Rec. 2020 and back, rounded as the app's screen gives them.
const TO: [[f32; 3]; 3] = [[1.3435, -0.2822, -0.0613], [-0.0653, 1.0758, -0.0105], [0.0028, -0.0196, 1.0168]];
const BACK: [[f32; 3]; 3] = [[0.7539, 0.1986, 0.0476], [0.0457, 0.9418, 0.0125], [-0.0012, 0.0176, 0.9836]];

#[test]
fn the_cells_match_their_reference_on_uneven_bounds_alpha_and_the_screen_s_clip() {
    let Some(mut g) = graph("the_cells_match_their_reference_on_uneven_bounds_alpha_and_the_screen_s_clip") else { return };
    // Light past the screen's gamut both ways and alpha past either end, on an extent off the origin.
    let extent = Rect::new(13, 7, 101, 67);
    let pixels: Vec<V4> = noise(extent.w, extent.h, 21, -0.3, 1.6).into_iter().zip(noise(extent.w, extent.h, 22, -0.2, 1.3)).map(|(p, a)| [p[0], p[1], p[2], a[0]]).collect();
    let input = g.upload_at(extent, &pixels).unwrap();
    let picture = oni_render::Image::new(extent.w as usize, extent.h as usize, pixels.clone());
    let k = ZoneCells::new([extent.x, extent.y], [extent.w, extent.h], TO, BACK);
    assert_eq!(k.grid, [32, 21], "uneven cells: 101 and 67 pixels over 32 and 21");
    let image = Image::new(&input).then(ZoneSums(k));
    assert_eq!(image.extent(), Rect::new(0, 0, 32, 21));
    let out = g.render(&image, image.extent(), None).unwrap();
    let reference = cpu::zone_cells(&picture, &k);
    // Twins: Rec. 709's weights on the light, and every sample counted whole whatever its alpha.
    let rec709 = cpu::zone_cells(&picture, &ZoneCells { luma: [0.2126, 0.7152, 0.0722], ..k });
    judge("zone cells, the luminance's weights", &out, &reference, &rec709);
    let opaque = cpu::zone_cells(&oni_render::Image::new(picture.width, picture.height, pixels.iter().map(|p| [p[0], p[1], p[2], 1.0]).collect()), &k);
    judge("zone cells, alpha", &out, &reference, &opaque);
    // The clip itself: the same light unclipped lands elsewhere.
    let raw: f32 = pixels.iter().map(|p| p[3].clamp(0.0, 1.0) * (LUMA[0] * p[0] + LUMA[1] * p[1] + LUMA[2] * p[2])).sum();
    let summed: f32 = reference.iter().map(|c| c[0]).sum();
    assert!((raw - summed).abs() > 1.0, "twin: the clip moved the light ({raw} against {summed})");
    // A region of cells is the cut of the whole: the stage names every pixel its cells read.
    let part = Rect::new(5, 3, 9, 11);
    let cut = g.render(&image, part, None).unwrap();
    let want: Vec<V4> = (part.y..part.bottom()).flat_map(|y| (part.x..part.right()).map(move |x| (x, y))).map(|(x, y)| out[(y * 32 + x) as usize]).collect();
    let shifted: Vec<V4> = (part.y..part.bottom()).flat_map(|y| (part.x..part.right()).map(move |x| (x, y))).map(|(x, y)| out[(y * 32 + x + 1) as usize]).collect();
    judge("zone cells, a region", &cut, &want, &shifted);
}
