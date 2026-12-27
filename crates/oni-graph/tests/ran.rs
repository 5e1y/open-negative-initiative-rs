//! Waiting on the GPU with the graph let go: `ran` returns once the work it names has run.

use oni_graph::stages::BoxBlur3;
use oni_graph::{Graph, Image};
use std::sync::{Arc, Mutex, PoisonError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The device is the process's own, and whichever test polls it delivers the other's callbacks: one at a time.
static ALONE: Mutex<()> = Mutex::new(());

#[test]
fn ran_returns_once_the_gpu_has_run_the_graph_s_last_submission() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let Ok(mut g) = Graph::new() else { return println!("SKIPPED ran: no adapter") };
    assert!(g.last_submission().is_none(), "nothing was handed to the queue yet");
    let side = 2048u32;
    let source = g.upload(side, side, &vec![[0.5, 0.25, 0.125, 1.0]; (side * side) as usize]).expect("upload");
    let image = (0..12).fold(Image::new(&source), |image, _| image.then(BoxBlur3));
    g.materialise(&image).expect("a render");
    let (device, index) = g.last_submission().expect("the render's submission");
    let run = Arc::new(AtomicBool::new(false));
    let seen = run.clone();
    g.device().1.on_submitted_work_done(move || seen.store(true, Ordering::SeqCst));
    // Twin: polled at once, twelve passes over 4 MP handed over a moment ago have not run yet.
    let _ = device.poll(wgpu::PollType::Poll);
    assert!(!run.load(Ordering::SeqCst), "the twin polled after the GPU had already run the work");
    oni_graph::ran(&device, &index).expect("the device holds");
    assert!(run.load(Ordering::SeqCst), "ran returned before the GPU had run the submission");
}

/// The longest a writer of wgpu's snatch lock waited while `wait` ran here, and how long `wait` took:
/// `Texture::destroy` takes that lock to write, as a window's `Queue::present` does.
fn writer_held<T>(device: &wgpu::Device, wait: impl FnOnce() -> T) -> (Duration, Duration, T) {
    let tiny = wgpu::TextureDescriptor {
        label: Some("snatch writer"),
        size: wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    let done = AtomicBool::new(false);
    std::thread::scope(|s| {
        let writer = s.spawn(|| {
            let mut worst = Duration::ZERO;
            while !done.load(Ordering::SeqCst) {
                let texture = device.create_texture(&tiny);
                let at = Instant::now();
                texture.destroy();
                worst = worst.max(at.elapsed());
                std::thread::sleep(Duration::from_micros(500));
            }
            worst
        });
        let started = Instant::now();
        let out = wait();
        let waited = started.elapsed();
        done.store(true, Ordering::SeqCst);
        (writer.join().expect("the writer"), waited, out)
    })
}

/// A wait long enough to judge, the writer never held more than a quarter of it.
fn lets_go(worst: Duration, waited: Duration) -> bool {
    waited >= Duration::from_millis(20) && worst < waited / 4
}

#[test]
fn a_readback_lets_the_snatch_lock_go_while_it_waits() {
    let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
    let Ok(mut g) = Graph::new() else { return println!("SKIPPED readback wait: no adapter") };
    let (device, _) = g.device();
    let side = 2048u32;
    let pixels: Vec<[f32; 4]> = (0..side * side).map(|i| [((i * 7 + i / side * 13) % 64) as f32 / 64.0, 0.25, ((i / side) % 32) as f32 / 32.0, 1.0]).collect();
    let source = g.upload(side, side, &pixels).expect("upload");
    let chain = |passes: usize| (0..passes).fold(Image::new(&source), |image, _| image.then(BoxBlur3));
    let extent = chain(1).extent();
    g.render(&chain(1), extent, None).expect("the pipeline compiled");
    // Passes double until both waits run twice the judge's floor, as a GPU's clock rises under the work.
    let mut passes = 8;
    let (sliced, whole, rendered, materialised) = loop {
        let image = chain(passes);
        let (worst, waited, rendered) = writer_held(&device, || g.render(&image, extent, None).expect("the readback"));
        // Twin: the same work waited on the whole queue holds the writer through the GPU's run.
        let (twin_worst, twin_waited, materialised) = writer_held(&device, || {
            let materialised = g.materialise(&image).expect("a render");
            device.poll(wgpu::PollType::wait_indefinitely()).expect("the device holds");
            materialised
        });
        let floor = Duration::from_millis(40);
        if (waited >= floor && twin_waited >= floor) || passes >= 1024 {
            break ((worst, waited), (twin_worst, twin_waited), rendered, materialised);
        }
        passes *= 2;
    };
    assert!(lets_go(sliced.0, sliced.1), "{passes} passes: the readback held the writer {:?} of its {:?}", sliced.0, sliced.1);
    assert!(!lets_go(whole.0, whole.1), "{passes} passes: the whole wait held the writer only {:?} of its {:?}", whole.0, whole.1);
    let read = g.read_back(&[&materialised]).expect("a read back").remove(0);
    assert!(rendered == read, "the readback waited in slices read other pixels than the render it waited on");
    // Twin: the source itself, unblurred, differs from what was read.
    assert!(rendered != g.read_back(&[&source]).expect("the source read back").remove(0), "the comparison sees no blur");
}
