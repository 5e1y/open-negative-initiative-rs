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
  (`Core::stand_in`), which the settings' own signature tells current. The four photos around the open one are laid on the GPU as well, so a
  move to one only renders it. The next file is read from its card while one decodes. Each step waits until the hand has rested 300 ms,
  however long it moves: a decode beside a gesture made its frames late.
- **A photo stays sharp under a gesture** (owner's call, 2026-12-22, who refused the blur of a definition brought down to a third): a hand's
  frames hold every pixel the screen shows, half of them at most on a GPU that would leave it under 60 images a second
  (`pace::Definition`: four renders over 15 ms in a row, back once twenty of the halved ones take under 6). A render is timed on the GPU
  alone, before the screen is asked for an image: that wait lasts up to a refresh whatever the render took, and counted as slowness it
  brought every phone to its floor. The frame that settles is always whole. A paste or a reset of the roll draws the open photo before it
  writes the files.
- **A double tap's zoom renders nothing on its way** (owner's call, 2026-12-22: the way in and out must be fluid): the picture it ends on is
  rendered first (`Core::glide`, a frame or two, the view still), then every frame lays two pictures already encoded, the photo whole under
  the zoomed one, which comes in between a quarter and three fifths of the way (`screen::glide`). Rendered on its way, the photo was computed
  at each half step of scale going in and at every frame going out. The full resolution 100 % reads is built from the first tap (`Core::nears`).
- **On the phone, a digital photo's scans are made while no frame is asked** (`screen::rest`), a band at a time so a frame asked meanwhile
  waits behind one alone: its full scan first, without which a zoomed photo stays on its preview's, the last frame then laid again; then,
  while the row of films is on the screen and the hand has rested 150 ms, the two films each side of the photo's own, so the next one tried
  lands at once.
- **Detail's taps are weighed once a render**, in its uniform, and the kernels past it (the sauce, a black and white's luma, the output clip)
  run in its columns' own pass: a notch writes the frame one time less and computes no `erf` a pixel.
- **The phone says its own times** (`Core::waited`): the median and the 95th percentile of an opening, an edit, a tile, a photo decoded
  ahead and a file read from its card. A speed is claimed on those, read on a phone, never on the cloud container's software GPU.
- **A RAW is unpacked, scaled and handed out on every core** (2026-12-23, #6365): LibRaw ran all but one of its loops on one. A 47 MP Lumix
  file at half size went from 720 to 225 ms on four cores, a 24 MP one from 250 to 140, the pixels the same. Its cache file is written behind
  the picture, which waits on no disk (`decode_time <raw>` in `oni-decode`'s examples times it).
- **A photo opened for the first time is decoded once** (2026-12-23, #6366): the decode it is shown from gives the copy its automatic modes
  read (`copies::keep_of`), where each made its own. A decode running behind for another photo is called off as the hand's starts and begins
  again after it (`decode_gate::placed`): two at once took twice as long each.
- **The film base is read on a frame made before the hand asks** (`Measurer::prepare_base`, 2026-12-23): the open photo's bare frame is
  rendered once behind the hand and kept in memory, so each probe and pick reads a disc of pixels, waiting on no other reading. The
  phone's gestures are timed by `cargo run -p oni-mobile-ffi --profile app --example roll_steps -- <empty folder>`.
- **A step on the roll is seen before it is written** (`Core::seen_first`, 2026-12-23): on the phone the open photo's frame is asked once the
  step stands in memory, then the other photos' sidecars are written, one sync each, within the same call, so a refusal is still told by it.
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

## The memory an export takes

A phone ends an app past its share of memory: a 47 MP digital photo's export took 2.5 GB (2.9 as a TIFF), its opening from a
JPEG 1.6 GB. Measured with `cargo run --profile app -p oni-mobile-ffi --example export_peak`, the software GPU's textures counted
as a phone's are: 1.45 GB (1.6 as a TIFF), and 0.65 GB to open the JPEG; 0.45 GB held after it, 1.3 before. No pixel moved.

- **A photo is never held whole in floats on its way to the GPU**: `oni_decode::Frame` keeps the file's own samples, a quarter
  of the weight, and makes each band's floats as `Uploader::upload_rows` asks it. A band waits for the GPU to have taken the one
  before the last: written ahead of it, wgpu keeps every band in staging memory, the photo's weight again.
  The device being the process's own, that wait may deliver another thread's callbacks: whoever reads a buffer waits on its
  mapping (`oni_graph::mapped`), never on the submission alone.
- **A reduction reads its source by rows** (`oni_decode::plain::shrink`), the `image` crate's own result bit for bit.
- **A band is counted in pixels, not in rows**: each stage's texture holds it at 16 bytes a pixel. The phone's is drawn in
  near-square pieces of half a million pixels (`PIECE_PIXELS`), whose stages draw their neighbours' pixels again less
  than thin rows of that weight do. The whole export takes a tenth to a fifth longer on the software GPU.
- **The halation's plate is drawn by bands off a full frame** (`Graph::materialise_banded`): whole, with its three blurs, it
  took 0.24 GB more than an export with no halation, which passed on the owner's phone where CineStill 800T's did not
  (2026-12-28). With the pieces, the GPU's most went from 1 183 to 690 MB, the app's from 1 440 to 940. The editor draws it at once
  off its preview: bands cost a notch of Halation a third more.
- **The photo is weighed, then made ready** (`RollModel.readyExport`): the two at once took 0.18 GB more than either.
- **The log says the memory at each step of an export, the GPU's apart** (`readied::taken`): a real GPU's never counts in the
  app's own figure, and the software one, which counts only what is written, hides what is reserved: `export_peak` prints both.
- **A TIFF is written by bands as a JPEG is** (`oni_export::streamed`), at most four compressed at once; a resize, a printer
  profile and the gain map still take the frame whole.
- **The phone's export asks the editor's room back** (`Core::lightened`): the photos around the open one, the zoom's whole
  one, the renders kept. Nothing is read ahead while an export is chosen or written, and one photo decodes at a time.
- **A long session holds what its first round held** (`--example session`, the same photos opened, edited and drawn round after
  round: 1 071, 1 077, 1 077 MB): no cache grows without end. What it holds goes where nobody looks: the canvas's idle textures as
  its window goes (Home, 1 050 to 740 MB), the measures' own copies with the rest as the system asks memory back (480 to 335 MB, an
  empty engine being 200).
- **Away from the screen nothing is read ahead** (`Core::in_view`): the reading went on after the memory was given back and took it
  again, where Android allows an app half as much.
- **A graph beside the canvas's keeps 64 MB idle** (`READER_IDLE`), and the bands of one photo are one render: they pass each other
  their textures, or an export takes 5 % longer.
- **Vulkan's memory is asked as it is used** (`HINTS`): wgpu's own blocks keep 0.2 GB more ahead of any need.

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
