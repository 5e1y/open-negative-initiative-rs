//! `film_exposures <in.f32> <out>`: scene pixels (`w h` then f32 RGB, linear Rec. 2020) as the exposure each virtual
//! film's layers take from them, a grey at 1, one `<key>.f32` a film: what `scripts/film-tones.py` fits couplers on.

use oni_pipeline::{conversion, film};
use oni_render::cpu::{self, virtual_exposure};
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&args[0]).unwrap();
    let body = bytes.iter().position(|b| *b == b'\n').unwrap() + 1;
    let floats: Vec<f32> = bytes[body..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let out = Path::new(&args[1]);
    std::fs::create_dir_all(out).unwrap();
    for stock in VirtualStock::sheets() {
        let rest = PipelineSettings::rest(ConversionMode::Digital, true).on_stock(stock);
        let white = conversion::scene_white(&rest).expect("a digital photo's film");
        let baked = film::stock(stock);
        let mut file = bytes[..body].to_vec();
        for p in floats.chunks_exact(3) {
            let e = virtual_exposure(cpu::color_matrix([p[0], p[1], p[2], 1.0], &white), &baked.kernel, &baked.table);
            file.extend(e[..3].iter().flat_map(|v| v.to_le_bytes()));
        }
        std::fs::write(out.join(format!("{}.f32", stock.key().replace('/', "-"))), file).unwrap();
    }
}
