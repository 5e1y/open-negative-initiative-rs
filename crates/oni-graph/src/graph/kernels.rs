//! The kernels compiled: shared by the graphs that run beside each other, and their machine code kept from one launch to
//! the next where the driver leaves that to the app, as every Android one does.

use super::*;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// A stage's shader by its static text's address and length, its count of auxiliary inputs, and whether it draws many
/// instances: read without reading the shader.
pub(super) type Key = (usize, usize, usize, bool);

/// The pipelines compiled, each once whichever graph asks first; the others wait for that one alone.
#[derive(Clone, Default)]
pub(super) struct Kernels(Arc<Mutex<HashMap<Key, Arc<OnceLock<wgpu::ComputePipeline>>>>>);

impl Kernels {
    pub fn get(&self, key: Key) -> Option<wgpu::ComputePipeline> {
        self.held().get(&key)?.get().cloned()
    }

    pub fn compiled(&self, key: Key, compile: impl FnOnce() -> wgpu::ComputePipeline) -> wgpu::ComputePipeline {
        let slot = self.held().entry(key).or_default().clone();
        slot.get_or_init(compile).clone()
    }

    pub fn len(&self) -> usize {
        self.held().values().filter(|p| p.get().is_some()).count()
    }

    fn held(&self) -> std::sync::MutexGuard<'_, HashMap<Key, Arc<OnceLock<wgpu::ComputePipeline>>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The most the file may weigh: a driver never drops an older build's kernels from it, so past this it starts over.
const MOST: usize = 32 << 20;

/// The driver's cache of the process's one device, and what its file last held.
struct Kept {
    device: wgpu::Device,
    cache: wgpu::PipelineCache,
    file: Option<PathBuf>,
    written: Mutex<u64>,
}

static FOLDER: OnceLock<PathBuf> = OnceLock::new();
static KEPT: OnceLock<Kept> = OnceLock::new();

/// Keeps the kernels' machine code in `folder`, a cache the system may empty; called before the GPU opens.
pub fn keep_kernels_in(folder: PathBuf) {
    let _ = FOLDER.set(folder);
}

/// The driver's cache on `device`, read from its file; nothing where the backend keeps its own.
pub(super) fn open(device: &wgpu::Device, adapter: &wgpu::Adapter) {
    if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
        return;
    }
    let name = wgpu::util::pipeline_cache_key(&adapter.get_info());
    let file = FOLDER.get().zip(name).map(|(folder, name)| folder.join(name));
    let data = file.as_deref().and_then(read);
    let written = data.as_deref().map_or(0, sum);
    // SAFETY: the bytes are `get_data`'s, their sum checked as they are read; wgpu refuses another driver's.
    let cache = unsafe { device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor { label: Some("kernels"), data: data.as_deref(), fallback: true }) };
    let _ = KEPT.set(Kept { device: device.clone(), cache, file, written: Mutex::new(written) });
}

/// The cache a pipeline of `device` is compiled through.
pub fn kernels_of(device: &wgpu::Device) -> Option<&'static wgpu::PipelineCache> {
    KEPT.get().filter(|k| k.device == *device).map(|k| &k.cache)
}

/// The kernel `source` on `layout`, its machine code read from the driver's cache where an earlier launch compiled it.
pub(super) fn compile(device: &wgpu::Device, name: &str, source: String, layout: &wgpu::PipelineLayout) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(name), source: wgpu::ShaderSource::Wgsl(source.into()) });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(name),
        layout: Some(layout),
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: kernels_of(device),
    })
}

/// Writes what the driver compiled since the file was last written: called once the kernels are ready, off the hand's path.
pub fn keep_kernels() -> std::io::Result<()> {
    let Some((kept, cache_file)) = KEPT.get().and_then(|k| Some((k, k.file.as_deref()?))) else { return Ok(()) };
    let mut written = kept.written.lock().unwrap_or_else(|e| e.into_inner());
    let Some(data) = kept.cache.get_data().filter(|d| sum(d) != *written) else { return Ok(()) };
    if data.len() > MOST {
        return if cache_file.exists() { std::fs::remove_file(cache_file) } else { Ok(()) };
    }
    write(cache_file, &data)?;
    *written = sum(&data);
    Ok(())
}

/// FNV-1a on whole words, so megabytes are summed in a millisecond.
fn sum(data: &[u8]) -> u64 {
    let word = |c: &[u8]| c.iter().rev().fold(0u64, |w, b| w << 8 | u64::from(*b));
    data.chunks(8).fold(0xcbf2_9ce4_8422_2325 ^ data.len() as u64, |h, c| (h ^ word(c)).wrapping_mul(0x0100_0000_01b3).rotate_left(23))
}

/// A driver may crash on bytes it did not write whole, so a file cut short or damaged reads as none.
fn read(file: &Path) -> Option<Vec<u8>> {
    let mut data = std::fs::read(file).ok()?;
    let stored = u64::from_le_bytes(data.split_off(data.len().checked_sub(8)?).try_into().ok()?);
    (sum(&data) == stored).then_some(data)
}

/// Laid beside the file then put in its place, so an app killed meanwhile leaves the last one whole.
fn write(file: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let beside = file.with_extension("new");
    std::fs::write(&beside, [data, &sum(data).to_le_bytes()].concat())?;
    std::fs::rename(&beside, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_reads_back_whole_or_not_at_all() {
        let folder = std::env::temp_dir().join(format!("oni-kernels-{}", std::process::id()));
        let file = folder.join("kernels");
        let data: Vec<u8> = (0..10_003u32).map(|i| (i * 31 % 251) as u8).collect();
        write(&file, &data).unwrap();
        assert_eq!(read(&file).as_deref(), Some(data.as_slice()));
        // Twins: a byte turned, then a file cut short, then none.
        let whole = std::fs::read(&file).unwrap();
        let mut turned = whole.clone();
        turned[5_000] ^= 1;
        std::fs::write(&file, &turned).unwrap();
        assert_eq!(read(&file), None);
        std::fs::write(&file, &whole[..whole.len() - 1]).unwrap();
        assert_eq!(read(&file), None);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(read(&file), None);
    }

    #[test]
    fn a_kernel_is_compiled_once_for_every_graph_beside_the_first() {
        let Ok(gpu) = gpu() else {
            eprintln!("no adapter: the kernels are not exercised");
            return;
        };
        let pipeline = || {
            let source = wgpu::ShaderSource::Wgsl("@compute @workgroup_size(1) fn main() {}".into());
            let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source });
            gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: None,
                layout: None,
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: kernels_of(&gpu.device),
            })
        };
        let (one, key) = (Kernels::default(), (1, 2, 3, false));
        let beside = one.clone();
        let first = one.compiled(key, pipeline);
        assert!(beside.get(key) == Some(first.clone()) && beside.compiled(key, || unreachable!()) == first && beside.len() == 1);
        // Twin: graphs apart compile their own.
        assert_eq!(Kernels::default().get(key), None);
    }
}
