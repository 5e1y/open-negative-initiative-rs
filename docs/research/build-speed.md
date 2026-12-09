# Build speed of the studio

Measured on the M2 Max, warm caches, 2026-12-09, each edit a public item added to a crate's root and reverted after.

## The loop as it stands

The studio depends on oni-engine, toolkit-free, and no longer on oni-app (#5432).

| Edit | dev (`target/debug`) | app profile (`scripts/studio`) |
|---|---|---|
| Nothing | 1.5 s | 1.6 s |
| A studio file | 3.2 s | 2.8 s |
| oni-engine | 5.9 s | 5.0 s |
| An oni-app file | 1.5 s, the studio not rebuilt | 1.6 s, the studio not rebuilt |
| oni-settings, a public item | 8.0 s | 6.8 s |
| The day's commits caught up at once | — | 43 s |

Before the split, with the studio on oni-app:

| Edit | dev | app profile |
|---|---|---|
| A studio file | 3.2 s | 3.9 s |
| An oni-app file | 14.0 s | 17.8 s (oni-app alone 13.5 s) |
| oni-settings, a public item | 10.0 s | 22.7 s (oni-app alone 15.5 s) |
| The night's 25 commits caught up at once | — | 87 s |

| Check after a studio edit | Time |
|---|---|
| `cargo clippy -p oni-studio --all-targets` | 6.3 s |
| `cargo test -p oni-studio --no-run` | 17.4 s |
| `cargo test -p oni-core --test architecture` | 4.9 s |
| `cargo test -p oni-i18n --test catalogue` | 1.6 s |

## Where the time went

- **oni-app was the one long unit.** Any edit at or under it recompiled its 62,000 lines in one rustc, 13.5 to 15.5 s of a deep edit's 18 to 23 s; every other crate takes under 3 s and compiles beside the others.
- **The studio depended on all of oni-app, so on Slint and oni-ui.** It used none of them, yet an edit of the Slint glue rebuilt the studio, and in the app profile an interface edit made the studio wait on oni-ui's compiled interface, about 12 minutes.

## What moved

oni-app re-exports every module it gave up (`pub use oni_engine::render;`), so the Slint app's code did not move.

1. **The engine** (#5431): `render`, `display`, `viewport`, `export`, `heal`, `patches`, `measuring`, `passes`, `thumbnails`, `preferences`, `timing`, `system`, `anonymity` and their closure. The previews' buffer is plain RGBA, made a `slint::Image` in oni-app.
2. **What the studio shared with the Slint app** (#5432): platform words, language, folds, the manual's links, medals, step names, credits, the year's calendar, WRAPPED, stock names, the welcome's screens and films (plain RGBA frames), the contact sheet, tickets, web, the export card's keys and presets, the mask lines and Prepare the Roll's model and measure. Their Slint adapters stay in oni-app.

Slint still appears in the studio's `cargo tree` through oni-hack, the workspace's one feature set, so `cargo run` and the checks never rebuild a dependency for another set; no studio crate names it, and it leaves the tree with oni-ui.

## The loop

- A studio edit is checked by `cargo clippy -p oni-studio --all-targets` and the studio's tests, about 25 s; `scripts/check` and `scripts/lint` wait for the end of a work stream.
- The app profile is built once a work stream ends, not after each step: catching up then costs one build, not one per commit.
