//! What a frame draws: the reference, the split, a picture stretched, the loupe and the blit.

use super::*;

/// What the device refuses of `make`, in its own words.
fn refused(device: &wgpu::Device, make: impl FnOnce()) -> Option<String> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    make();
    pollster::block_on(scope.pop()).map(|e| e.to_string())
}

#[test]
fn a_panic_is_told_in_its_own_words() {
    let caught = std::panic::catch_unwind(|| panic!("index {} out of range", 7)).unwrap_err();
    assert_eq!(said(caught.as_ref()), "index 7 out of range");
    let fixed = std::panic::catch_unwind(|| panic!("plain")).unwrap_err();
    assert_eq!(said(fixed.as_ref()), "plain");
    // Twin: a payload of neither kind says it has none.
    let other = std::panic::catch_unwind(|| std::panic::panic_any(7_u8)).unwrap_err();
    assert_eq!(said(other.as_ref()), "no words");
}

/// Compare's reference crossfades over the photo on the screen's codes: a quarter of white over black is code 64.
#[test]
fn the_reference_crossfades_over_the_photo_by_its_share() {
    let Ok(gpu) = oni_graph::gpu() else { return crate::skipped("SKIPPED the crossfade: no device") };
    let (device, queue) = (&gpu.device, &gpu.queue);
    // A picture of one grey, cleared as a pass's target: the encoded targets take no copy.
    let filled = |grey: f64| {
        let t = display::Gpu::target(device, 4, 4);
        let mut encoder = device.create_command_encoder(&Default::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &t.create_view(&Default::default()),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: grey, g: grey, b: grey, a: 1.0 }), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }));
        queue.submit([encoder.finish()]);
        t
    };
    let (photo, reference) = (filled(0.0), filled(1.0));
    let mut blit = Blit::new(device, wgpu::TextureFormat::Rgba8Unorm);
    let mut laid = |over: Option<(&wgpu::Texture, f32)>| {
        let target = display::Gpu::target(device, 4, 4);
        let over = over.map(|(picture, blend)| Over { picture: picture.clone(), blend, split: None });
        let laying = Laying { size: (4.0, 4.0), srgb: false, layers: &[Layer { photo: photo.clone(), over, laid: (0.0, 0.0, 4.0, 4.0), share: 1.0 }] };
        blit.draw(device, queue, &target.create_view(&Default::default()), laying);
        display::read_back(device, queue, &target, 4, 4).expect("the target read back")[0]
    };
    assert_eq!(laid(Some((&reference, 0.25))), 64);
    assert_eq!(laid(Some((&reference, 1.0))), 255);
    assert_eq!(laid(Some((&reference, 0.0))), 0);
    // Twin: the photo laid alone, its reference left out, stays black.
    assert_ne!(laid(None), 64);
    // Another picture laid on the same blit is bound anew, never the last one's kept bindings.
    let target = display::Gpu::target(device, 4, 4);
    let laying = Laying { size: (4.0, 4.0), srgb: false, layers: &[Layer { photo: reference.clone(), over: None, laid: (0.0, 0.0, 4.0, 4.0), share: 1.0 }] };
    blit.draw(device, queue, &target.create_view(&Default::default()), laying);
    assert_eq!(display::read_back(device, queue, &target, 4, 4).expect("the target read back")[0], 255);
}

/// The split's seam and return ride in the uniform's last two floats; with no split, no pixel lies left of a seam.
#[test]
fn a_split_lays_its_seam_and_return_in_the_uniform() {
    let corners = [-1.0, 1.0, 1.0, -1.0];
    assert_eq!(uniform(corners, true, 0.7, Some((540.0, 0.25))), [-1.0, 1.0, 1.0, -1.0, 1.0, 0.7, 540.0, 0.25]);
    let off = uniform(corners, false, 0.7, None);
    assert_eq!(off[4..], [0.0, 0.7, NO_SEAM, 0.0]);
    // Twin: a seam of zero would put the whole photo right of it, fading it back by a stale return.
    assert_ne!(off[6], 0.0);
}

/// A job moving Compare's share or its split alone lays the pictures already encoded; any other change renders.
#[test]
fn a_seam_moved_asks_no_new_render() {
    let job = Job {
        photo: 0,
        path: "P.tif".into(),
        settings: Arc::default(),
        before: Some(Arc::default()),
        without: None,
        blend: 1.0,
        split: Some((300.0, 0.0)),
        viewport: Viewport::default(),
        stage: Stage::default(),
        canvas: (0.0, 0.0),
        mat: Mat::default(),
        coarse: false,
        edit: false,
        to: None,
        serial: 0,
        edited: None,
        patches: 0,
    };
    let moved = Job { split: Some((420.0, 0.6)), blend: 0.8, ..job.clone() };
    assert!(job.renders_as(&moved));
    // Twin: an edit under the finger renders again.
    let mut edited = moved.clone();
    Arc::make_mut(&mut edited.settings).gains.stops[0] += 0.1;
    assert!(!job.renders_as(&edited));
    assert!(!job.renders_as(&Job { without: Some("lighting.exposure".into()), ..moved.clone() }));
    // Twin: a dust patch landed since is not on the pictures encoded.
    assert!(!job.renders_as(&Job { patches: 1, ..moved }));
}

/// A hand's frame lays the last pictures moved and scaled with the photo while they cover what it shows, at most
/// `MAX_STRETCH` either way; past that, or leaving a bare edge, it renders.
#[test]
fn a_pinch_lays_the_last_pictures_until_they_no_longer_serve() {
    let (was, laid, shown) = ((0.0, 0.0, 2000.0, 1000.0), (400.0, 100.0, 1200.0, 900.0), (0.0, 0.0, 1000.0, 1000.0));
    // Zoomed in by a fifth about the screen's corner: the pictures grow with the photo and still cover the screen.
    assert_eq!(restretched(was, laid, (-600.0, -150.0, 2400.0, 1200.0), shown), Some((-120.0, -30.0, 1440.0, 1080.0)));
    // Twin: zoomed past MAX_STRETCH, a render is asked.
    assert_eq!(restretched(was, laid, (-1000.0, -200.0, 3200.0, 1600.0), shown), None);
    // Twin: panned so far the screen's left edge shows past the pictures, a render is asked.
    assert_eq!(restretched(was, laid, (100.0, 0.0, 2000.0, 1000.0), shown), None);
    // A photo smaller than the screen needs covering only where it lies.
    assert!(restretched((0.0, 0.0, 800.0, 600.0), (0.0, 0.0, 800.0, 600.0), (100.0, 100.0, 800.0, 600.0), shown).is_some());
}

/// Left of the seam the reference by Compare's share, right of it less the return, the seam white between dark edges.
#[test]
fn a_split_shows_the_reference_left_of_its_seam() {
    let Ok(gpu) = oni_graph::gpu() else { return crate::skipped("SKIPPED the split: no device") };
    let (device, queue) = (&gpu.device, &gpu.queue);
    let filled = |grey: f64| {
        let t = display::Gpu::target(device, 8, 1);
        let mut encoder = device.create_command_encoder(&Default::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &t.create_view(&Default::default()),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: grey, g: grey, b: grey, a: 1.0 }), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }));
        queue.submit([encoder.finish()]);
        t
    };
    let (photo, reference) = (filled(0.0), filled(1.0));
    let mut blit = Blit::new(device, wgpu::TextureFormat::Rgba8Unorm);
    let mut laid = |split: Option<(f32, f32)>| {
        let target = display::Gpu::target(device, 8, 1);
        let layer = Layer { photo: photo.clone(), over: Some(Over { picture: reference.clone(), blend: 1.0, split }), laid: (0.0, 0.0, 8.0, 1.0), share: 1.0 };
        blit.draw(device, queue, &target.create_view(&Default::default()), Laying { size: (8.0, 1.0), srgb: false, layers: &[layer] });
        let rgba = display::read_back(device, queue, &target, 8, 1).expect("the target read back");
        (0..8).map(|x| rgba[x * 4]).collect::<Vec<u8>>()
    };
    let split = laid(Some((4.5, 0.5)));
    assert_eq!(split[0], 255, "left: the reference whole");
    assert!(split[7].abs_diff(128) <= 1, "right: half come back, {split:?}");
    assert!(split[4].abs_diff(230) <= 1, "the seam: white at 80 % over the right, {split:?}");
    assert!(split[3].abs_diff(166) <= 1, "its edge: black at 35 % over the left, {split:?}");
    // Twin: no split lays the reference whole on every pixel.
    assert_eq!(laid(None), vec![255; 8]);
}

/// A loupe's centre is the screen's render at that point; past the photo's edge it shows the ground.
#[test]
fn a_loupe_shows_the_render_at_its_point_and_the_ground_past_the_photo() {
    let Some((root, core)) = crate::roll::tests::roll("loupe", 1, None) else { return crate::skipped("SKIPPED the loupe: no device") };
    crate::roll::tests::opened(&core, &root);
    core.screens.view(|look| look.stage_on((640.0, 480.0), Bands { bottom: 0.0, ..Bands::default() }));
    let main = core.render(64, false).expect("a render");
    let pixel = |p: &Picture, x: usize, y: usize| p.rgba[(y * p.width as usize + x) * 4..][..3].to_vec();
    let (x, y) = (0.3, 0.6);
    let loupe = core.loupe(x, y, 2.0, 33).expect("a loupe");
    assert_eq!((loupe.width, loupe.height), (33, 33));
    let at = pixel(&main, (x * f64::from(main.width)) as usize, (y * f64::from(main.height)) as usize);
    let centre = pixel(&loupe, 16, 16);
    assert!(at.iter().zip(&centre).all(|(a, c)| a.abs_diff(*c) <= 6), "{at:?} {centre:?}");
    // Twin: centred on the photo's corner, the loupe's far corner lies off the photo, on the ground.
    let corner = core.loupe(0.0, 0.0, 2.0, 33).expect("a loupe");
    let ground = (GROUND * 255.0).round() as u8;
    assert_eq!(pixel(&corner, 0, 0), vec![ground; 3]);
    assert_ne!(pixel(&corner, 32, 32), vec![ground; 3]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_blit_is_valid_on_every_format_a_surface_offers() {
    let Ok(gpu) = oni_graph::gpu() else { return crate::skipped("SKIPPED the blit: no device") };
    use wgpu::TextureFormat as F;
    for f in [F::Rgba8Unorm, F::Bgra8Unorm, F::Rgba8UnormSrgb, F::Bgra8UnormSrgb] {
        assert_eq!(refused(&gpu.device, || drop(Blit::new(&gpu.device, f))), None, "{f:?}");
    }
    // Twin: WGSL reserves `smooth`, and a shader the device refuses leaves the frame cleared to black.
    let named = BLIT.replace("filtered", "smooth");
    let source = wgpu::ShaderSource::Wgsl(named.into());
    let seen = refused(&gpu.device, || drop(gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source })));
    assert!(seen.is_some_and(|e| e.contains("reserved")));
}
