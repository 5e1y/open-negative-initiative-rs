//! A picture of the window as GPUI draws it, written as a PNG: the window seen by a check or a report, with no
//! screen recording, which needs an admin's grant.

use std::path::PathBuf;

/// The next frame drawn handed to `done` as RGBA, its width and height in pixels.
pub fn grab(done: impl FnOnce(u32, u32, Vec<u8>) + Send + 'static) {
    gpui_apple::metal_renderer::request_snapshot(Box::new(move |w, h, bgra| done(w, h, bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect())));
}

/// The next frame drawn written to `path`; the process ends once written when `quit`.
pub fn take(path: PathBuf, done: impl FnOnce() + Send + 'static) {
    grab(move |w, h, rgba| {
        let written = std::fs::File::create(&path).map_err(|e| e.to_string()).and_then(|f| {
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().and_then(|mut w| w.write_image_data(&rgba)).map_err(|e| e.to_string())
        });
        if let Err(e) = written {
            eprintln!("shot: {e}");
        }
        done();
    });
}
