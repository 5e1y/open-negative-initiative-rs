//! The graph on its GPU: opening, limits, statistics and purging.

use super::*;
use std::sync::OnceLock;

/// The process's GPU: the high-performance adapter, and one device on it at the adapter's own limits.
#[derive(Clone)]
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// A runner's software adapter (WARP, lavapipe), 20 to 50 times slower than a GPU: no GPU budget is timed on it.
    pub fn software(&self) -> bool {
        self.adapter.get_info().device_type == wgpu::DeviceType::Cpu
    }
}

static GPU: OnceLock<Result<Gpu, Error>> = OnceLock::new();

/// The one device every graph and window of a process records on, opened at the first call: devices
/// opened side by side crashed Windows' software adapter (WARP) in 5 checks' runs of 30, one at a time in none.
pub fn gpu() -> Result<Gpu, Error> {
    GPU.get_or_init(|| pollster::block_on(open_gpu())).clone()
}

/// The system's own backend: Metal on the Mac, DirectX 12 on Windows, where wgpu would try Vulkan and GL first;
/// elsewhere Vulkan, a phone's and a cloud container's software one.
const OWN: wgpu::Backends = if cfg!(target_os = "macos") {
    wgpu::Backends::METAL
} else if cfg!(windows) {
    wgpu::Backends::DX12
} else {
    wgpu::Backends::VULKAN
};

/// Vulkan's memory taken from the system as it is needed: a phone counts the rooms wgpu would keep ahead, 0.2 GB of them,
/// as the app's own.
const HINTS: wgpu::MemoryHints = if cfg!(any(target_os = "macos", windows)) { wgpu::MemoryHints::Performance } else { wgpu::MemoryHints::MemoryUsage };

/// The backend the app runs on; `ONI_WGPU_BACKEND` alone names another, for a try. A person's `WGPU_BACKEND`, set
/// for another project, put the app on Vulkan.
fn backends(named: Option<wgpu::Backends>, own: wgpu::Backends) -> wgpu::Backends {
    named.unwrap_or(own)
}

/// What `ONI_WGPU_BACKEND` names, in `WGPU_BACKEND`'s comma list.
fn named() -> Option<wgpu::Backends> {
    std::env::var("ONI_WGPU_BACKEND").ok().map(|list| wgpu::Backends::from_comma_list(&list))
}

async fn open_gpu() -> Result<Gpu, Error> {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends(named(), OWN);
    let instance = wgpu::Instance::new(descriptor);
    let options = wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() };
    let adapter = instance.request_adapter(&options).await.map_err(|e| Error::NoAdapter(e.to_string()))?;
    // The adapter's own limits, as the defaults stop textures at 8 192 px; clearing a texture in place lets a sheet laid
    // every notch reuse the last one's, and a BGRA storage texture is a canvas written in place in an IOSurface.
    let required_features = adapter.features() & (wgpu::Features::CLEAR_TEXTURE | wgpu::Features::BGRA8UNORM_STORAGE | wgpu::Features::PIPELINE_CACHE);
    let descriptor = wgpu::DeviceDescriptor { required_limits: adapter.limits(), required_features, memory_hints: HINTS, ..Default::default() };
    let (device, queue) = adapter.request_device(&descriptor).await.map_err(|e| Error::NoDevice(e.to_string()))?;
    kernels::open(&device, &adapter);
    Ok(Gpu { instance, adapter, device, queue })
}

/// The GPU memory the process holds, in bytes, its rooms counted whole; none before the GPU opens or where it is not told.
pub fn reserved() -> Option<u64> {
    GPU.get()?.as_ref().ok()?.device.generate_allocator_report().map(|r| r.total_reserved_bytes)
}

/// One wait's slice: wgpu holds the device's snatch lock through a poll's wait, which a window's present
/// takes to write, so a render waited on whole would hold the interface's present 20 to 140 ms.
const WAIT_SLICE: std::time::Duration = std::time::Duration::from_millis(1);

/// Returns once the GPU has run `index` on `device`; an error names a device lost.
pub fn ran(device: &wgpu::Device, index: &wgpu::SubmissionIndex) -> Result<(), Error> {
    loop {
        match device.poll(wgpu::PollType::Wait { submission_index: Some(index.clone()), timeout: Some(WAIT_SLICE) }) {
            Ok(_) => return Ok(()),
            Err(wgpu::PollError::Timeout) => {}
            Err(e) => return Err(Error::Lost(e.to_string())),
        }
    }
}

impl Graph {
    /// The default adapter, tiles at `TEXTURE_SIDE` or the device's own limit if lower.
    pub fn new() -> Result<Self, Error> {
        Self::with_max_side(TEXTURE_SIDE)
    }

    /// Tiles and render pieces at most `max_side` pixels a side.
    pub fn with_max_side(max_side: u32) -> Result<Self, Error> {
        let gpu = gpu()?;
        let info = gpu.adapter.get_info();
        Ok(Self::from_device(gpu.device, gpu.queue, format!("{} ({:?})", info.name, info.backend), max_side))
    }

    /// A graph on a device another crate already opened, so one GPU serves the whole app. Tiles
    /// follow the device's own texture limit, which the caller chose when it requested the device.
    pub fn from_device(device: wgpu::Device, queue: wgpu::Queue, adapter: String, max_side: u32) -> Self {
        let limits = device.limits();
        let uniforms = Uniforms {
            buffer: dispatch::ring(&device),
            at: 0,
            align: u64::from(limits.min_uniform_buffer_offset_alignment.max(limits.min_storage_buffer_offset_alignment)).max(16),
            staged: Vec::new(),
            staged_from: 0,
            first: 0,
            wrapped: false,
        };
        Self {
            pool: Pool::new(device.clone()),
            device,
            queue,
            layouts: HashMap::new(),
            instanced: HashMap::new(),
            kernels: Default::default(),
            max_side: max_side.min(limits.max_texture_dimension_2d).max(1),
            max_buffer: limits.max_buffer_size,
            dispatches: 0,
            pixels: 0,
            copies: 0,
            uniforms,
            packer: None,
            adapter,
            last: None,
        }
    }

    /// A graph of its own on this one's device, whose kernels either compiles serve both.
    pub fn beside(&self) -> Self {
        let beside = Self::from_device(self.device.clone(), self.queue.clone(), self.adapter.clone(), self.max_side);
        Self { kernels: self.kernels.clone(), ..beside }
    }

    /// The device and queue the graph records on, for a kernel beside it on the same GPU.
    pub fn device(&self) -> (wgpu::Device, wgpu::Queue) {
        (self.device.clone(), self.queue.clone())
    }

    /// The device and the graph's last submission, which `ran` waits on with the graph let go.
    pub fn last_submission(&self) -> Option<(wgpu::Device, wgpu::SubmissionIndex)> {
        Some((self.device.clone(), self.last.clone()?))
    }

    pub fn max_side(&self) -> u32 {
        self.max_side
    }

    pub fn stats(&self) -> Stats {
        Stats {
            dispatches: self.dispatches,
            pixels: self.pixels,
            copies: self.copies,
            textures_created: self.pool.created,
            live_bytes: self.pool.meter.live.load(Ordering::Relaxed),
            peak_bytes: self.pool.meter.peak.load(Ordering::Relaxed),
            idle_textures: self.pool.idle(),
            pipelines: self.kernels.len(),
        }
    }

    /// Frees every idle texture; a caller short of memory clears its caches too.
    pub fn purge(&mut self) {
        self.pool.purge();
    }

    /// The bytes idle textures may hold between renders.
    pub fn idle_budget(&mut self, bytes: u64) {
        self.pool.idle_bytes = bytes;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_s_own_backend_unless_oni_names_another() {
        assert_eq!(backends(None, wgpu::Backends::DX12), wgpu::Backends::DX12);
        assert_eq!(backends(Some(wgpu::Backends::VULKAN), wgpu::Backends::DX12), wgpu::Backends::VULKAN);
        #[cfg(target_os = "macos")]
        assert_eq!(OWN, wgpu::Backends::METAL, "the Mac on Metal alone");
        #[cfg(windows)]
        assert_eq!(OWN, wgpu::Backends::DX12, "Windows on DirectX 12 alone");
        // Twin: wgpu's own default would let Vulkan or GL win.
        assert!(wgpu::Backends::default().contains(wgpu::Backends::VULKAN | wgpu::Backends::GL));
    }
}
