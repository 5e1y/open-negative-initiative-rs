//! The canvas's targets: IOSurface-backed textures the display kernel writes and GPUI samples, three of a size in turn.

use super::Buffer;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::{CFDictionary, CFRetained, CFString};
use objc2_core_video::{
    CVPixelBufferCreate, CVPixelBufferGetIOSurface, kCVPixelBufferIOSurfacePropertiesKey, kCVPixelFormatType_32BGRA, kCVReturnSuccess,
};
use objc2_metal::{MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage};

/// A texture the display kernel writes and GPUI samples, on one IOSurface.
pub(crate) struct Target {
    pub(crate) buffer: Buffer,
    pub(crate) texture: wgpu::Texture,
}

/// A target's sides are whole steps of this many pixels, a render written in its corner: a pan, a zoom or a resize
/// that moves the render's size within a step lays it on the targets already made.
const STEP: u32 = 256;

/// Three targets of one size: one shown, one perhaps still read by a frame in flight, one written.
#[derive(Default)]
pub(super) struct Ring {
    targets: Vec<Target>,
    size: (u32, u32),
    next: usize,
}

impl Ring {
    /// The next target for a render of `size`, its buffer saying the corner the render writes.
    pub(super) fn next(&mut self, device: &wgpu::Device, size: (u32, u32)) -> Result<(Buffer, wgpu::Texture), String> {
        let whole = stepped(size);
        if self.size != whole || self.targets.is_empty() {
            // SAFETY: the device is wgpu's Metal device, alive as long as `device`.
            let raw = unsafe { device.as_hal::<wgpu::hal::api::Metal>() }.ok_or("a Metal device")?.raw_device().clone();
            self.targets = (0..3).map(|_| target(device, &raw, whole)).collect::<Result<_, _>>()?;
            self.size = whole;
        }
        let t = &self.targets[self.next];
        self.next = (self.next + 1) % self.targets.len();
        Ok((Buffer(t.buffer.0.clone(), size), t.texture.clone()))
    }
}

/// A render's size rounded up to whole steps on each side.
fn stepped((w, h): (u32, u32)) -> (u32, u32) {
    (w.max(1).div_ceil(STEP) * STEP, h.max(1).div_ceil(STEP) * STEP)
}

/// An IOSurface-backed BGRA pixel buffer and the wgpu texture the display kernel writes into the same memory.
pub(crate) fn target(device: &wgpu::Device, raw: &Retained<ProtocolObject<dyn MTLDevice>>, (w, h): (u32, u32)) -> Result<Target, String> {
    // SAFETY: the key is a CoreVideo constant.
    let key: &CFString = unsafe { kCVPixelBufferIOSurfacePropertiesKey };
    let empty = CFDictionary::<CFString, CFString>::empty();
    let attrs = CFDictionary::<CFString, CFDictionary>::from_slices(&[key], &[empty.as_opaque()]);
    let mut out = std::ptr::null_mut();
    // Core Video lays a pixel buffer on an IOSurface in B, G, R, A order alone (kCVReturnInvalidPixelFormat for R, G, B, A).
    // SAFETY: the dimensions are positive and the output pointer writable.
    let status = unsafe {
        CVPixelBufferCreate(None, w as usize, h as usize, kCVPixelFormatType_32BGRA, Some(attrs.as_opaque()), std::ptr::NonNull::from(&mut out))
    };
    if status != kCVReturnSuccess {
        return Err(format!("CVPixelBufferCreate: {status}"));
    }
    // SAFETY: a successful create hands over a retained, non-null buffer.
    let buffer = unsafe { CFRetained::from_raw(std::ptr::NonNull::new(out).ok_or("no pixel buffer")?) };
    let surface = CVPixelBufferGetIOSurface(Some(&buffer)).ok_or("the buffer has no IOSurface")?;
    // SAFETY: a plain 2D descriptor of positive size.
    let desc = unsafe { MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(MTLPixelFormat::BGRA8Unorm, w as usize, h as usize, false) };
    desc.setUsage(MTLTextureUsage::ShaderWrite | MTLTextureUsage::ShaderRead);
    desc.setStorageMode(MTLStorageMode::Shared);
    let mtl = raw.newTextureWithDescriptor_iosurface_plane(&desc, &surface, 0).ok_or("no texture on the IOSurface")?;
    // SAFETY: the texture is the descriptor's, one layer and one level, and outlives nothing wgpu holds.
    let hal = unsafe {
        wgpu::hal::metal::Device::texture_from_raw(
            mtl,
            wgpu::TextureFormat::Bgra8Unorm,
            MTLTextureType::Type2D,
            1,
            1,
            wgpu::hal::CopyExtent { width: w, height: h, depth: 1 },
            None,
        )
    };
    let desc = wgpu::TextureDescriptor {
        label: Some("canvas"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    // SAFETY: the hal texture matches the descriptor and starts uninitialised.
    let texture = unsafe { device.create_texture_from_hal::<wgpu::hal::api::Metal>(hal, &desc, wgpu::TextureUses::UNINITIALIZED) };
    Ok(Target { buffer: Buffer(buffer, (w, h)), texture })
}


#[cfg(test)]
mod tests {
    use super::stepped;

    #[test]
    fn a_target_is_laid_in_whole_steps_and_a_size_within_one_keeps_it() {
        assert_eq!(stepped((1, 1)), (256, 256));
        assert_eq!(stepped((256, 257)), (256, 512));
        assert_eq!(stepped((1700, 1100)), (1792, 1280));
        // A pan or a resize within a step keeps the targets; twin: one past it lays new ones.
        assert_eq!(stepped((1600, 1050)), stepped((1700, 1100)));
        assert_ne!(stepped((1792, 1100)), stepped((1793, 1100)));
    }
}
