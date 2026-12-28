//! A digital photo in each of its edges, developed as the phone shows it: `film_edge <photo> <out folder> <side> [film] [turn] [lift]
//! [vignette]`, a `side` of 0 being the whole photo, as an export writes it, Black lift in light and the vignette in stops.

use oni_engine::display::{Params, Screen};
use oni_engine::export;
use oni_engine::render::{self, Device, Engine, Reading};
use oni_settings::blocks::FilmEdge;
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [photo, out, side, ..] = &args[..] else { return eprintln!("film_edge <photo> <out folder> <side> [film] [turn] [lift] [vignette]") };
    let path = Path::new(photo);
    let mut s = PipelineSettings::rest(ConversionMode::Digital, oni_decode::decodes_via_mosaic(path));
    if let Some(key) = args.get(3) {
        s = s.picking(VirtualStock::all().into_iter().find(|v| v.key() == key).expect("a film of that key"));
    }
    s.geometry.quarter_turns = args.get(4).and_then(|v| v.parse().ok()).unwrap_or(0);
    let number = |i: usize| args.get(i).map_or(0.0, |v: &String| v.parse().expect("a number"));
    (s.print.black_lift, s.vignette.stops) = (number(5), number(6));
    let decoded = render::decode_full(path, Reading::of(&s)).expect("the photo decodes");
    let device = Device::open().expect("a GPU");
    let shared = Engine::shared(&device);
    let side: usize = side.parse().expect("a side");
    let whole = |s: &PipelineSettings| {
        let full = export::render_full_beside(&shared, render::decode_full(path, Reading::of(s)).expect("the photo decodes"), s).expect("an export");
        render::Linear { width: full.width, height: full.height, pixels: full.pixels.as_chunks::<4>().0.to_vec() }
    };
    let negative = shared.prepare(decoded).expect("on the GPU");
    let edge = |film, white| FilmEdge { film, white };
    for (name, laid) in [("sans", edge(false, false)), ("film", edge(true, false)), ("blanc", edge(false, true)), ("film-blanc", edge(true, true))] {
        s.film_edge = laid;
        let linear = if side == 0 { whole(&s) } else { shared.lock().expect("the engine").render(&negative, &s, Some(side)).expect("a render") };
        let rgba = render::encoded(&linear, &Params::new(Screen::Srgb, linear.width as u32, linear.height as u32, 0), 1);
        let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let stem = path.file_stem().and_then(|v| v.to_str()).unwrap_or("photo");
        let mut file = format!("P6\n{} {}\n255\n", linear.width, linear.height).into_bytes();
        file.extend(rgb);
        std::fs::write(Path::new(out).join(format!("{stem}-{name}.ppm")), file).expect("written");
    }
}
