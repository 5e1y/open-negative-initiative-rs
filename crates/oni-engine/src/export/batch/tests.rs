use super::*;
use crate::export::render_full_beside;
use super::super::full_decode;
use std::time::Duration;

/// Frames held at once from their decode to their file, about 0.5 GB each at 24 Mpx: the decoders',
/// the GPU's and the writer's.
const IN_FLIGHT: usize = DECODERS + 2;

/// Ten frames whose writes are slow: the decoders would run ahead were nothing holding them back.
fn run(hand: Hand, stop_after: Option<usize>, fail_at: Option<usize>) -> (End<usize>, usize, Vec<usize>) {
    let stop = AtomicBool::new(stop_after == Some(0));
    let mut written = Vec::new();
    let (end, peak) = staged(
        10,
        DECODERS,
        &stop,
        |i| if Some(i) == fail_at { Err(i) } else { Ok(i) },
        |_, a| Ok(a * 10),
        |i, b| {
            assert_eq!(b, i * 10, "each frame reaches the writer with its own render");
            std::thread::sleep(Duration::from_millis(15));
            Ok(())
        },
        |i| {
            written.push(i);
            if Some(written.len()) == stop_after {
                stop.store(true, Ordering::SeqCst);
            }
        },
        hand,
    );
    (end, peak, written)
}

#[test]
fn a_batch_writes_in_order_and_holds_no_more_than_its_frames_in_flight() {
    let (end, peak, written) = run(Hand::Bounded, None, None);
    assert_eq!(end, End::Done);
    assert_eq!(written, (0..10).collect::<Vec<_>>(), "the files land in the batch's order");
    assert!(peak <= IN_FLIGHT, "{peak} frames held at once");
    // Twin: handed on without a bound, the decoders run ahead of the slow writer.
    let (_, unbounded, _) = run(Hand::Unbounded, None, None);
    assert!(unbounded > IN_FLIGHT, "an unbounded batch held only {unbounded} frames");
}

/// A frame's demosaic is told under its own number, whatever the two decoders read meanwhile; a file with none skips it.
#[test]
fn a_frame_with_a_mosaic_tells_its_demosaic() {
    let root = oni_fixtures::scratch("batch-demosaic");
    let (raw, plain) = (root.join("Raw.DNG"), root.join("Plain.tiff"));
    oni_fixtures::dng::mosaic_dng(&raw);
    let file = std::fs::File::create(&plain).unwrap();
    tiff::encoder::TiffEncoder::new(file).unwrap().write_image::<tiff::encoder::colortype::RGB16>(4, 4, &[9000; 48]).unwrap();
    let heard = |i: usize, path: &std::path::Path| {
        let told = Mutex::new(Vec::new());
        decoded(i, &Target { path: path.into(), settings: Default::default() }, &|i, s| told.lock().unwrap().push((i, s))).unwrap();
        told.into_inner().unwrap()
    };
    assert_eq!(heard(5, &raw), [(5, Stage::Demosaicing)]);
    // Twin: the same decode of a file with no mosaic tells nothing.
    assert_eq!(heard(5, &plain), []);
    let _ = std::fs::remove_dir_all(&root);
}

/// The file with each embedded profile's creation date blanked: the profile is made as the file is written.
fn undated(mut file: Vec<u8>) -> Vec<u8> {
    let at: Vec<usize> = file.windows(4).enumerate().filter(|(i, w)| *w == b"acsp" && *i >= 12).map(|(i, _)| i).collect();
    for i in at {
        file[i - 12..i].fill(0);
    }
    file
}

/// One frame written alone: its full render, its file, then the line a hand set of it.
fn write_one(engine: &Shared, target: &Target, to: Landing<'_>, export: &Settings) -> Result<(), Failure> {
    let render = || render_full_beside(engine, full_decode(&target.path, Reading::of(&target.settings))?, &target.settings);
    oni_export::write(&target.path, to, render, &target.settings.paper_correction, export, &ExifMetadata::default())?;
    super::super::keep_line(&target.path, &Default::default());
    Ok(())
}

/// The batch writes, byte for byte, what one frame at a time writes, in either format.
#[test]
fn a_batch_writes_the_bytes_one_frame_at_a_time_writes() {
    let Ok(device) = crate::render::Device::open() else {
        eprintln!("no adapter: the batch's bytes are not exercised");
        return;
    };
    let engine = crate::render::Engine::shared(&device);
    let root = std::env::temp_dir().join(format!("oni-export-batch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let (w, h) = (301u32, 203u32);
    let targets: Vec<Target> = (0..3)
        .map(|k| {
            let path = root.join(format!("F{k}.tiff"));
            let data: Vec<u16> = (0..w * h * 3).map(|i| ((i * 7919 + k * 4099) % 50000 + 3000) as u16).collect();
            let file = std::fs::File::create(&path).unwrap();
            tiff::encoder::TiffEncoder::new(file).unwrap().write_image::<tiff::encoder::colortype::RGB16>(w, h, &data).unwrap();
            let mut settings = oni_settings::PipelineSettings::default();
            settings.density = 0.1 * k as f32;
            Target { path, settings }
        })
        .collect();
    for format in oni_export::Format::ALL {
        let mut export = Settings::default();
        export.set_format(format);
        let (one, many) = (root.join(format!("one-{}", format.key())), root.join(format!("many-{}", format.key())));
        std::fs::create_dir_all(&one).unwrap();
        std::fs::create_dir_all(&many).unwrap();
        let named = |dir: &std::path::Path, t: &Target| dir.join(oni_export::name(&t.path, "", format));
        for t in &targets {
            let to = Landing { path: &named(&one, t), ledger: &mut Ledger::none(), replacing: false };
            write_one(&engine, t, to, &export).unwrap();
        }
        let jobs: Vec<Job> = targets
            .iter()
            .map(|t| Job { target: t.clone(), destination: named(&many, t), metadata: ExifMetadata::default(), typed: Default::default() })
            .collect();
        let heard = Mutex::new(Vec::new());
        let (end, _) = write_batch_heard(
            &engine,
            &jobs,
            &export,
            &mut Ledger::none(),
            false,
            &AtomicBool::new(false),
            &|i, s| heard.lock().unwrap().push((i, s)),
            |_| {},
        );
        assert_eq!(end, End::Done);
        // Each frame is heard in every stage, in order; twin: two stages swapped read differently.
        let heard = heard.into_inner().unwrap();
        let walked = [Stage::Decoding, Stage::Rendering, Stage::Encoding, Stage::Writing];
        for i in 0..jobs.len() {
            let seen: Vec<Stage> = heard.iter().filter(|(k, _)| *k == i).map(|(_, s)| *s).collect();
            assert_eq!(seen, walked, "frame {i}");
            assert_ne!(vec![walked[1], walked[0], walked[2], walked[3]], seen);
        }
        for t in &targets {
            let (a, b) = (undated(std::fs::read(named(&one, t)).unwrap()), undated(std::fs::read(named(&many, t)).unwrap()));
            assert!(a == b, "{format:?} {} differs", t.path.display());
            // Twin: one byte of the picture moved is caught.
            let mut moved = b.clone();
            let last = moved.len() - 3;
            moved[last] ^= 1;
            assert!(a != moved);
        }
    }
    // The render beside the engine is the render inside it, bit for bit; one ulp off is caught.
    let decoded = || super::super::full_decode(&targets[1].path, Reading::default()).unwrap();
    let inside = super::super::render_full(&mut engine.lock().unwrap(), decoded(), &targets[1].settings).unwrap();
    let beside = render_full_beside(&engine, decoded(), &targets[1].settings).unwrap();
    let bits = |i: &oni_export::Image| i.pixels.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&inside), bits(&beside));
    let mut off = beside.clone();
    off.pixels[1000] = f32::from_bits(off.pixels[1000].to_bits() + 1);
    assert_ne!(bits(&inside), bits(&off));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_stop_or_a_failure_writes_nothing_after_it() {
    let (end, _, written) = run(Hand::Bounded, Some(3), None);
    assert_eq!(end, End::Stopped);
    assert_eq!(written, [0, 1, 2], "the stop is honoured between files");
    // A stop before any frame reached the writer is a stop, never every file written.
    assert_eq!(run(Hand::Bounded, Some(0), None).0, End::Stopped);
    let (end, _, written) = run(Hand::Bounded, None, Some(4));
    assert_eq!(end, End::Failed(4, 4));
    assert_eq!(written, [0, 1, 2, 3], "every frame before the failure is written");
    // Twin: without either, every frame is written.
    assert_eq!(run(Hand::Bounded, None, None).2.len(), 10);
}
