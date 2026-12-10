# Open Negative Initiative: the working repository

This is where [Open Negative Initiative](https://open-negative-initiative.com) is written: a film
negative converter and editor, native on macOS and Windows, in Rust. Every release since 1.4.0 is built
from this code. What you see here is its day-to-day state, work in progress included.

**This repository is for reading, building and changing the code.** Everything else has its own place:

| You want | Go to |
|---|---|
| The app | [Download page](https://open-negative-initiative.com/download), or the [releases repository](https://github.com/5e1y/open-negative-initiative-releases/releases/latest) |
| To learn to use it | [Quick guide](https://open-negative-initiative.com/guide) and [manual](https://open-negative-initiative.com/manual) |
| To report a bug or share an idea | The app's FEEDBACKS key, or [the issues of the releases repository](https://github.com/5e1y/open-negative-initiative-releases/issues) |
| What each version changed | [Changelog](https://open-negative-initiative.com/changelog) |
| How each stage works and why, for photographers | [Feature pages](https://open-negative-initiative.com/features) |
| The exact source of a released version | `OpenNegative-<version>-source.zip`, attached to [that release](https://github.com/5e1y/open-negative-initiative-releases/releases) |

## The stack

| | |
|---|---|
| Language | Rust, edition 2024, on the stable toolchain; a Cargo workspace of 23 crates |
| Render | `wgpu` 30 and WGSL kernels, on Metal (macOS) and DirectX 12 (Windows) |
| Pixels | `rgba32float` between every stage; a decode and its reductions in `rgba16float` |
| RAW decoding | LibRaw 0.23 (master 4ebe3c74), vendored in `crates/oni-libraw/libraw` and built by `build.rs`, every automatic knob pinned in `csrc/pinned.c` |
| Colour | Little CMS (`lcms2`) for ICC profiles |
| Interface | GPUI (Zed's toolkit), macOS for now; the canvas an IOSurface the window samples in place |
| Files | One JSON sidecar beside each photo, the source of truth; a disposable SQLite index |
| Languages | English in the source; French and Spanish in gettext catalogues |

## The workspace

```
scan ─▶ oni-decode ─▶ oni-pipeline ─▶ oni-graph + oni-render ─▶ canvas (oni-studio)
        LibRaw,       a frame's        WGSL stages on wgpu,      or file (oni-export)
        scene-linear  settings         each with a CPU twin
                         ▲
        oni-settings (sidecars) · oni-core (store, undo, roll gestures) · oni-measure (the roll)
```

| Crate | What it holds |
|---|---|
| **The render** | |
| `oni-decode` | RAW decoding through LibRaw, pinned; routes a file onto its branch from its bytes |
| `oni-render` | Every GPU kernel in WGSL, beside the scalar reference that judges it |
| `oni-graph` | The render graph: chains of WGSL stages over `rgba32float`, evaluated by region |
| `oni-pipeline` | A frame's settings to its working-space image, on the render graph |
| `oni-measure` | The measurement behind the automatic keys: the roll's reference, the pipette, Auto White Balance |
| `oni-colour` | Working and export spaces, ICC conversion, proof, paper correction |
| `oni-export` | TIFF and JPEG writers, metadata, resize, size estimate, presets |
| **The model and the files** | |
| `oni-settings` | Every serialised settings type and the sidecar codec with its migrations |
| `oni-core` | The headless editing model: the open frame's store, commands, undo, paste, presets, roll-wide gestures |
| `oni-library` | The archive read off the disk: folders, rolls, projects, ONI Trash, SQLite index |
| **The app** | |
| `oni-engine` | Everything the app does without a toolkit: render thread, export, updates, reports, welcome, Wrapped, migration |
| `oni-params` | Every parameter of the editor declared once: its control, stage, rest and automations |
| `oni-studio` | The app and its `oni` binary on GPUI: window, bar, panel, canvas, gallery, and its design system (`ds.rs`, `theme.rs`) |
| `oni-i18n` | The gettext catalogues the app reads |
| `oni-lab` | The 2.5D lab, where the design system is seen and tuned live |
| **The phone link** | |
| `oni-keys` | The Scanner face's keys, one vocabulary for the editor and the phone |
| `oni-link` | ONI Link, the remote-control protocol over any byte stream |
| `oni-link-ffi` | The phone side of ONI Link for Swift and Kotlin, through UniFFI |
| `oni-link-demo` | A stand-in desktop and phone to try ONI Link from a terminal |
| `oni-localsend` | LocalSend protocol v2: receiver, sender and discovery |
| **The tooling** | |
| `oni-fixtures` | Where the checks find their reference files, and when they skip |
| `oni-hack` | The `cargo-hakari` workspace-hack: one feature set for every command |

The phone app lives in [open-negative-initiative-mobile](https://github.com/5e1y/open-negative-initiative-mobile).

## Build and run

You need:

- **Rust stable**, through [rustup](https://rustup.rs).
- **A C and C++ compiler**, as LibRaw and Little CMS are built from source: the Xcode Command Line Tools
  on macOS, the MSVC build tools on Windows.
- **`bash` and `jq`** for `scripts/`, Git Bash on Windows.
- **`cargo-hakari`**, once you change a dependency: `cargo hakari generate && cargo hakari manage-deps`.

```bash
git clone https://github.com/5e1y/open-negative-initiative-rs.git
cd open-negative-initiative-rs
scripts/studio ~/Pictures/Scans/Roll
```

| Command | What you get |
|---|---|
| `scripts/studio [folder]` | Release's numbers, built incrementally (`--profile app`): an edit relinks in seconds; handed no folder, the one opened last |
| `cargo test -p oni-studio --test flows` | The app's flows, each a scripted run of the real window |
| `scripts/release-build <version>` | The shipped binary, stamped with its version and build number |

`ONI_BACKGROUND=1` launches the app without taking the focus. `ONI_LANGUAGE` sets its language.

On a Mac where the Xcode licence is not accepted, the `/usr/bin` shims refuse to run: point `CC`, `CXX`,
`AR` and `CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER` at the binaries in
`$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/bin`.

## Checks

```bash
scripts/check                # one build, then every test binary at once
scripts/check -p oni-render  # one crate
```

It prints the failures whole, then each check it skipped and why, and exits non-zero on any failure.

The checks that need real files read them from these folders, kept out of the repository, and print a
`SKIPPED` line when one is absent. So do the GPU checks where no adapter is found.

| Variable | Folder |
|---|---|
| `ONI_RAW_DIR` | The reference roll of Nikon NEFs |
| `ONI_LUMIX_DIR` | The Lumix S1R calibration RW2 files |
| `ONI_NIKON_HE_DIR` | Nikon Z 8 samples from raw.pixls.us: one lossless NEF, one in each High Efficiency mode |

GitHub Actions runs Windows only, on every push (`ci.yml`); the macOS checks run locally.
`windows-package.yml`, started by hand, keeps a tester's build and its installer as artifacts for 14 days.

## How the code is written

- **Nothing decides on its own.** The automatic keys run on a click and write only what they show.
- **Floating point end to end.** The render graph accepts no other texture format.
- **LibRaw demosaics, always.** Changing one of its pinned knobs moves every render.
- **Every GPU kernel has a scalar CPU reference** beside it in `oni-render/src/kernel/<name>.rs`, and a
  test comparing them on settings that reach every branch.
- **Every numeric test carries a twin**, a deliberately wrong variant asserted to fail: a check that
  cannot see the bug is worse than none.
- **Measure before theorising**, on real files.
- **Sidecars keep their JSON format and field names**, and every format change carries its migration:
  they are the user's work.
- **Originals are never rewritten.** Sidecars and the index may be, as a roll can be prepared again.
- **Every screen comes from the design system** (`crates/oni-studio/src/ds.rs`, `theme.rs`): a change of look is one edit.
- **Every text the app shows is translated.** Rust writes `tr("…")`, `marked("…")` for a label shown later; `scripts/i18n`
  adds new texts to the catalogues, and a check fails while one lacks a translation.
- **Every change is logged in `docs/tasks.json`** before its commit, which cites it as `(#id)`.
- **Comments are in English**, two lines at most, and say what and why: the why is a goal or a constraint.
- **Nothing private enters this repository**: no address, no machine or account detail.

## Where to read more

- [`CLAUDE.md`](CLAUDE.md): the working notes, for people and agents alike. The hard rules, the
  decisions that look like mistakes and are not, the build, the performance targets and the roadmap.
- [`docs/tasks.json`](docs/tasks.json): every change, by the id its commit cites.
- [`docs/parity/`](docs/parity/README.md): the inventory of every function and hidden rule of the Swift
  app this port started from, each with its status and the test that proves it.
- [`docs/ui-spec.md`](docs/ui-spec.md): every Swift interface item and the construct of the first Rust interface, history.
- [`docs/research/`](docs/research/README.md): the research behind the decoder, the Frontier look and the
  performance work, in French.

The Swift app stops at 1.3.1 and is the reference these notes cite. Its source is attached to its
releases, up to [v1.3.1](https://github.com/5e1y/open-negative-initiative-releases/releases/tag/v1.3.1).

## Releases and keys

Publishing is the owner's step, and the builds, notes and update feeds live in the
[releases repository](https://github.com/5e1y/open-negative-initiative-releases). The version number is
the workspace's, in `Cargo.toml`; the build number the feeds compare is 10000 plus the commit count.

Two `PUBLIC_KEY` constants sit in the source, and both are public halves: the one in
`oni-engine/src/updates.rs` verifies an update's EdDSA signature, the one in `oni-engine/src/report.rs` encrypts
the log a report attaches. Their private halves are kept outside this repository, and
`scripts/windows-appcast` reads the signing key from the keychain. A build of your own keeps its updates
and reports on the project's feeds and website until you change those constants and addresses.

## Licence

GPL-3.0-or-later, see [`LICENSE`](LICENSE). Under their own licences, each kept beside its copy: LibRaw
(LGPL-2.1 or CDDL-1.0, `crates/oni-libraw/libraw`), GPUI (Apache-2.0, `vendor/gpui-pre-apple`), wgpu-core (MIT or
Apache-2.0, `vendor/wgpu-core`), notify (CC0-1.0, `vendor/notify`), and the Zalando Sans, Inter and Enriqueta fonts
(OFL, `assets/fonts`).

The virtual films and the papers are written from each film's and paper's data sheet as its maker publishes it (one
file a stock or a paper in `crates/oni-settings/stocks`, `SOURCES.txt` there), developed and printed after the model of
[spektrafilm](https://github.com/andreavolpato/spektrafilm) by Andrea Volpato, on the spectra of Wenzel Jakob and
Johannes Hanika's spectral upsampling from [vkdt](https://github.com/hanatos/vkdt) (BSD-2-Clause,
`SPECTRA_LICENCE.txt` in `crates/oni-pipeline/resources/film`, shipped unchanged). What ONI keeps from
spektrafilm is listed in `CHANGELOG.txt` there; the few numbers derived from its profiles stay CC BY-SA 4.0.
