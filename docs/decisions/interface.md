# The studio's interface

Read before touching a screen of `oni-studio`: its bar, its faces and greys, Wrapped, the welcome. The rules every screen keeps are in `CLAUDE.md`.

## The bar the studio is held to

The Rust rewrite of Open Negative Initiative (ONI), the film negative converter and editor, native on
macOS and Windows. The Swift app (`5e1y/open-negative-initiative`) is dead (owner's call, 2026-11-12): no
rule, constant, flow or behaviour is kept because Swift had it, and no check compares with it. The
conversion is ONI's own; flows, UX and UI answer to the benches (`docs/ux-bench.md`, `docs/ui-bench.md`).
The Slint app (`oni-app`, `oni-ui`, removed 2026-12-10, last at `da9b9d90`, shipped as 2.0.5) is the bar the GPUI studio's
port must reach (owner's call, 2026-12-11), in UX and UI alone: the studio, ONI's one app, is that app translated to GPUI
on its own improved architecture and back end, and every feature, look, animation, interaction and flow it had that the
studio lost comes back, within a margin (a rounding or a spacing need not match to the point); it departs from Slint only where the owner
says so or a bench shows a better way. Once the owner judges the port finished, Slint is deprecated again and binds nothing. The 2.0.5 build (`~/Documents/ONI-builds/2.0.5`) still runs its benches
(`ONI_BENCH=screens`, `captures` with `ONI_SCRIPT`) for reference captures, with `ONI_SUPPORT`, `ONI_CACHES` and `HOME` isolated. What must not move is the rendered image, within a small margin.
Everything may change, the sidecar format included, as long as an update migrates what a person already
has on its own, so no one loses an edit.

## Looks and screens

- **ONI's faces are ONI Sans and Zalando Sans Expanded Black**: ONI Sans, Zalando Sans's normal width at 400 to 700 with tabular
  figures and the eight signs it lacks drawn from Inter (`scripts/oni-fonts.py`, renamed as the OFL requires of a modified face), sets
  every word read (`Type.family`); Expanded Black sets titles and headings (`Type.display`). A borrowed sign carries its vertical
  metrics, or a sanitiser refuses the whole weight.
- **The canvas is one very dark grey** (owner's call, 2026-11-30): canvas, gallery and the histogram's glass #0d0d0d (`DS.palette-canvas`,
  the one token), panel #1a1a1a, keycap #252525, tile #0c0c0c; on so dark a ground cast shadows vanish, so lit edges carry the relief
  (`Depth`: ambient 0.18, raise-light 0.06, raise-edge 0.08, well-lip 0.16).
- **WRAPPED 26 is a season's key** (owner's calls, 2026-11-27 and 28): through December and the January after it, the gallery's bar
  holds, just right of Edit, a keycap in the bar's own ink that opens the year on film, never in the editor; it counts in the bar's
  widths and folds like any key, so the bar never passes the window's edge.
- **The welcome hands the GPU nothing** (owner's call, 2026-12-02; `app/help/welcome`): its four gifts of foil are takes of a stage
  marched as signed distances in WGSL, one function of the cue (`stage::direction::frame`), filmed once by `scripts/welcome-assets`
  and never drawn by the app, as an older Radeon's driver hung on that compute and froze its whole Mac: the stage's GPU half lives
  with the takes' maker (`examples/welcome_stage`), the app keeping its direction alone, so it can build none. Wrapped, a gift is its
  take's first frame, a still; opened, its take plays once, 50 frames a second, and ends on black, as tall as the window and twice as
  wide, its sides fallen to black (`direction::TAKE_SHAPE`); it runs on behind another screen, so a gift come back to is where it
  would be. The takes and the demos' films, takes of the app's own renderer, are WebP decoded on up to three threads aimed where the
  film will be, never holding the interface; a check holds the clock and reads the very frame due (`Reel::held`).
- **Every opening of the welcome begins on its overture** (owner's call, 2026-11-27), its menu's included: ONI 1.6 in 1.6's face
  (`ONI 1.6 Mark`, loaded nowhere else) on 1.6's ground #282828, a constant of the scene and never a live token, turns into ONI 2.0 on
  the welcome's black, then glides off the first gift.
- **Any screen, flow or interaction may be rethought whole** when the benches show a better way. Today drag
  adjusts parameters and the image, and lists scroll by wheel or trackpad (`mouse-drag-pan-enabled:
  false`). That is the current state, not a rule. Only the conversion's result is untouchable.
