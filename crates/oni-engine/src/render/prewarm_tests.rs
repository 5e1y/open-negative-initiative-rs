//! The prewarm compiles what a busy notch on a preview needs, Texture's blurs included.
use super::*;

/// A busy edit on a 2000 px preview: Texture runs, as it rests only under a 750 px side.
fn busy_notch(engine: &mut Engine) {
    notch(engine, &engine::prewarm::busy());
}

fn notch(engine: &mut Engine, s: &PipelineSettings) {
    let (w, h) = (2000usize, 16usize);
    let pixels = (0..w * h).map(|i| [0.2 + (i % 13) as f32 * 0.05, 0.4, 0.6, 1.0]).collect();
    let decoded = Decoded { linear: Linear { width: w, height: h, pixels }, full_width: w as f64, undeclared: None, seed: [0, 0] };
    let negative = engine.prepare(decoded).unwrap();
    engine.resident(&negative, s, None).unwrap();
}

/// Every kernel compiled by the device's own shader compiler, DXC or FXC on Windows as the PC's DLLs choose: a
/// pipeline refused there leaves every submission holding it refused, and every render waiting on it fails.
#[test]
fn every_kernel_the_prewarm_reaches_compiles_on_this_device() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the kernels' compilation is not exercised");
        return;
    };
    let warm = Engine::shared(&device);
    let mut engine = warm.lock().unwrap();
    let scope = device.device.push_error_scope(wgpu::ErrorFilter::Validation);
    engine.prewarm();
    if let Some(e) = pollster::block_on(scope.pop()) {
        panic!("a kernel is refused on {:?}: {e}", device.adapter.get_info().backend);
    }
    // Twin: a pipeline the device refuses is seen by the same scope.
    let scope = device.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let source = wgpu::ShaderSource::Wgsl("@compute @workgroup_size(1) fn main() {}".into());
    let module = device.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("twin"), source });
    let _ = device.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("twin"),
        layout: None,
        module: &module,
        entry_point: Some("absent"),
        compilation_options: Default::default(),
        cache: None,
    });
    assert!(pollster::block_on(scope.pop()).is_some(), "a refused pipeline goes unseen");
}

#[test]
fn a_prewarmed_engine_compiles_nothing_on_its_first_busy_notch() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the prewarm is not exercised");
        return;
    };
    let warm = Engine::shared(&device);
    let mut engine = warm.lock().unwrap();
    engine.prewarm();
    let compiled = engine.compiled();
    busy_notch(&mut engine);
    assert_eq!(engine.compiled(), compiled, "a pipeline compiled on the first notch");
    drop(engine);
    // Twin: warmed on the small frame alone, Texture's shaders wait for the first notch.
    let small = Engine::shared(&Device::open().unwrap());
    let mut engine = small.lock().unwrap();
    engine.prewarm_at(64, 64, &|_| true);
    let compiled = engine.compiled();
    busy_notch(&mut engine);
    assert!(engine.compiled() > compiled, "the small frame alone misses Texture");
}

#[test]
fn a_prewarmed_engine_compiles_nothing_on_a_digital_photo_s_first_busy_notch() {
    let Ok(device) = Device::open() else {
        eprintln!("no adapter: the digital prewarm is not exercised");
        return;
    };
    let warm = Engine::shared(&device);
    let mut engine = warm.lock().unwrap();
    engine.prewarm();
    let compiled = engine.compiled();
    notch(&mut engine, &engine::prewarm::digital_busy());
    assert_eq!(engine.compiled(), compiled, "a pipeline compiled on a digital photo's first notch");
    drop(engine);
    // Twin: warmed on the film modes alone, the virtual film, halation and grain wait for the first notch.
    let film = Engine::shared(&Device::open().unwrap());
    let mut engine = film.lock().unwrap();
    engine.prewarm_where(&|s| !s.mode.is_digital());
    let compiled = engine.compiled();
    notch(&mut engine, &engine::prewarm::digital_busy());
    assert!(engine.compiled() > compiled, "the film modes alone warm the digital chain");
}
