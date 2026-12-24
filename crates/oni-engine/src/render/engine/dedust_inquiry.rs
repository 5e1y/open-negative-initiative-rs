//! `ONI_DEDUST_INQUIRY=<folder>`: a frame's dust patches read at each stage and each definition the canvas
//! shows, dumped as raw floats for a measure outside; `ONI_DEDUST_INQUIRY_FILE` names the frame, `_OUT` the dump.
use super::*;
use oni_pipeline::corrections::PatchKey;
use std::io::Write;

struct Dump {
    out: PathBuf,
    index: std::fs::File,
}

impl Dump {
    fn put(&mut self, name: &str, region: Rect, pixels: &[[f32; 4]], scale: f64, points: &[(f64, f64)], radius: f64) {
        let data: &[u8] = bytemuck::cast_slice(pixels);
        std::fs::write(self.out.join(format!("{name}.f32")), data).expect("a dump");
        let pts: Vec<String> = points.iter().map(|(x, y)| format!("[{:.3},{:.3}]", x - f64::from(region.x), y - f64::from(region.y))).collect();
        writeln!(self.index, "{{\"name\":\"{name}\",\"w\":{},\"h\":{},\"scale\":{scale},\"radius\":{radius},\"points\":[{}]}}", region.w, region.h, pts.join(",")).expect("the index");
    }
}

#[test]
fn a_frame_s_dust_patches_read_at_each_stage_and_definition() {
    let Some(folder) = std::env::var_os("ONI_DEDUST_INQUIRY") else { return };
    let folder = PathBuf::from(folder);
    let Ok(file) = std::env::var("ONI_DEDUST_INQUIRY_FILE") else { return };
    let raw = folder.join(file);
    let out = PathBuf::from(std::env::var("ONI_DEDUST_INQUIRY_OUT").expect("a dump folder"));
    std::fs::create_dir_all(&out).unwrap();
    let mut dump = Dump { index: std::fs::File::create(out.join("index.jsonl")).unwrap(), out: out.clone() };
    let settings = oni_settings::sidecar::read(&raw, true).expect("the sidecar").settings;
    let device = Device::open().expect("a GPU");
    let mut engine = Engine::on(&device);
    engine.caches = std::env::var_os("ONI_DEDUST_INQUIRY_CACHES").map(PathBuf::from);
    engine.support = std::env::var_os("ONI_DEDUST_INQUIRY_SUPPORT").map(PathBuf::from);
    let reading = Reading::of(&settings);
    let negative = engine.prepare(decode(&raw, reading.clone()).expect("the preview decode")).expect("the preview");
    let full = engine.full(decode_full(&raw, reading).expect("the full decode")).expect("the full frame");
    let fe = full.extent();
    // Patches the caches lack are searched as the editor searches them, each on the frame healed of those before.
    if let Some(caches) = engine.caches.clone() {
        for (k, c) in settings.corrections.iter().enumerate() {
            let upstream = PipelineSettings { corrections: settings.corrections[..k].to_vec(), ..settings.clone() };
            if crate::patches::file(&caches, PatchKey::of(&settings, c)).exists() {
                continue;
            }
            let (region, size) = engine.search_region(&full, &upstream, c).expect("the region");
            let patch = crate::heal::generate(&region, c, size.0, size.1);
            crate::patches::write(&caches, PatchKey::of(&settings, c), patch.width as u32, patch.height as u32, &patch.pixels).expect("written");
            engine.forget_patch(PatchKey::of(&settings, c));
        }
    }
    println!("preview {:?}, full {:?}, full_width {}", negative.preview.extent(), fe, negative.full_width);
    for c in &settings.corrections {
        let key = PatchKey::of(&settings, c);
        println!("correction {} reading {:016x} patch on disk {}", c.id, key.reading, engine.caches.as_ref().is_some_and(|d| crate::patches::file(d, key).exists()));
    }
    let bare = PipelineSettings { corrections: Vec::new(), ..settings.clone() };
    // The strokes' points on the scan, in full pixels, and the box the measure reads about them.
    let pts: Vec<(f64, f64)> = settings.corrections.iter().flat_map(|c| c.stroke.iter().map(|p| (p.x * f64::from(fe.w), p.y * f64::from(fe.h)))).collect();
    let radius = settings.corrections.first().map_or(10.0, |c| c.radius);
    let (cx, cy) = (pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64, pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64);
    let half = 300.0;
    let placing = settings.placing((f64::from(fe.w), f64::from(fe.h)));
    let on_frame: Vec<(f64, f64)> = settings.corrections.iter().flat_map(|c| c.stroke.iter().map(|p| placing.on_frame(*p))).map(|p| (p.x, p.y)).collect();
    // Each definition: its source, read at `reduce`, its scale against the full frame.
    let sources: Vec<(&str, Source, f64)> = vec![("full", full.clone(), 1.0), ("preview", negative.preview.clone(), f64::from(negative.preview.extent().w) / negative.full_width)];
    for (label, source, base) in &sources {
        for want in [1.0, 0.5, 0.25, 0.125, 0.0625] {
            if want > *base + 1e-9 {
                continue;
            }
            let reduce = want / base;
            let request = Request { scale: reduce, full_width: Some(negative.full_width), ..Request::default() };
            let tag = format!("{label}-{want}");
            for (which, s) in [("with", &settings), ("bare", &bare)] {
                engine.read_custom(s);
                let inputs = inputs_of(&engine.patches, &engine.custom, s, negative.seed, None);
                let (graph, pipeline) = (&mut engine.graph, &mut engine.pipeline);
                let mut input = Image::new(source);
                if reduce != 1.0 {
                    input = input.lanczos(reduce);
                }
                let e = input.extent();
                let scale = f64::from(e.w) / negative.full_width;
                let around = Rect::new(((cx - half) * scale) as i32, ((cy - half) * scale) as i32, (2.0 * half * scale) as u32, (2.0 * half * scale) as u32);
                let scaled: Vec<(f64, f64)> = pts.iter().map(|p| (p.0 * scale, p.1 * scale)).collect();
                let patched = pipeline.patched(graph, input.clone(), s, scale, &inputs).unwrap();
                let px = graph.render(&patched, around, None).unwrap();
                dump.put(&format!("{tag}-{which}-patched"), around, &px, scale, &scaled, radius * scale);
                let healed = pipeline.healed(graph, input.clone(), s, scale, &inputs).unwrap();
                let px = graph.render(&healed, around, None).unwrap();
                dump.put(&format!("{tag}-{which}-healed"), around, &px, scale, &scaled, radius * scale);
                let image = pipeline.image(graph, source, s, &request, &inputs).unwrap();
                let ie = image.extent();
                let mapped: Vec<(f64, f64)> = on_frame.iter().map(|p| (f64::from(ie.x) + p.0 * f64::from(ie.w), f64::from(ie.y) + p.1 * f64::from(ie.h))).collect();
                let (mx, my) = (mapped.iter().map(|p| p.0).sum::<f64>() / mapped.len() as f64, mapped.iter().map(|p| p.1).sum::<f64>() / mapped.len() as f64);
                let r = (half * scale).max(8.0);
                let at = Rect::from_corners(((mx - r) as i32).max(ie.x), ((my - r) as i32).max(ie.y), ((mx + r) as i32).min(ie.right()), ((my + r) as i32).min(ie.bottom()));
                let px = graph.render(&image, at, None).unwrap();
                dump.put(&format!("{tag}-{which}-output"), at, &px, scale, &mapped, radius * scale);
                if want <= 0.125 {
                    let px = graph.render(&image, ie, None).unwrap();
                    dump.put(&format!("{tag}-{which}-whole"), ie, &px, scale, &mapped, radius * scale);
                }
                graph.purge();
            }
        }
    }
}

#[test]
fn a_frame_s_dust_patches_searched_again() {
    let Some(folder) = std::env::var_os("ONI_DEDUST_INQUIRY") else { return };
    let Ok(file) = std::env::var("ONI_DEDUST_INQUIRY_FILE") else { return };
    let raw = PathBuf::from(folder).join(file);
    let settings = oni_settings::sidecar::read(&raw, true).expect("the sidecar").settings;
    let device = Device::open().expect("a GPU");
    let mut engine = Engine::on(&device);
    engine.caches = std::env::var_os("ONI_DEDUST_INQUIRY_CACHES").map(PathBuf::from);
    let full = engine.full(decode_full(&raw, Reading::of(&settings)).expect("the full decode")).expect("the full frame");
    for (k, c) in settings.corrections.iter().enumerate() {
        let upstream = PipelineSettings { corrections: settings.corrections[..k].to_vec(), ..settings.clone() };
        let (region, size) = engine.search_region(&full, &upstream, c).expect("the region");
        let patch = crate::heal::generate(&region, c, size.0, size.1);
        let mean = |px: &[[f32; 4]]| -> [f32; 3] { std::array::from_fn(|i| px.iter().map(|p| p[i]).sum::<f32>() / px.len() as f32) };
        println!("{} rect {:?} offset px ({:.0}, {:.0}) fallback {} patch mean {:?}", c.id, patch.rect, patch.offset.0 * size.0, -patch.offset.1 * size.1, patch.fallback, mean(&patch.pixels));
        if let Some(caches) = &engine.caches
            && let Some((_, _, px)) = crate::patches::read(caches, PatchKey::of(&settings, c))
        {
            println!("  owner's patch mean {:?}", mean(&px));
        }
    }
}

/// Strokes on clean ground of each kind of photo, stored and moved (flat-field, gains, crop, black and white), printed at
/// 1, 1/4 and 1/16: the print under each against the bare frame's, in sRGB code. `_TOUR` lists the frames.
#[test]
fn the_tour_of_de_dust() {
    use oni_settings::{cg::Point, frame::Correction};
    let Some(folder) = std::env::var_os("ONI_DEDUST_INQUIRY") else { return };
    let Ok(files) = std::env::var("ONI_DEDUST_INQUIRY_TOUR") else { return };
    let device = Device::open().expect("a GPU");
    let mut engine = Engine::on(&device);
    engine.support = std::env::var_os("ONI_DEDUST_INQUIRY_SUPPORT").map(PathBuf::from);
    for name in files.split(',') {
        let raw = PathBuf::from(&folder).join(name);
        let stored = oni_settings::sidecar::read(&raw, true).expect("the sidecar").settings;
        let reading = Reading::of(&stored);
        let negative = engine.prepare(decode(&raw, reading.clone()).expect("the preview")).expect("the preview laid");
        let full = engine.full(decode_full(&raw, reading).expect("the full decode")).expect("the full frame");
        let (w, h) = (f64::from(full.extent().w), f64::from(full.extent().h));
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let strokes: Vec<Correction> = (0..9)
            .map(|k| {
                let (radius, x, y) = ([8.0, 20.0, 40.0][k % 3], 0.2 + 0.6 * next(), 0.2 + 0.6 * next());
                Correction { radius, ..Correction::new(vec![Point::new(x, y), Point::new(x + radius / w, y + radius / h)]) }
            })
            .collect();
        let caches = std::env::temp_dir().join(format!("oni-dedust-tour-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&caches);
        engine.caches = Some(caches.clone());
        for (k, c) in strokes.iter().enumerate() {
            let upstream = PipelineSettings { corrections: strokes[..k].to_vec(), ..stored.clone() };
            let (region, size) = engine.search_region(&full, &upstream, c).expect("the region");
            let patch = crate::heal::generate(&region, c, size.0, size.1);
            crate::patches::write(&caches, PatchKey::of(&stored, c), patch.width as u32, patch.height as u32, &patch.pixels).expect("written");
            engine.purge();
        }
        let mut variants: Vec<(&str, PipelineSettings)> = vec![("as stored", stored.clone())];
        let mut moved = stored.clone();
        moved.flat_field.amount = 0.0;
        variants.push(("no flat-field", moved));
        let mut moved = stored.clone();
        moved.gains.stops = [moved.gains.stops[0] + 0.4, moved.gains.stops[1], moved.gains.stops[2] - 0.3];
        variants.push(("gains moved", moved));
        let mut moved = stored.clone();
        moved.geometry.crop = oni_settings::cg::Rect { x: 0.15, y: 0.12, width: 0.7, height: 0.78 };
        moved.geometry.angle += 2.5;
        variants.push(("crop, angle", moved));
        if stored.mode == oni_settings::ConversionMode::Negative {
            variants.push(("black and white", PipelineSettings { mode: oni_settings::ConversionMode::Monochrome, ..stored.clone() }));
        }
        for (title, s) in variants {
            let with = PipelineSettings { corrections: strokes.clone(), ..s.clone() };
            let placing = s.placing((w, h));
            let mut line = format!("{name:<14} {title:<16}");
            for (label, source, want) in [("100 %", full.clone(), 1.0), ("1/4", full.clone(), 0.25), ("1/16", negative.preview.clone(), 0.0625)] {
                let base = f64::from(source.extent().w) / negative.full_width;
                let request = Request { scale: want / base, full_width: Some(negative.full_width), ..Request::default() };
                let mut diffs: Vec<f64> = Vec::new();
                let mut odd = 0;
                let images: Vec<Vec<[f32; 4]>> = [&with, &s]
                    .iter()
                    .map(|set| {
                        engine.read_custom(set);
                        let inputs = inputs_of(&engine.patches, &engine.custom, set, negative.seed, None);
                        let image = engine.pipeline.image(&mut engine.graph, &source, set, &request, &inputs).expect("the print");
                        let e = image.extent();
                        let px = engine.graph.render(&image, e, None).expect("rendered");
                        engine.graph.purge();
                        let mut out = vec![[0.0f32; 4]; 0];
                        out.push([e.x as f32, e.y as f32, e.w as f32, e.h as f32]);
                        out.extend(px);
                        out
                    })
                    .collect();
                let e = images[0][0];
                for c in &strokes {
                    let mid = Point::new(c.stroke.iter().map(|p| p.x).sum::<f64>() / 2.0, c.stroke.iter().map(|p| p.y).sum::<f64>() / 2.0);
                    let f = placing.on_frame(mid);
                    let r = (c.radius * want * 0.6).max(0.6);
                    let (cx, cy) = (f.x * f64::from(e[2]), f.y * f64::from(e[3]));
                    if cx < r + 2.0 || cy < r + 2.0 || cx > f64::from(e[2]) - r - 2.0 || cy > f64::from(e[3]) - r - 2.0 {
                        continue;
                    }
                    let (mut a, mut b, mut area) = ([0.0f64; 3], [0.0f64; 3], 0.0);
                    for y in (cy - r).floor() as i64..=(cy + r).ceil() as i64 {
                        for x in (cx - r).floor() as i64..=(cx + r).ceil() as i64 {
                            if ((x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy)) > r + 0.5 {
                                continue;
                            }
                            let i = 1 + (y as usize) * e[2] as usize + x as usize;
                            area += 1.0;
                            for ch in 0..3 {
                                a[ch] += f64::from(images[0][i][ch]);
                                b[ch] += f64::from(images[1][i][ch]);
                            }
                        }
                    }
                    let n = a.iter().zip(&b).filter(|(x, y)| !x.is_finite() || !y.is_finite()).count();
                    odd += n;
                    let code = |v: f64| 255.0 * v.clamp(0.0, 1.0).powf(1.0 / 2.2);
                    diffs.push((0..3).map(|ch| (code(a[ch] / area) - code(b[ch] / area)).abs()).fold(0.0, f64::max));
                }
                diffs.sort_by(f64::total_cmp);
                let (median, worst) = (diffs.get(diffs.len() / 2).copied().unwrap_or(0.0), diffs.last().copied().unwrap_or(0.0));
                line += &format!(" | {label} n{} median {median:.1} worst {worst:.1}{}", diffs.len(), if odd > 0 { " NON-FINITE" } else { "" });
            }
            println!("{line}");
        }
        let _ = std::fs::remove_dir_all(&caches);
    }
}

/// Long fast strokes across a frame, split as the brush splits them and healed in the editor's order, read on the scan
/// and printed, with and without an angle, for a measure of each patch's sharpness outside. `_STROKES` names the frame.
#[test]
fn long_fast_strokes_dumped() {
    use oni_settings::{cg::Point, frame::Correction};
    let Some(folder) = std::env::var_os("ONI_DEDUST_INQUIRY") else { return };
    let Ok(name) = std::env::var("ONI_DEDUST_INQUIRY_STROKES") else { return };
    let out = PathBuf::from(std::env::var("ONI_DEDUST_INQUIRY_OUT").expect("a dump folder"));
    std::fs::create_dir_all(&out).unwrap();
    let mut dump = Dump { index: std::fs::File::create(out.join("index.jsonl")).unwrap(), out: out.clone() };
    let raw = PathBuf::from(folder).join(&name);
    let stored = oni_settings::sidecar::read(&raw, true).expect("the sidecar").settings;
    let device = Device::open().expect("a GPU");
    let mut engine = Engine::on(&device);
    let full = engine.full(decode_full(&raw, Reading::of(&stored)).expect("the full decode")).expect("the full frame");
    let (w, h) = (f64::from(full.extent().w), f64::from(full.extent().h));
    // Four fast strokes, a few far-apart points each, diagonal both ways, of two brushes.
    let strokes = [((0.30, 0.30), (0.42, 0.45), 20.0), ((0.60, 0.35), (0.48, 0.55), 20.0), ((0.35, 0.65), (0.55, 0.70), 12.0), ((0.65, 0.60), (0.70, 0.78), 30.0)];
    let mut list = Vec::new();
    for ((x0, y0), (x1, y1), radius) in strokes {
        let points = (0..4).map(|k| Point::new(x0 + (x1 - x0) * f64::from(k) / 3.0, y0 + (y1 - y0) * f64::from(k) / 3.0)).collect();
        list.extend(Correction { radius, ..Correction::new(points) }.split((w, h)));
    }
    println!("{} parts", list.len());
    let caches = std::env::temp_dir().join(format!("oni-dedust-strokes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&caches);
    engine.caches = Some(caches.clone());
    let settings = PipelineSettings { corrections: list.clone(), ..stored.clone() };
    let mut pending: Vec<usize> = (0..list.len()).collect();
    while let Some(k) = crate::heal::next(&list, &pending, w, h, 1.0) {
        pending.retain(|&j| j != k);
        let done: Vec<Correction> = list.iter().enumerate().filter(|(j, _)| !pending.contains(j) && *j != k).map(|(_, c)| c.clone()).collect();
        let upstream = PipelineSettings { corrections: done.iter().cloned().chain(pending.iter().map(|&j| list[j].clone())).chain([list[k].clone()]).collect(), ..stored.clone() };
        let (region, size) = engine.search_region(&full, &upstream, &list[k]).expect("the region");
        let patch = crate::heal::generate(&region, &list[k], size.0, size.1);
        let (dx, dy) = (patch.offset.0 * size.0, -patch.offset.1 * size.1);
        let mut outside = 0;
        for row in 0..patch.height {
            for col in 0..patch.width {
                let x = patch.rect[0] + col as f64 + 0.5;
                let y_up = size.1 - (patch.rect[1] + row as f64 + 0.5);
                let (sc, su) = ((x + dx - 0.5).floor() as i64, (y_up + dy - 0.5).floor() as i64);
                let sd = size.1 as i64 - 1 - su;
                if sc < region.x || sc >= region.x + region.width as i64 || sd < region.y || sd >= region.y + region.height as i64 {
                    outside += 1;
                }
            }
        }
        let (f, n) = (patch.fallback, patch.width * patch.height);
        println!("part {k}: rect {:?} offset ({dx:.0}, {dy:.0}) fallback {f}, {outside} of {n} reads outside its region", patch.rect);
        crate::patches::write(&caches, PatchKey::of(&settings, &list[k]), patch.width as u32, patch.height as u32, &patch.pixels).expect("written");
        engine.forget_patch(PatchKey::of(&settings, &list[k]));
        engine.purge();
    }
    let bare = PipelineSettings { corrections: Vec::new(), ..stored.clone() };
    for (s, (a, b, radius)) in strokes.iter().enumerate() {
        let (cx, cy) = ((a.0 + b.0) / 2.0 * w, (a.1 + b.1) / 2.0 * h);
        let half = ((b.0 - a.0).abs() * w).max((b.1 - a.1).abs() * h) / 2.0 + 120.0;
        let around = Rect::new((cx - half) as i32, (cy - half) as i32, (2.0 * half) as u32, (2.0 * half) as u32);
        let pts: Vec<(f64, f64)> = (0..4).map(|k| (a.0 + (b.0 - a.0) * f64::from(k) / 3.0, a.1 + (b.1 - a.1) * f64::from(k) / 3.0)).collect();
        let on_scan: Vec<(f64, f64)> = pts.iter().map(|p| (p.0 * w, p.1 * h)).collect();
        for (which, set) in [("with", &settings), ("bare", &bare)] {
            engine.read_custom(set);
            let inputs = inputs_of(&engine.patches, &engine.custom, set, [0, 0], None);
            let patched = engine.pipeline.patched(&mut engine.graph, Image::new(&full), set, 1.0, &inputs).unwrap();
            let px = engine.graph.render(&patched, around, None).unwrap();
            dump.put(&format!("s{s}-{which}-scan"), around, &px, 1.0, &on_scan, *radius);
            for (tag, angle) in [("flat", 0.0f32), ("turned", 4.0)] {
                let mut t = set.clone();
                t.geometry.angle = angle;
                t.geometry.crop = oni_settings::cg::Rect::UNIT;
                let inputs = inputs_of(&engine.patches, &engine.custom, &t, [0, 0], None);
                let image = engine.pipeline.image(&mut engine.graph, &full, &t, &Request::default(), &inputs).unwrap();
                let e = image.extent();
                let placing = t.placing((w, h));
                let at_frame = |p: Point| (f64::from(e.x) + p.x * f64::from(e.w), f64::from(e.y) + p.y * f64::from(e.h));
                let mapped: Vec<(f64, f64)> = pts.iter().map(|p| at_frame(placing.on_frame(Point::new(p.0, p.1)))).collect();
                let (mx, my) = (mapped.iter().map(|p| p.0).sum::<f64>() / 4.0, mapped.iter().map(|p| p.1).sum::<f64>() / 4.0);
                let at = Rect::from_corners(((mx - half) as i32).max(e.x), ((my - half) as i32).max(e.y), ((mx + half) as i32).min(e.right()), ((my + half) as i32).min(e.bottom()));
                let px = engine.graph.render(&image, at, None).unwrap();
                dump.put(&format!("s{s}-{which}-{tag}"), at, &px, 1.0, &mapped, *radius);
            }
            engine.graph.purge();
        }
    }
    let _ = std::fs::remove_dir_all(&caches);
}
