//! A sheet painted in bands is the sheet painted whole, and written as it is painted.

use super::*;
use crate::render::Engine;
use std::sync::Mutex;

fn engine(root: &Path) -> Option<Shared> {
    let engine = Engine::shared(&crate::render::Device::open().ok()?);
    engine.lock().unwrap().caches = Some(root.join("caches"));
    Some(engine)
}

/// Seven frames, two of them upright, each a ramp of its own light, in a folder of its own.
fn frames(root: &Path) -> Vec<Target> {
    let _ = std::fs::remove_dir_all(root);
    std::fs::create_dir_all(root).unwrap();
    (0..7)
        .map(|k| {
            let (w, h) = if k % 5 == 1 { (80u32, 120u32) } else { (120, 80) };
            let data: Vec<u16> = (0..w * h).flat_map(|i| [i % w * 400, i / w * 400, k * 8000].map(|v| v.min(65_535) as u16)).collect();
            let path = root.join(format!("F{k}.tiff"));
            tiff::encoder::TiffEncoder::new(std::fs::File::create(&path).unwrap()).unwrap().write_image::<tiff::encoder::colortype::RGB16>(w, h, &data).unwrap();
            Target { path, settings: PipelineSettings::rest(oni_settings::ConversionMode::Positive, true) }
        })
        .collect()
}

const INKS: Inks = Inks { ground: [0.0; 3], numbers: plate::ORANGE, logo: [1.0; 3] };

/// The frames heard, in order: each stage reached, each frame done.
#[derive(Default)]
struct Heard(Mutex<Vec<(usize, Option<Stage>)>>);

impl Told for Heard {
    fn reached(&self, frame: usize, stage: Stage) {
        self.0.lock().unwrap().push((frame, Some(stage)));
    }
    fn landed(&self, frame: usize) {
        self.0.lock().unwrap().push((frame, None));
    }
}

#[test]
fn a_sheet_painted_in_bands_is_the_sheet_painted_whole() {
    let root = std::env::temp_dir().join(format!("oni-sheet-bands-{}", std::process::id()));
    let Some(engine) = engine(&root) else {
        eprintln!("SKIPPED: no adapter, the contact sheet's bands are not exercised");
        return;
    };
    let targets = frames(&root.join("roll"));
    let captions = Captions { numbers: (1..=targets.len()).map(Some).collect(), inks: INKS };
    let painted = |tall: usize| {
        let (mut out, mut ends) = (Vec::new(), Vec::new());
        let done = print::painted(&engine, &targets, None, &captions, &oni_colour::Space::Srgb, &AtomicBool::new(false), &(), &|_, h| if tall == 0 { h } else { tall }, |b| {
            assert_eq!(b.at, ends.len());
            out.extend_from_slice(&b.picture.pixels);
            ends.push(b.ends);
            Ok(())
        });
        assert_eq!(done, Ok(true));
        (out, ends)
    };
    let (whole, one) = painted(0);
    let (bands, many) = painted(200);
    assert_eq!((one.len(), one[0].clone()), (1, 0..7));
    assert!(many.len() > 8, "{many:?}");
    assert_eq!(many.iter().flat_map(Clone::clone).collect::<Vec<_>>(), (0..7).collect::<Vec<_>>(), "each frame ends in one band, in order");
    assert!(whole == bands, "the same pixels, whatever the bands");
    // Twin: the frames are on it, in light and not in black alone.
    assert!(whole.chunks_exact(4).filter(|p| p[0] > 0.05).count() > 100_000);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_sheet_is_written_as_it_is_painted_each_frame_heard_and_a_stop_leaves_nothing() {
    let root = std::env::temp_dir().join(format!("oni-sheet-written-{}", std::process::id()));
    let Some(engine) = engine(&root) else {
        eprintln!("SKIPPED: no adapter, the contact sheet's file is not exercised");
        return;
    };
    let targets = frames(&root.join("roll"));
    let mut sheet = ContactSheet { targets, folders: HashMap::new(), sizes: None, metadata: ExifMetadata::default(), destination: root.join("sheet.jpg") };
    let mut export = Settings::default();
    export.set_space(oni_colour::Space::Srgb);
    export.set_format(oni_export::Format::Jpeg);
    let mut ledger = oni_export::file::Ledger::none();
    let heard = Heard::default();
    let written = write_contact_sheet(&engine, &sheet, INKS, &export, (&mut ledger, true), &AtomicBool::new(false), &heard);
    assert_eq!(written, Ok(true));
    let picture = image::open(&sheet.destination).unwrap().to_rgb8();
    let laid = laid(&[(3.0, 2.0), (2.0, 3.0), (3.0, 2.0), (3.0, 2.0), (3.0, 2.0), (3.0, 2.0), (2.0, 3.0)]);
    assert_eq!(picture.dimensions(), laid.drawn(1.0));
    let heard = heard.0.into_inner().unwrap();
    let done: Vec<usize> = heard.iter().filter(|h| h.1.is_none()).map(|h| h.0).collect();
    assert_eq!(done, (0..7).collect::<Vec<_>>());
    // The last row is done once the file is written, never before; twin: the first row waits for no file.
    let writing = heard.iter().position(|h| h.1 == Some(Stage::Writing)).unwrap();
    assert!(heard.iter().position(|h| *h == (6, None)).unwrap() > writing && heard.iter().position(|h| *h == (0, None)).unwrap() < writing);

    sheet.destination = root.join("stopped.jpg");
    let stopped = write_contact_sheet(&engine, &sheet, INKS, &export, (&mut ledger, true), &AtomicBool::new(true), &());
    assert_eq!(stopped, Ok(false));
    assert!(!sheet.destination.exists());
    // A frame that cannot be read is named.
    std::fs::write(&sheet.targets[3].path, b"no picture").unwrap();
    let refused = write_contact_sheet(&engine, &sheet, INKS, &export, (&mut ledger, true), &AtomicBool::new(false), &());
    assert_eq!(refused, Err(Refused { frame: Some(3), why: Failure::Decode }));
    assert!(!sheet.destination.exists());
    let _ = std::fs::remove_dir_all(&root);
}
