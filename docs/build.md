# Building, checking and the CI

Read before changing a profile, a dependency, a build script or the CI, or when a build refuses to run. The commands of every day are in `CLAUDE.md`.

## Checks

`scripts/check` runs every check: one build (8 min from nothing, seconds when incremental), then every test binary at
once, the longest on the last run first: every binary under 30 s but the studio's flows (about 80 s beside the others, 47 s alone) and roll #8's when
`ONI_RAW_DIR` names it (up to 6 minutes). It runs at the end of a work
stream, at a milestone or before a release (owner's call, 2026-11-25); in between, the app is built and the owner tests
it live. `--release` is the shipped build and the
benches' only. LibRaw is vendored in `crates/oni-libraw/libraw` (master 4ebe3c74, 0.23's snapshot) and built by `build.rs`, so a new camera
arrives by updating that copy, never from the system.
On Android LLVM's `libomp` is linked in whole, and such a copy dismantles itself when the last thread that called it ends, freeing the locks
of LibRaw's `omp critical`: the phone crashed at launch on its second file. `csrc/openmp.cpp` keeps one sleeping thread among its callers;
never remove it, nor make a LibRaw handle outside `oni_init`.
LibRaw's copy is changed in seven files, each place under an `ONI:` comment (#6365): the loops it runs on one core run on all of them. Lay
them again on a new version; `oni-decode`'s `every_core_gives_the_pixels_one_gave` holds the prints of the untouched one.

- **`scripts/lint`** runs clippy on every target with warnings denied (`[workspace.lints.clippy]`); it is outside `scripts/check`. A lint is
  allowed once at workspace level with its reason, never per site, and no fix may rewrite arithmetic in the render, pipeline, colour or
  measure crates.

## The loop

- **`scripts/touched` tests what changed alone**: measured on a container of 4 cores, an edit of the engine is built and its
  321 tests run in 10 to 20 s, the crates above it compiled in 2 s; an edit of a crate below rebuilds `oni-mobile-ffi` in 2 to 7 s.
  Only a checkout's first build is long, 6 min from nothing: keep its `target/`, never clean it between two steps.
- **The loop stays under a minute, build and checks included.** The dev profile is incremental, the
  workspace at opt-level 1 and every dependency at 3.
- **The engine is its own crate** (`oni-engine`, no toolkit): the window builds on it, so an edit of the window never rebuilds
  the engine (`docs/research/build-speed.md`).
- **The app is the GPUI studio** (`crates/oni-studio`, its binary `oni`, `scripts/studio [folder]`), macOS alone for now: a launch
  handed no folder shows the one opened last, else asks one; its support and caches folders are the app's own unless `ONI_SUPPORT`
  and `ONI_CACHES` name others, which every scripted run sets. Its checks are the flows (`cargo test -p oni-studio --test flows`), scripted runs (`ONI_STUDIO_STEPS`) read back through
  their `state` files and probes; `scripts/studio-latency <folder>` measures a slider's step to its frame at the screen's size.
- **One feature set for every command**: every crate depends on `oni-hack` (cargo-hakari), so `cargo run`,
  `scripts/check` and a one-crate test never rebuild a dependency for another feature set. After any dependency
  change, run `cargo hakari generate && cargo hakari manage-deps`. The studio stays outside it.
- **The app the owner runs is `--profile app`** (release's numbers, incremental, 256 units): an edit
  relinks in seconds. `--release` stays the shipped build. Debug objects are not kept (`split-debuginfo
  = "off"`), so `target/` holds what is linked and nothing older. Never wait on a build: work on the next package while
  one builds.
- **The phone's engine is `--profile phone`**: release optimised across every crate in one unit (`lto = "fat"`), stripped, with the C++
  runtime linked in, so the APK holds one library. It takes minutes to link: the Android build's alone, never the loop's.
- **`wgpu` is built for Metal, DirectX 12 and Vulkan alone**: its GLES backend and that backend's shader writer, which no machine ONI runs on
  uses, weighed 2 MB in the phone's library.
- **One target directory per checkout.** Worktrees sharing a `CARGO_TARGET_DIR` get the same artifact hash
  for workspace crates, so cargo links another worktree's build and calls it fresh. Run the final
  verification in one clean checkout.

## A Mac without the Xcode licence

- **Where the Xcode licence is not accepted**, the `/usr/bin` shims (`cc`, `clang`, `ar`, `git`) refuse to
  run. Point `CC`, `CXX`, `AR` and `CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER` at the binaries in
  `$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/bin` before any `cargo` command.

## The Windows CI

- **It runs on `canvas`, on a pull request into it, and by hand** (owner's call, 2026-12-22): a branch at work, the phone's
  trunk `claude/mobile-editor` included, starts no run at a push, and checks itself with `scripts/touched`.
- **The Windows CI holds 15 minutes a job** (owner's call, 2026-12-01): the dev profile, never `--release`; a run tests
  the packages its diff touches since the branch's last run whose builds all ended, those built on them and those reading
  their files (`scripts/ci-select.py`), a push of docs, tools, scripts or Markdown alone running nothing; nextest shards, each
  restoring the last build and compiling only what changed; a manual run tests everything in the same 15 minutes. The studio,
  macOS alone, is tested on the Mac alone.
