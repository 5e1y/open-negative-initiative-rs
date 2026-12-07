//! The background threads: the thumbnails painter and the disk reader, and the render helpers they share.

use super::*;

/// The tiles Slint was last given, read back by the checks.
/// The tiles laid in the grid, its empty slots left out.
pub fn tiles(window: &MainWindow) -> Vec<Tile> {
    let model = window.global::<Library>().get_tiles();
    (0..model.row_count()).filter_map(|i| model.row_data(i)).filter(|t| t.width > 0.0).collect()
}

/// The display kernel's block with the screen gamut's stripes when they are on, laid by where the
/// texture sits on the canvas, so they keep one size on screen whatever the zoom.
pub(super) fn zebra(s: &State, k: Params, placed: Option<Placed>, texels: u32, canvas: Option<(f64, f64)>) -> Params {
    if !s.screen_gamut {
        return k;
    }
    let started = *CLOCK.get_or_init(Instant::now);
    let height = canvas.map_or(f64::from(k.height), |c| c.1) as f32;
    let (origin, stretch) = placed.map_or(((0.0, 0.0), 1.0), |p| ((p.x as f32, p.y as f32), (p.width / f64::from(texels.max(1))) as f32));
    let phase = oni_colour::gamut::phase(started.elapsed().as_secs_f64());
    k.striped(display::Zebra { origin, stretch, canvas_height: height.max(1.0), phase })
}

/// The display kernel's block on the ground its texture's clear texels show: the sheet's black while
/// frames show together, the gaps between them too; else the canvas's grey, a turned photo's corners its own.
pub(super) fn grounded(s: &State, w: &MainWindow, k: Params) -> Params {
    Params { ground: if s.together.is_some() { 0.0 } else { canvas_ground(w) }, ..k }
}

/// The canvas's grey in the appearance the window wears, as the display kernel's ground.
pub(super) fn canvas_ground(w: &MainWindow) -> f32 {
    let c = w.global::<crate::DS>().get_palette_canvas();
    display::ground([c.red(), c.green(), c.blue()])
}

/// The stripes' clock, as Swift reads `CACurrentMediaTime`.
static CLOCK: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// A frame decoded on the calling thread, the CPU's part, then laid on the GPU as its preview.
pub(super) fn prepared(engine: &Shared, path: &str, reading: render::Reading) -> Result<Arc<Negative>, String> {
    prepared_keeping(engine, path, reading).map(|(negative, _)| negative)
}

/// `prepared`, with the full resolution when the decode read it whole.
pub(super) fn prepared_keeping(engine: &Shared, path: &str, reading: render::Reading) -> Result<(Arc<Negative>, Option<oni_graph::Source>), String> {
    prepared_timed(engine, path, reading).map(|(prepared, _)| prepared)
}

/// `prepared_keeping`, with how long the decode and its laying on the GPU each took.
pub(super) fn prepared_timed(engine: &Shared, path: &str, reading: render::Reading) -> Result<((Arc<Negative>, Option<oni_graph::Source>), [Duration; 2]), String> {
    let asked = Instant::now();
    let decoded = render::decode(Path::new(path), reading)?;
    let read = asked.elapsed();
    let (negative, full) = engine.prepare_keeping(decoded)?;
    Ok(((Arc::new(negative), full), [read, asked.elapsed() - read]))
}

/// The thumbnails' engine: one apart on the editor's device, laying the editor's proof. A thumbnail holds its engine through
/// its GPU's run and readback, 12 to 35 ms warm and up to 0.3 s while kernels compile, which no editor render then waits behind.
fn own_engine(editor: &Shared) -> Shared {
    let Ok(apart) = editor.apart() else { return editor.clone() };
    let proof = editor.lock().ok().and_then(|e| e.proof.wanted.clone());
    if let Ok(mut e) = apart.lock() {
        e.proof.wanted = proof;
    }
    apart
}

/// The renderer's thread for thumbnails: an edit's redraw first, then the pass's next photo, each
/// waiting while a hand holds a control, so a drag never shares the GPU with the gallery.
pub(super) fn paint(painter: Painter, editor: Shared, previews: Arc<Mutex<Previews>>, hands: Arc<AtomicUsize>, support: PathBuf, screen: Screen) {
    use crate::ticket::Asked;
    enum Next {
        Redraw(String, Option<String>),
        Pass(Asked, Vec<(String, String)>, Vec<String>),
        Fill(Asked, String, String),
        Rest,
    }
    std::thread::Builder::new()
        .name("thumbnails".into())
        .spawn(move || {
            crate::decode_gate::in_background();
            // Made at the first thumbnail, once the shell has laid the editor's proof.
            let mut engine: Option<Shared> = None;
            // Whether its engine still keeps what the last thumbnails left: its idle textures, outputs and caches.
            let mut kept = false;
            let mut current: Option<(Asked, VecDeque<(String, String)>)> = None;
            let mut seed = 0u32;
            loop {
                let next = {
                    let (lock, wake) = &*painter;
                    let mut paint = lock.lock().expect("painter");
                    paint.drawing = None;
                    loop {
                        if let Some((path, known)) = paint.redraws.pop_front() {
                            paint.drawing = Some(path.clone());
                            break Next::Redraw(path, known);
                        }
                        if let Some((g, rows, gone)) = paint.pass.take() {
                            break Next::Pass(g, rows, gone);
                        }
                        if let Some((g, queue)) = current.as_mut()
                            && let Some((path, fingerprint)) = queue.pop_front()
                        {
                            break Next::Fill(g.clone(), path, fingerprint);
                        }
                        if kept {
                            break Next::Rest;
                        }
                        paint = wake.wait(paint).expect("painter");
                    }
                };
                let (pass, path, fingerprint) = match next {
                    // Nothing left to draw: the engine lets its textures go, the editor's memory to use.
                    Next::Rest => {
                        if let Some(Ok(mut e)) = engine.as_ref().map(Shared::lock) {
                            e.trim();
                        }
                        kept = false;
                        continue;
                    }
                    Next::Pass(g, rows, gone) => {
                        let (held, absent): (Vec<_>, Vec<_>) = rows.into_iter().partition(|(_, f)| thumbnails::is_held(&support, f));
                        let unreachable = gone.iter().filter(|f| !thumbnails::is_held(&support, f)).count();
                        let counts = (held.len(), absent.len());
                        current = Some((g.clone(), absent.into()));
                        with_shell(move |c| c.pass_counted(g, counts.0, counts.1, unreachable));
                        continue;
                    }
                    Next::Fill(g, path, fingerprint) => {
                        if !g.current() {
                            current = None;
                            continue;
                        }
                        (Some(g), path, fingerprint)
                    }
                    Next::Redraw(path, known) => {
                        let Some(fingerprint) = known.or_else(|| oni_library::relink::fingerprint(Path::new(&path))) else {
                            let name = stem(&path);
                            with_shell(move |c| c.thumb_landed(None, String::new(), Err(tr("its file is unreachable").into()), name));
                            continue;
                        };
                        (None, path, fingerprint)
                    }
                };
                while hands.load(Ordering::Relaxed) > 0 {
                    std::thread::sleep(Duration::from_millis(20));
                }
                // A format no reader takes fails without a word: its tile's seal says why.
                if !oni_decode::named_decodable(Path::new(&path)) && oni_decode::unsupported_format(Path::new(&path)).is_some() {
                    let name = stem(&path);
                    with_shell(move |c| c.thumb_landed(pass, fingerprint, Err(String::new()), name));
                    continue;
                }
                seed = seed.wrapping_add(1);
                let engine = engine.get_or_insert_with(|| own_engine(&editor));
                kept = true;
                let drawn = drawn(engine, &previews, &path, screen, seed, (support.as_path(), fingerprint.as_str())).and_then(|(jpeg, srgb)| {
                    if let Some(jpeg) = jpeg {
                        thumbnails::persist(&support, &fingerprint, &jpeg).map_err(|e| e.to_string())?;
                    }
                    Ok(srgb)
                });
                let name = stem(&path);
                with_shell(move |c| c.thumb_landed(pass, fingerprint, drawn, name));
            }
        })
        .expect("thumbnail thread");
}

/// The photo through the per-pixel pipeline on `settings`, `side` on its long side, in linear light,
/// and the pipeline's own time.
fn developed(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, settings: &oni_settings::PipelineSettings, side: usize) -> Result<(render::Linear, Duration), String> {
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    let reading = render::Reading::of(settings);
    let known = previews.lock().expect("previews").get(path, &reading);
    let negative = match known {
        Some(n) => n,
        None => {
            // A RAW read at half size, a third of the second: kept for the editor only when it was read whole.
            let decoded = render::decode_for(Path::new(path), reading.clone(), render::PREVIEW_SIDE)?;
            let halved = mosaic && decoded.full_width > decoded.linear.width as f64;
            let n = Arc::new(engine.prepare(decoded)?);
            if !halved {
                previews.lock().expect("previews").insert(path.to_string(), reading, n.clone());
            }
            n
        }
    };
    let mut guard = engine.lock().map_err(|_| tr("the render engine failed earlier"))?;
    let started = Instant::now();
    let linear = guard.render(&negative, &settings.per_pixel_only(), Some(side))?;
    Ok((linear, started.elapsed()))
}

/// A tile's JPEG to keep, none when its file is kept as it stands, and its RGBA pixels.
type Drawn = (Option<Vec<u8>>, (Vec<u8>, usize, usize));

/// The photo's own sidecar through the per-pixel pipeline at `SIDE`, as an sRGB JPEG saying what it depicts, and its tile
/// read back from it; nothing drawn when the file `key` names already depicts the photo as it reads, that file's tile read.
pub(super) fn drawn(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, screen: Screen, seed: u32, (support, key): (&Path, &str)) -> Result<Drawn, String> {
    let asked = Instant::now();
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    let settings = oni_settings::sidecar::read(Path::new(path), mosaic).map_err(|e| e.to_string())?.settings;
    if thumbnails::depicted(support, key).is_some_and(|held| thumbnails::current(&held, &settings))
        && let Some(tile) = thumbnails::load(support, key, screen)
    {
        return Ok((None, tile));
    }
    let made = |jpeg: Vec<u8>, depicts: String, pipeline: Duration| -> Result<Drawn, String> {
        let jpeg = thumbnails::stamped(&jpeg, &depicts);
        let tile = thumbnails::decoded(&jpeg, screen).ok_or(tr("the thumbnail cannot be read back"))?;
        thumbnails::DRAWN.fetch_add(1, Ordering::Relaxed);
        timing::render(Kind::Thumbnail, &crate::anonymity::token(path), pipeline, asked.elapsed());
        Ok((Some(jpeg), tile))
    };
    // The scan as the file holds it until the frame is converted.
    if !crate::scans::is_converted(&settings)
        && let Some(jpeg) = crate::scans::scan(Path::new(path))
    {
        return made(jpeg, thumbnails::of_scan(), Duration::ZERO);
    }
    let (linear, pipeline) = developed(engine, previews, path, &settings, thumbnails::SIDE)?;
    let (w, h) = (linear.width, linear.height);
    let srgb = render::encoded(&linear, &Params::new(Screen::Srgb, w as u32, h as u32, seed), 1);
    let jpeg = thumbnails::jpeg(&srgb, w, h).ok_or(tr("the thumbnail cannot be encoded"))?;
    made(jpeg, thumbnails::of_look(&settings), pipeline)
}

/// A print for the year's summary: a converted photo as its sidecar develops it, `side` on its long
/// side, encoded for `screen`; none for a frame never converted, whose tile is its scan.
pub(super) fn print(engine: &Shared, previews: &Arc<Mutex<Previews>>, path: &str, screen: Screen, side: usize) -> Option<(Vec<u8>, usize, usize)> {
    let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
    let settings = oni_settings::sidecar::read(Path::new(path), mosaic).ok()?.settings;
    if !crate::scans::is_converted(&settings) {
        return None;
    }
    let (linear, _) = developed(engine, previews, path, &settings, side).ok()?;
    let (w, h) = (linear.width, linear.height);
    Some((render::encoded(&linear, &Params::new(screen, w as u32, h as u32, 0), 1), w, h))
}

/// The scan as its file holds it, a frame's tile until it is converted, for `screen`.
pub(super) fn scanned(path: &str, screen: Screen) -> Option<(Vec<u8>, usize, usize)> {
    thumbnails::decoded(&crate::scans::scan(Path::new(path))?, screen)
}

/// The folder's files read off this thread, the latest asked first, so a
/// scroll shows the cells under the eye before those it left.
pub(super) fn read_disk(support: PathBuf, screen: Screen) -> mpsc::Sender<String> {
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::Builder::new()
        .name("thumbnail files".into())
        .spawn(move || {
            let mut stack: Vec<String> = Vec::new();
            loop {
                if stack.is_empty() {
                    match rx.recv() {
                        Ok(f) => stack.push(f),
                        Err(_) => return,
                    }
                }
                stack.extend(rx.try_iter());
                let Some(fingerprint) = stack.pop() else { continue };
                let read = thumbnails::load(&support, &fingerprint, screen);
                with_shell(move |c| c.disk_landed(fingerprint, read));
            }
        })
        .expect("thumbnail files thread");
    tx
}

#[cfg(test)]
mod tests;
