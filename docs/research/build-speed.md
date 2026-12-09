# Build speed of the studio

Measured on the M2 Max, warm caches, 2026-12-09, each edit a real change of code reverted after.

## The loop as it stands

| Edit | dev (`target/debug`) | app profile (`scripts/studio`) |
|---|---|---|
| Nothing | 1.5 s | — |
| A studio file | 3.2 s | 3.9 s |
| oni-params | 3.6 s | — |
| An oni-app file | 14.0 s | 17.8 s (oni-app alone 13.5 s) |
| oni-settings, a public item | 10.0 s | 22.7 s (oni-app alone 15.5 s) |
| The night's 25 commits caught up at once | — | 87 s |

| Check after a studio edit | Time |
|---|---|
| `cargo clippy -p oni-studio --all-targets` | 6.3 s |
| `cargo test -p oni-studio --no-run` | 17.4 s |
| `cargo test -p oni-core --test architecture` | 4.9 s |
| `cargo test -p oni-i18n --test catalogue` | 1.6 s |
| `cargo clippy -p oni-studio -p oni-app --all-targets`, after an oni-app edit | 5.9 s |

The loop is short while caches are warm. The cost lies in one crate and in what it drags.

## Where the time goes

- **oni-app is the one long unit.** Any edit at or under it recompiles its 62,000 lines in one rustc, 13.5 to 15.5 s of a deep edit's 18 to 23 s; every other crate takes under 3 s and compiles beside the others.
- **The studio depends on all of oni-app, so on Slint and oni-ui.** It uses none of them, yet an edit of the Slint glue rebuilds the studio, and in the app profile an interface edit makes the studio wait on oni-ui's compiled interface, about 12 minutes.
- **oni-app's incremental caches weigh 5.6 GB**: eight variants of about 700 MB (lib, its tests, its check and clippy runs, the bin, the window checks).
- **The disk holds 12 GB free; `target` weighs 66 GB** (debug 36, release 11, app 9.4, live 4.9, the Intel build 4.1). Every cache was used within a day: nothing is stale to prune by age. An app or release build near the floor can fail midway.

## What the studio takes from oni-app

It names 81 of oni-app's 123 modules, 48,000 of its 62,000 lines; 31 of them touch Slint, almost all through a few attach points:

- `render/previews.rs`: the previews' pixels held as `slint::SharedPixelBuffer`.
- `platform::publish_keys`, `stocks::row_side` and its `slint::Image`, `language`'s `select_bundled_translation`, `manual::open`: adapters of the Slint window.
- Inside `app/`, logic the studio reuses beside the window's wiring: `help`'s constants, `year`, `export_card`'s contact sheet writer, `roll_tab`, `folds`, `masks`, `menus::step_name`, `settings_sheet::CREDITS`, `prepare`.

Test code is left out of these counts: it reaches `crate::app` freely and would make every module seem tied.

## The plan: a crate without Slint, oni-app re-exporting it

Each step leaves every path valid (`pub use oni_host::render;` in oni-app), so the Slint app's code does not move; each compiles and is committed on its own.

1. **The engine** (`render`, `display`, `viewport`, `export`, `heal`, `patches`, `measuring`, `passes`, `thumbnails`, `preferences`, `timing`, `system`, `anonymity` and their closure: 22 modules, 11,700 lines). The previews' buffer becomes a plain RGBA buffer, made a `slint::Image` in oni-app. `system` carries Windows code: the Windows CI runs on this step.
2. **The archive side** (`library`, `stocks`, `wrapped`, `manual`, `platform`, `language`): their Slint adapters stay in oni-app.
3. **The logic inside `app/` the studio reuses**: moved beside the engine, the Slint wiring left where it is.
4. **oni-studio drops oni-app**: no Slint and no oni-ui in its tree.

What it buys: a Slint or interface edit never rebuilds the studio; the studio links without Slint; an engine edit compiles 12,000 lines beside the other crates rather than 62,000 alone; oni-app's caches shrink with it.

## Until then

- A studio edit is checked by `cargo clippy -p oni-studio --all-targets` and the studio's tests, about 25 s; `scripts/check` and `scripts/lint` wait for the end of a work stream.
- The app profile is built once a work stream ends, not after each step: catching up then costs one build, not one per commit.
