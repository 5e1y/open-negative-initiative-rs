# The editor: decode, canvas, speed

Read before touching what is decoded when, what the canvas shows while it waits, the render threads or `wgpu`.

- **The editor reads a RAW at LibRaw's half size** (owner's call, 2026-10-22): 3 to 5 times faster to open, no
  difference on screen; the whole decode is a Settings choice, and Details, De-dust and every export read it.
- **A photo is decoded on its selection**: a plain press leaving one photo selected decodes it into the disk cache behind the hand's work;
  an open photo's neighbours are decoded ahead into the disk cache, two either side, the next first
  (`editor::decode_ahead`), the last three photos rendered kept on the GPU (`canvas::KEPT`); an opening whose decode another thread runs waits for it and reads it back
  (`cache::Flight`), never LibRaw twice. The full resolution is built only once it serves (owner's call, 2026-11-29): De-dust, Details'
  loupe, the whole decode Settings asks, a view showing more pixels than the preview holds, and at fit past the preview only after the
  neighbours.
- **On the phone, nothing the hand asks waits on a computation** (owner's call, 2026-12-22: 0 ms felt, on heavy files too). The whole roll is
  made ready from its opening, the photo the hand stands on first, then its neighbours walking away (`screen::ahead`): decoded into the disk
  cache, 1.4 GB at most (38 photos at 24 MP), its automatic balance and white point read, and a 960 px stand-in kept beside its tile
  (`Core::stand_in`), which the settings' own signature tells current. Each step waits behind the viewer's work, half a second at most.
- **A gesture's frames hold what the phone renders in 8 ms** (`pace::Definition`): two late renders in a row halve their pixels, sixty early
  ones double them, between 0.3 and 4 million; the frame that settles is always whole, so no phone's speed moves a settled pixel. A paste or a
  reset of the roll draws the open photo before it writes the files.
- **The phone says its own times** (`Core::waited`): the median and the 95th percentile of an opening, an edit, a tile and a photo read
  ahead. A speed is claimed on those, read on a phone, never on the cloud container's software GPU.
- **No empty frame between two photos, and never another photo** (owner's calls, 2026-11-29, 30 and 2026-12-13): an opening stands on its
  preview, the file's picture as it holds it (a RAW's embedded JPEG, any other file read small, a negative shown as the negative it is),
  framed as the photo is (`geometry::scan_from`), read ahead for the neighbours and for the photo a press selects in the gallery; never on its
  tile, which the canvas never shows, a photo with no preview opening on an empty canvas. ONI's render then dissolves over it
  (`motion::DISSOLVE_IN`, 240 ms, none under Reduce Motion); the canvas never shows a photo other than the one picked, a render of the photo
  left landing late included. From the gallery the tile cross-fades into the preview as its flight starts, in the tile's place, and the
  preview flies and grows into the canvas; leaving the editor, the canvas's picture flies back and the tile cross-fades in over it
  (`editor::flight`, `motion::CROSS_FADE`).
- **The version's picture stays 3.4 s at every launch a person makes** (owner's call, 2026-11-27): a launch is the picture's showing, so
  the starter gives way once the kernels are compiled and `starter::HELD` has passed, longer only after an update while the kernels
  compile (6 to 8 s on an M2 Max). A bench and the flows hold no picture.
- **`wgpu` with WGSL** runs on Metal (macOS), DirectX 12 (Windows) and Vulkan (Android). Kernels read with
  `textureLoad` or storage buffers and interpolate themselves: `rgba32float` filtering is optional.
- **The kernels a device compiled are kept from one launch to the next** where Vulkan is the backend (`oni_graph::keep_kernels_in`, the
  phone's `caches/Kernels`): an Android driver keeps none by itself. The file names its driver and carries a checksum; one of another
  driver, cut short or altered is dropped and written again. The engines of one device share one map of them, so none is compiled twice.
- **wgpu-core is vendored** (`vendor/wgpu-core`, 30.0.2, `[patch.crates-io]`) for upstream's fix gfx-rs/wgpu#9958, on trunk for wgpu 31 and
  in no wgpu 30 release (30.0.2 included) (`ONI:` comment in `src/device/resource.rs`): a poll's wait that ran out while another thread emptied the queue
  panicked on an assert, killing the render thread when the canvas waited on the GPU in slices as others submitted; and for a surface's
  configure, which wgpu refuses (GpuWaitTimeout) whenever another thread submits during its wait, though ONI draws on a surface from one
  thread alone: on a phone that refusal left the surface unconfigured and its next frame panicked (`ONI:` comments in `resource.rs`).
  The copy goes once wgpu ships both.

## Performance targets

- **While a parameter slides**, the image follows each render's landing (one in flight, the latest
  waiting, at most one a 120 Hz frame) and the histogram counts at 30 fps, so fast-renewing caches never flood RAM or GPU (owner's call).
- **The rest of the interface** (knob, labels, hovers, scrolling) runs as fast as it can, 120 fps at
  least on Apple silicon.
- **Responsiveness beats frame rate**: a constant 60 fps with very low input-to-photon latency is
  preferred over a 120 fps that feels loose. Measure input-to-photon latency and frame-time consistency
  (no spikes, no deep buffering), never the average frame rate alone.
- **Benchmarks lift the frame cap and vsync**, so they measure the real rate, not the screen's.
- How: `docs/research/performance.md`. In short, the settings store stays in Rust, the window reading
  each displayed value and writing once a notch; a latest-value slot keeps one render in flight and one
  pending; full resolution renders only the visible region plus the filter margin, a preview pyramid
  serves gestures. The display path starts 8-bit, with the screen-profile conversion
  isolated in one kernel; 16-bit and EDR come later through a presentation ONI owns.
