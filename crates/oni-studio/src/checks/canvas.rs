//! The canvas GPUI samples holds the very bytes the app's display kernel writes, read where GPUI reads them.

use crate::editor::canvas::{self, Buffer};
use oni_engine::display::{self, Params, Screen};
use oni_engine::render::Device;
use objc2_core_video::{CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress};

/// The buffer's bytes as they lie in memory, row by row, its padding left out.
fn lying(buffer: &Buffer, w: u32, h: u32) -> Vec<u8> {
    let b = &buffer.0;
    // SAFETY: the buffer is locked for reading while its rows are copied, each `w` texels of four bytes.
    unsafe {
        assert_eq!(CVPixelBufferLockBaseAddress(b, CVPixelBufferLockFlags::ReadOnly), 0);
        let base = CVPixelBufferGetBaseAddress(b) as *const u8;
        let row = CVPixelBufferGetBytesPerRow(b);
        let out = (0..h as usize).flat_map(|y| std::slice::from_raw_parts(base.add(y * row), w as usize * 4).to_vec()).collect();
        CVPixelBufferUnlockBaseAddress(b, CVPixelBufferLockFlags::ReadOnly);
        out
    }
}

pub(crate) fn upload(device: &wgpu::Device, queue: &wgpu::Queue, pixels: &[[f32; 4]], w: u32, h: u32) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("linear"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let bytes: Vec<u8> = pixels.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    queue.write_texture(
        texture.as_image_copy(),
        &bytes,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 16), rows_per_image: None },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    texture
}

#[test]
fn the_canvas_holds_the_bytes_the_app_s_display_kernel_writes() {
    let d = Device::open().expect("a GPU");
    let (w, h) = (67u32, 19u32);
    // Ramps past both ends, a colour no screen shows and clear texels, so the clip, the dither and the ground are read.
    let pixels: Vec<[f32; 4]> = (0..w * h)
        .map(|i| {
            let t = (i % w) as f32 / (w - 1) as f32;
            if i / w == 3 { [0.0; 4] } else { [t * 1.3 - 0.1, t * t, 1.0 - t, 1.0] }
        })
        .collect();
    let source = upload(&d.device, &d.queue, &pixels, w, h).create_view(&Default::default());
    let k = Params { ground: display::ground(crate::ds::theme::canvas_codes()), ..Params::new(Screen::DisplayP3, w, h, 11) };
    let app = display::Gpu::new(&d.device);
    let theirs = display::Gpu::target(&d.device, w, h);
    app.run(&d.device, &d.queue, &source, &k, &theirs);
    let want = display::read_back(&d.device, &d.queue, &theirs, w, h).expect("read back");

    // SAFETY: the device is wgpu's Metal device, alive for the test.
    let raw = unsafe { d.device.as_hal::<wgpu::hal::api::Metal>() }.expect("a Metal device").raw_device().clone();
    let ours = canvas::target(&d.device, &raw, (w, h)).expect("an IOSurface canvas");
    display::Gpu::writing(&d.device, wgpu::TextureFormat::Bgra8Unorm).run(&d.device, &d.queue, &source, &k, &ours.texture);
    let _ = d.device.poll(wgpu::PollType::wait_indefinitely());
    let lying = lying(&ours.buffer, w, h);
    let got: Vec<u8> = lying.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
    assert_eq!(got, want, "the canvas GPUI samples is the app's, byte for byte");
    // Twin: the bytes read as they lie, blue first, are not the app's.
    assert_ne!(lying, want);
}
