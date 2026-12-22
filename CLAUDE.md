# Open Negative Initiative in Rust — working notes

ONI converts and edits film negatives. This workspace holds its engine, its desktop app (`oni-studio` on GPUI, macOS
today, Windows to come) and the engine of its Android app (`oni-mobile-ffi`, exported to Kotlin with UniFFI; the app is
`5e1y/open-negative-initiative-mobile`, checked out beside this repository). `README.md` says what each crate holds.

**The conversion is ONI's own.** The rendered image must not move, a small margin aside, but on purpose: the change named in
its task, proven by the checks and judged by the owner's eye on the reference roll. Everything else may change: flows, UX and UI answer to the
benches (`docs/ux-bench.md`, `docs/ui-bench.md`), the sidecar format too, as long as an update migrates what a person
already has on its own, so no one loses an edit. The Swift app is dead (owner's call, 2026-11-12) and gets no work: no
rule, constant, flow or behaviour is kept because Swift had it, and no check compares with it.

## Read by subject

Every design decision, with its reason, its date and its numbers, lies in one of these files. Read the one a change
touches before writing it; a new decision goes there, and here only when someone would break it without knowing it.

| Before touching | Read |
|---|---|
| RAW decoding, the white balance, the automatic keys | `docs/decisions/decode-and-balance.md` |
| How a digital photo is converted: virtual films, grain, halation, notches | `docs/decisions/digital-photos-on-film.md` |
| A stock file, a paper, the Frontier, the finish | `docs/decisions/stocks-and-papers.md` |
| The inversion, Lighting, Secret Sauce, slides | `docs/decisions/inversion-and-lighting.md` |
| Prepare the Roll, the generic film, single photos, the film base, sidecars, dust | `docs/decisions/rolls-and-files.md` |
| What is decoded when, the canvas, `wgpu`, speed | `docs/decisions/editor-and-speed.md` |
| A screen of the studio, its faces and greys, Wrapped, the welcome | `docs/decisions/interface.md` |
| A profile, a dependency, the CI, a build that refuses to run | `docs/build.md` |

`docs/README.md` lists the rest. **`docs/archive/` is history**: no rule there binds, no change updates it. Search with
`rg`, which leaves it out (`.ignore`); `grep -r` reads its megabytes whole.

## Hard rules

1. **Nothing is hidden from the person.** The app may act on its own, but every automatic step and every
   value of the conversion stays visible and reachable: the levels and gains stay shown and editable even
   while the automatic mode sets them. An automatic action writes only what it shows.
2. **Floating point end to end.** Images are `rgba32float` between every stage; a decode and its
   reductions (preview, halvings) are held in `rgba16float` (owner's call, half the memory); the render
   graph accepts no other texture format.
3. **Never a home-made demosaicer.** LibRaw demosaics, with every automatic knob pinned
   (`crates/oni-libraw/csrc/pinned.c`). Changing one moves every render.
4. **Zero anticipation.** A constant before a slider; a slider once use proves the constant wrong.
5. **Every change is logged in `docs/tasks.json`** before its commit, cited as `(#id)`. `scripts/task add TYPE TITLE DETAIL`
   writes the entry and prints its id; `scripts/task show ID`, `find WORDS` and `open` read the log. Never open the file.
6. **Every comment follows the comment rules**, in every file.
7. **The log says nothing of the person using the app.** No file, folder, disk, account or phone name
   reaches the log file, stderr or a sealed report: a photo is `anonymity::token`, a name inside a notice
   is `oni_i18n::named` (the screen shows it, the log masks it), and every line takes `anonymity::scrubbed`
   on its way out. A template naming something bare fails its check until it marks the name or is listed as
   never logged. A shipped binary names no folder or account of the machine that built it (`scripts/release-build`).
8. **Never a patch.** A problem is rectified at its source, never at its symptom: find what produces the
   wrong state and change that, even far from where it shows. Simplify and improve rather than add: no timeout,
   retry, clamp, flag or special case laid over a cause. A cause outside the app (a driver, a system quirk) is
   named where the code answers it.

## Comment rules

English; two lines at most per comment block; person-agnostic; say what and why, the why being a goal
or a constraint, never history, dates, tickets or rejected alternatives; delete a comment that restates
the code; a costly trap keeps its constraint and its number in two lines.

`scripts/comments` checks the length, the dates and the ticket numbers on the lines a change adds: run it before a commit.

## Checks

- **Every GPU kernel has a scalar CPU reference** beside it in `oni-render/src/kernel/<name>.rs`, and a test comparing
  them on settings that reach every branch.
- **A check that cannot see the bug is worse than none**: every numeric test carries a twin, a
  deliberately wrong variant asserted to fail.
- **Measure before theorising**, on real files: roll #8 (Nikon NEF) is the reference roll, the Lumix
  RW2 calibration files the second. `ONI_RAW_DIR` points the tests at a folder of RAWs.
- **Green tests are not proof that the app works.** Before saying a feature works, drive the real app through the user's
  flows on a Mac: open the gallery, select, double-click to edit, edit, go back, and watch for crashes.
- **Done** means every feature present and working, each proven by a check on ONI's own outputs, gestures replayed
  through the command layer.
- **Original RAW and image files are never deleted or rewritten**; sidecars and the library index may be, since a roll
  can be prepared again. The automated runs use a test copy of the reference roll.

## What breaks without knowing it

Each looks like a mistake and is not; the file named in the table above says why.

- **Two readings of a RAW.** A film's RAW (negative, slide, black and white) is read in its camera's own channels, no
  colour matrix; a digital photo's through its camera's matrix, and so are a roll or a photo laid on the generic film until
  `set_camera_matrix` turns it off. The balance is 5000 K / tint 0 (a slide's 5500 K), never the as-shot one.
- **A digital photo has no pipeline of its own**: it is shot on a virtual film, and the negative pipeline reads that scan
  unchanged. A stock chosen for a scan moves no pixel.
- **The render is the pure inversion**; a paper is a choice laid over it, never its reader. ONI Flat is no paper. Lighting
  acts on the negative and holds the photo's own black and white.
- **No reference carries a gain**: Prepare folds it into the black.
- **The automatic balance and white point read the photo before Lighting and its paper**, once, ahead, and are kept in the
  sidecar: a Lighting move or a paper never reads them again.
- **The code names no stock but the defaults**: a film or a paper is one file of `crates/oni-settings/stocks`. A key no file
  defines is kept as stored, never replaced.
- **Every older sidecar migrates on its own** and keeps its look: a change of a rest, a field or a stock carries its
  migration (`oni_settings::migrate`) and a format number.
- **A single photo's sidecar lies in the app's own folder**, never beside the photo.
- **Dust strokes and patches lie on the decoded scan**, before the crop, the turns, the exposure and the flat-field.
- **The editor reads a RAW at half size** (owner's call, 2026-10-22); De-dust, Details and every export read the whole.
- **The canvas never shows a tile, an empty frame or another photo** between two photos, a late render included; no photo
  is decoded twice (`cache::Flight`).
- **`wgpu-core` is vendored with two fixes** (`ONI:` comments): never bump or drop it before upstream ships both. Kernels
  read with `textureLoad`, never a filtering sampler.
- **The launch picture stays 3.4 s on purpose**, and the welcome is film: the app never draws its stage on the GPU.

## Build and test

| Command | What it does |
|---|---|
| `scripts/touched [BASE]` | What changed alone, in seconds: the unit tests of the crates touched, the test files changed, the crates above compiled; the loop's command |
| `scripts/test CRATE [FILTER]` | One crate's tests, only failures and one line of counts printed |
| `scripts/check` | Every test binary (8 min from nothing); at the end of a work stream, at a milestone or before a release (owner's call, 2026-11-25), never between two steps |
| `scripts/lint` | Clippy, warnings denied; outside `scripts/check` |
| `scripts/studio [folder]` | The app as the owner runs it (`--profile app`) |
| `cargo test -p oni-studio --test flows` | The studio's flows in its real window, on a Mac |
| `scripts/i18n` | New texts into the catalogues |
| `cargo hakari generate && cargo hakari manage-deps` | After any change of a dependency |

- **No change waits on a build** (owner's hard rule, 2026-12-22): seconds, or only the part that changed is built, tested or
  checked. Never a whole build, a whole suite or a CI run between two steps, nor a turn spent waiting on one; what was left
  out is said, and run whole at a milestone. A step that goes past a minute is a fault of the tooling, to fix at its source.
- **The loop stays under a minute.** `--release` is the shipped build and the benches' only.
- **One target directory per checkout**, or cargo links another worktree's build and calls it fresh.
- **On a cloud container** everything but the studio builds and tests; the GPU is software (lavapipe, 20 to 50 times
  slower), so GPU-heavy checks and every window run on the Mac.
- **The studio is built on macOS alone**: an edit that breaks it shows only there.
- **The phone's bindings are committed in its repository**: a change of `oni-mobile-ffi`'s surface needs them generated
  again there (`scripts/build-android-rust.sh`).

## Performance targets

While a parameter slides, the image follows each render's landing, one in flight and the latest waiting, at most one a
120 Hz frame, the histogram at 30 fps (owner's call); the rest of the interface runs at 120 fps at least. Responsiveness
beats frame rate: measure input-to-photon latency and frame-time consistency, never the average alone, with the frame cap
and vsync lifted. How: `docs/decisions/editor-and-speed.md`.

## Interface rules

- **Every screen is built from the design system** (`crates/oni-studio/src/ds`, its tokens in `ds/theme`): no literal size,
  colour or radius outside it, so a change of look is one edit. The design system is ONI's own, its tokens kept by hand; its look follows the art
  direction and the UI bench.
- **Every length is a whole point** (owner's call, 2026-12-09): no size, radius, gap, stroke or font size with a fraction; a length
  computed from a photo's fit or a scene's scale is rounded where it is laid. The studio lays every length through `theme::px`, which names
  in a debug build's log any other, and every flow fails on it; a photo alone lies on the screen's own pixels.
- **The studio is the Slint app 2.0.5 translated to GPUI** (owner's call, 2026-12-11): what it lost of that app comes back,
  and it departs from it only where the owner says so or a bench shows a better way, until the owner judges the port
  finished.
- **Any screen, flow or interaction may be rethought whole** when the benches show a better way. A step that secures a good
  conversion, such as the film base pick offered first in the editor's Colour tab, is never removed; Skip passes it only
  on the hand's word.
- **Every text the app shows is translated**: English in the source, French and Spanish in
  `crates/oni-i18n/lang/<lang>/LC_MESSAGES/oni-ui.po`, which the app reads: `tr("…")`, `tr!("… {name}", name = …)`,
  `trc(context, "…")`, `trn(one, many, n)` and `marked("…")` for a constant or a label shown later. `scripts/i18n` adds new
  texts to the catalogues; the catalogue check fails while one lacks a translation or loses a placeholder. Logs, keys and
  what files read stay English. The language is Settings > General's, else the system's
  (`ONI_LANGUAGE` for the checks, which read English).

## Working loop

- **The app is always launched in the background, without the focus** (owner's rule), so the owner keeps
  working: a bench does it by itself, any other launch sets `ONI_BACKGROUND=1`, the owner's app included.
- **Local first.** Build and test on a Mac or in the session's container; GitHub Actions only for Windows, never something to
  wait on between steps.
- **Fast by default**: tests on two frames of the reference roll, the whole roll on demand. An
  adversarial review only for code that touches the user's files (settings, sidecars, library).
- **No release or publication** without the owner's word. Commits, pushes and merges of this repository
  need no confirmation.
- **Nothing private goes into this public repository**: no email address, no machine or account detail.
  A `User-Agent` sent to crates.io or any other service is generic.

## Roadmap

1. A usable editor, at the performance targets above.
2. Archive and rolls.
3. The full tool set (De-dust, flat-field, contact sheet, paper proof, full export).
4. Windows.
5. Public beta on both systems.

Each is closed by a measure or by the owner's judgement in hand. The Android app ships beside them (owner's call,
2026-12-17), its own notes in its repository. Then the **Frontier Look Lab** (the measured SP-3000
table unbaked into parameters, the paper curve edited as a graph, each parameter showing a "neutral" and
a "Frontier" value; research in `docs/research/frontier/`) and **frame detection on a click** (the frame
edge in Crop, the measure window in Prepare the Roll). Later: tablets (iPad, Android), sending images to
the phone, a physical keyboard speaking the same commands, and a way to support the project.
