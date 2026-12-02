# Open Negative Initiative in Rust — working notes

The Rust rewrite of Open Negative Initiative (ONI), the film negative converter and editor, native on
macOS and Windows. The Swift app (`5e1y/open-negative-initiative`) is dead (owner's call, 2026-11-12): no
rule, constant, flow or behaviour is kept because Swift had it, and no check compares with it. The
conversion is ONI's own; flows, UX and UI answer to the benches (`docs/ux-bench.md`, `docs/ui-bench.md`).
Everything may change, the sidecar format included, as long as an update migrates what a person already
has on its own, so no one loses an edit.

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
5. **Every change is logged in `docs/tasks.json`** before its commit, cited as `(#id)`.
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

## Checks

- **Every GPU kernel has a scalar CPU reference** beside it in `oni-render/src/kernel/<name>.rs`, and a test comparing
  them on settings that reach every branch.
- **A check that cannot see the bug is worse than none**: every numeric test carries a twin, a
  deliberately wrong variant asserted to fail.
- **Measure before theorising**, on real files: roll #8 (Nikon NEF) is the reference roll, the Lumix
  RW2 calibration files the second. `ONI_RAW_DIR` points the tests at a folder of RAWs.

## Decisions that look like mistakes and are not

- **LibRaw replaces Apple's `CIRAWFilter`**, in its own colours on every camera and both systems: no
  per-camera matrix (owner's call, 2026-11-02). A frame edited under the former Mac matrices keeps its look
  through its gains (`migrate::matrices`, sidecar format 20) until its roll is measured again. Linear TIFF
  and DNG renders must not move.
- **The balance is 5000 K / tint 0** (Planckian), derived from the camera's own matrix
  and adapted to D65 by Bradford; never the as-shot one or `pre_mul`. LibRaw's highlight mode 1 keeps
  every channel under the 16-bit ceiling. The exposure is 2^BaselineExposure, 0.48 stop when absent.
- **Auto White Balance is learned** (owner's call, 2026-11-29): FFCC (Barron and Tsai 2017) reads the print's light on the frame's
  witnesses, pixels within five to one of grey or near a lamp's or a sky's light on the Planckian locus (a billiard's felt is neither), its
  49 KB model fitted on Cube++ (CC BY 4.0, credited in About); the key walks Temperature and Tint to where it reads nearest grey, a step
  halved until the frame reads there, every step on the witnesses the frame shows unfiltered (`oni_measure::ffcc`, `key::filters`). It is
  read once a photo, ahead (the open photo, its neighbours, the gallery's selection), kept in its sidecar under the fingerprint of what the
  walk renders (`key::balance_inputs`), read again only when that moves (a base picked, a roll redone), never for a Lighting move or a
  paper: it reads the photo before Lighting and its paper, as Auto White Point does, and neither reads the other (owner's call, 2026-11-29).
  The segments' choices derive from it unread: Original lays none, the filters at rest and the photo as its decode holds it (owner's call,
  2026-11-29); Neutral lays it whole, Soft half, Warm and Cold Neutral with Temperature moved `balance::WARMTH` (0.5 EV) either way. A photo
  never balanced opens on Settings' choice, Auto Soft by default (owner's call, 2026-12-02; the Colour block's Change default balance key
  opens Settings there), its Reset back on it; a photo's own choice, Original included, a slide, a
  monochrome photo and a hand's balance keep theirs (`balance::opened`). The segments show the choice the photo keeps (`balanceMode`), none
  once a hand moves Temperature, Tint or a filter; a press and a Reset lay a choice alike, on the reading kept for the photo as it rests
  (`balance::rest_read`). Auto White Point is read the same way as a photo opens (`autoWhite`) and laid only by a rest, a Reset, a block's
  reset or a Prepare, while Settings keeps it on, as it does at first; a digital photo takes none, its white its sensor's saturation, so no
  film or exposure laid later clips a light a reading placed, and Lighting shows it no Auto key (owner's call, 2026-12-02, `auto::whitens`).
  A photo keeps both as its own values when Settings change. A double click centres White point, Temperature and Tint whatever the modes laid
  (`Field::base_under`).
- **`wgpu` with WGSL** runs on Metal (macOS) and DirectX 12 (Windows). Kernels read with
  `textureLoad` or storage buffers and interpolate themselves: `rgba32float` filtering is optional.
- **A digital photo is shot on a virtual film** (owner's call, 2026-11-21): no Digital pipeline of its own. Its scene, in the light its
  decode balanced (5000 K on a RAW), reaches layers balanced for the stock's own light (Portra 800: D55, Vision3 500T: tungsten), so a
  tungsten film turns a daylight scene blue as a real one does and the Source tab's Filtration takes the cast away (owner's call,
  2026-11-26). It is exposed through Otsu 2018's spectra of real objects (`irradiance_xy_otsu2018.npy`; slides and black and white films
  keep spektrafilm's table) and developed on its `curves`, its layers inhibiting one another through `couplers` (a negative term strengthens
  a layer), both fitted on a reference the owner chose for 16 films and the family's mean for the 30 others
  (`scripts/stocks-from-family.py`), the sheet staying the source of the sensitivities and the D-min (owner's call, 2026-11-27), over its
  bare film's Status M D-min (`film::status`): its negative is those densities, each channel its own layer, written less the veil its
  reading adds, no dye spectrum, lamp, sensor or matrix between (model S, owner's call, 2026-11-26). Its `curves` keep only its tone's
  variation on its family's mean, laid on the screen's code, the curve as fitted kept as `tone`: the Tone block's paper is the one tone
  curve, and a film equal to the mean develops the neutral film's (`scripts/tone-variations.py`, owner's call, 2026-12-01). That
  negative is read by the negative pipeline unchanged, its reference derived on it: each channel's black on the bare film, no light, and its
  white on the sensor's saturation, the decode's 5000 K neutral at the white level, `2^0.48`; a neutral exposes the film's three layers at
  the same log exposure and the scene's chromaticity is read as it is, no layer offset and no gamut compressed (owner's call, 2026-11-26):
  each channel's two points are its black on the bare film and its white where a neutral at the sensor's saturation reads, nothing measured
  on the photos. A paper is a print laid over it, never its reader. The film of no character is the neutral one. spektrafilm's full chain,
  on its own profiles, stays a benchmark outside the app (`examples/film_compare.rs`, `docs/research/colour-diagnosis`).
- **A digital photo's virtual negative is a scan made once** (owner's call, 2026-11-26): its scene shot on its film (shooting
  exposure, halation, bloom, curves, grain) is rendered on the scan's grid before any crop or turn (`Pipeline::scan`) and kept in
  `rgba16float` as a decode is, at the editor's resolution, at full definition only once the view reads past it (100 %, export),
  made in 4 MP bands (`Graph::materialise_half`); the frame is read off it as a scanned negative's (`Pipeline::on_scan`),
  Lighting included. A film's setting under a hand renders on the preview's scan, sharp once the hand rests. The halation is red
  alone (`HALATION_COLOUR`): the red layer, the deepest, takes the light the base sends back.
- **A new digital photo is shot on the neutral film** (owner's calls, 2026-11-24 and 30): a film of no character, first in the list
  (`stocks/generic-neutral.json`, `VirtualStock::NEUTRAL`), its scan the decode as it is, its white on the sensor's saturation, so a paper's
  curve alone lies over it. Each layer's density above its clear bare film is its `range` times the sRGB code of its own working-space
  channel's light over the saturation (`neutral_negative`): no spectrum, no coupler, pure dyes, the scene's own light (`balance: scene`), no
  light exactly on the bare film; its scan is written less the pedestal its reading adds (0.2 % of light at mid-tone otherwise), so the
  window's share is that code and the pure inversion gives the light back. Its range, 1.0, is a real colour negative's window (Portra 800's
  green spans 0.99), so the gains and filters, laid in density, move it as they move a scan. It rests on halation 0.31 on 200 µm, the middle
  notch, a new photo taking all its rests. Digital (`stocks/generic-digital.json`), listed right after it, is the same film with no effect
  at rest: a lab's TIFF or JPEG on it, on no paper, exports as its file holds it (0.28 of a level at worst). Portra 800 stays what a photo
  storing no film, or a key no file defines, reads.
- **A digital photo is read on the working primaries, and a file the RAW engine does not read lays its white on a RAW's** (owner's call,
  2026-11-29): `Reading::of` converts a digital photo's primaries whatever `primaries_converted` holds, which stays a scan's;
  `film::exposure` adds the saturation's 0.48 stop to the film's exposure of a digital photo decoded from no mosaic, so a JPEG's white lands
  on every film's white as a RAW's.
- **The grain lies on the developed film** (owner's call, 2026-11-24): a digital photo's alone, uniform in the film's density after its
  curve (`grain`), so the inversion weakens it toward the white and strengthens it in the shadows as on film; each layer has its own grains,
  a colour negative's channel its own layer's, carrying 0.739 of its film's grain Amount (the Amount is the grain a scan shows, which a
  scanner's channels averaged over three layers: `grain::READ_ALONE`). Halation has no threshold and a long tail (owner's calls, 2026-11-25
  and 27): each layer's whole exposure, spread as exp(−r / λ) over the width its film's file gives (`HALATION_TAIL`, three Gaussians on the
  film's plate), a dose of it laid before the film's curve, red alone, so a bright frame takes a light pink veil and its lights a wide glow;
  the dose is `halation::DOSE_PER_AMOUNT` (0.05 / 0.31) of the amount the files and the slider hold; each film's file gives its rests
  (halation, Bloom from its MTF, grain amount and size), the sliders free on top. A scan takes none.
- **A digital photo's film effects are notched** (owner's call, 2026-11-27): grain, halation, bloom and the shooting exposure step through
  named levels (`oni_settings::effect_levels`), each film's rests among them, ticked on the rail; a key, an arrow or the value editor moves
  one notch, the knob standing on it in the same turn, no spring; under a drag the knob rests on each notch it crosses, the readout with
  it; a number typed lands on the nearest. At rest the render thread makes the preview scans one notch either side of each of the six
  fields, the one the hand moved last first, while no job waits (`render::ahead`, twelve kept, about 255 MB on a 47 Mpx photo), so the
  notch beside lands in the next frame. Format 82 lays an older photo's values on their nearest levels, the person's own stock files
  read first.
- **Every film stock and paper is its maker's data sheet** (owner's call, 2026-11-22): `scripts/datasheet-profiles.py` writes each profile
  from the official sheet's curves into its stock's file; no spektrafilm profile ships. A colour negative's bake is its fitted curves and
  couplers over its sheet's sensitivities and D-min, the sheet's printed curves kept in its profile; a paper's profile is its sheet's Status
  A curves, D-min included, and its dyes' Status A crosstalk, the source of the look `scripts/paper-looks.py` bakes into its file.
- **Every film stock and paper is one file** (owner's call, 2026-11-23): `crates/oni-settings/stocks/<key>.json` holds its identity,
  canister, dyes, virtual film, reference and profile (a paper's profile and its baked look), built into the binary; the person's own
  in the support folder's `Stocks` add stocks or stand in for one by key, watched while the app runs (`stocks/README.md`). The code
  names no stock but the defaults (the neutral film, Portra 800, the generic C-41 set)
  and, in a migration, the papers that left (`migrate::papers_redone`); a key no file defines is kept as stored and renders on the
  default until its file is back, a paper's on no paper.
- **A digital photo is shot on no reversal film** (owner's call, 2026-12-01): Velvia 50, Velvia 100, Provia 100F and Ektachrome E100
  ship their identity alone, which a slide roll still names; their whole files lie in `crates/oni-settings/stocks/reversal/`, out of the
  build, kept for the work going on, and one copied into the support folder's `Stocks` shoots a digital photo again. A digital photo
  stored on one while no file defines it keeps its key, shown missing (`migrate::reversal_unshipped`, format 94).
- **A black and white virtual film is the colour negative's kernel on one layer**: its sensitivity on the three channels, no
  coupler, its silver neutral in one scanned band; its photo is then read as a monochrome roll's (`PipelineSettings::is_monochrome`).
- **The Frontier is a paper** (owner's calls, 2026-11-22 to 29): the Fujifilm Frontier SP-3000 prints in the paper list, its look baked from
  its measured table (`frontier.cube`): its greys on Crystal Archive DP II's tone curve, a tenth softer at the grey, between its own black
  and white, its hues turned back by the constant −7° its table measures, a 3 × 3 folded into its primaries that keeps every grey, and a
  crosstalk fitted on the 1,440 nodes its measurements constrain, nothing extrapolated past them
  (`docs/research/frontier/frontier-paper.md`); its middle tones lifted as every paper's. A photo of ONI 1.6 migrates onto the 2.0 chain,
  its Lighting as the chain reads it, and prints on its face's 1.6 paper (owner's call, 2026-12-01): ONI 1.6 for Pro, ONI 1.6 Scanner and
  ONI 1.6 Frontier for the Scanner face's machines, Tone papers baked by `scripts/oni-16-papers.py` on pairs of 1.6.0's renders and ONI
  Flat's; the Scanner keys lie in the gains (`migrate::sixteen`), the Frontier's rest D+0.5 M+2 Y−2 in its paper.
- **A paper is its curves** (owner's calls, 2026-11-23 to 29): a paper is a look at the chain's end, three curves from the window's share to
  each layer's dye amount, the dyes' crosstalk, the light, then its ends, every number baked in its file by `scripts/paper-looks.py` and
  nothing solved in the app. Each layer develops its dye on its own curve (contrast, shape, the layers' drift, D-min and Dmax), each channel
  reads the dyes through a broad-band crosstalk: the 3 × 3 that best stands for the print through its sheet's dye spectra under a D50
  viewing light, read by the 1931 observer, its curves unmixed through it so a grey keeps the sheet's Status A densities; each density
  absorbs its own Rec. 2020 channel alone. The broad band prints as fitted, its strength fixed (`scripts/paper-looks.py` reads the dye
  spectra in the emulsion dataset; no spectrum ships). Every data sheet and the Frontier lift their middle tones as ONI Default does
  (owner's call, 2026-11-29): the bake reads their curves at a share whose odds a gain raises, black and white held, the gain solved so a
  scene grey prints where Exposure at +1.5 stops lays it on the pure inversion (0.432 of light), 0.88 to 1.33 stops, kept as the look's
  `lift`; their colour, crosstalk and ends stay their own.
- **ONI's tones are papers** (owner's call, 2026-11-29): ONI Default, the owner's curve, its middle tones where Exposure at +1.5 stops lays
  them; ONI Shadows deeper under the grey, ONI Highlights brighter over it; written by `scripts/oni-papers.py`, no dye and no crosstalk,
  each density the one whose light is the sRGB code of the curve. ONI Flat, first in the menu, is no paper: the pure inversion. The block
  that lays them is named Tone.
- **The render is the pure inversion, a paper a choice laid over it** (owner's call, 2026-11-24): a negative already holds the log of the
  light, so each channel's density, read between Prepare's black on the bare film and its white on the roll's lights, is shown as it is, as
  a black and white negative's: the window's share the sRGB code of its light in the working space, no curve, and no bound but the output
  clip's, a share past either end carried on along that code (`kernel::inversion`). `print_paper` absent is ONI Flat, the pure inversion;
  every new photo, every Prepare and a Reset take ONI Default (`PaperStock::ONI_DEFAULT`), a slide ONI Flat, and a photo stored on no paper
  stays on ONI Flat to the bit. A photo of an earlier format keeps a paper only where it chose one, from format 73, and that paper still
  ships (`migrate::papers_redone`, format 84).
- **A data sheet's paper lays Prepare's window on its useful range** (owner's calls, 2026-11-22 to 24): no ONI print and no enlarger switch;
  the bare film exposes the paper's black end (0.9 Dmax on its neutral) and the window's white
  its white end (D-min + 0.04, ISO 6846), whatever the frame: no grey placed, no time solved. Each layer's offset, the paper's own
  filtration, is baked once by least squares so equal shares print neutral along the whole range (`scripts/paper-looks.py`). The picked
  black never lifts and lies on pure black, the window's white on pure white (its lifts on its marks lay the paper's own); Lighting but
  Exposure moves the whites freely.
- **A graded black and white paper's grades share grade 2's window** (user's call, 2026-12-02, awaiting the owner's word): Ilford
  Multigrade FB Classic's seven grades, 00 to 5, are papers offered on a black and white photo alone, after ONI's tones and before the
  colour papers (`PipelineSettings::offers`); a paste, a preset, a roll's copy or a mode or film turning the photo to colour never leaves
  one on it, which keeps its own paper or takes its mode's rest. Grade 2 lays the window on its useful range and lifts its middle tones as
  every sheet does; every other grade takes grade 2's span of log exposure and its lift, its own exposure moved so a scene grey prints
  there too (`scripts/silver-papers.py`), so the grades part as their curves do (slope at grey 0.80 to 2.14): each grade's own useful
  range, the rule above, would stretch every one to the window and lay 00 harder than 2. One curve on the three channels, no dye; no
  Grade slider and nothing between the sheet's grades.
- **The print is finished past its paper or its inversion** (owner's calls, 2026-11-29): its Oklab chroma past 0.10 eased toward a ceiling,
  lightness and hue kept (`kernel::finish`, Colour compression, 0 to 2.5, none on a black and white photo, its value kept:
  `paper::finish`), then the output clip, and past it Black lift and White lift
  (`output_clip::Ends`, `paper::ends`, in the paper's tints): a black the points crushed is lifted whole and a burnt white lowered whole, no
  detail coming back. A paper's file bakes its compression's rest (where its print keeps as much of a ring of vivid hues' chroma as its
  spectral print or its table does) and its own black and white, which the lifts' tracks mark; at rest the lifts lie at none on every paper
  and the three sliders act with or without one. Print lift is gone into the lifts (format 89).
- **The Zone System outlines the print's zones** (user's call, awaiting the owner's word): a zone is round(L* / 10) of the
  finished, proofed print, X paper white, measured in 32 cells of the histogram's picture (`oni_render::ZoneCells`) and carried with
  the render it was measured on (`Done::zones`), on colour and black and white photos alike; off at first, its switch kept
  (`zoneSystem`), and hidden under a tool, Prepare, export or several photos (`Ctl::zones_asked`).
- **Secret Sauce bends the shares into a dome and lays the print lower** (owner's calls, 2026-11-29): Lighting's slider from −50 to +50
  (`print.shoulder`), each window share moved |g|/50 of the way to a bend x + x³((1 − x) S(x) + W − 1), between the windows and the paper or
  the pure inversion (`kernel::shoulder`): right of rest the lights rise in a dome to a white laid down to 0.77, flat there, and the print's
  light is laid a quarter lower at +50 past the output clip as White lift lays it (`Shoulder::lowering`), so at +50 it prints as the owner's
  reference did with White lift at 25 %, on any paper; left of it the mids darken and the top steepens onto the white held. A measure
  takes none.
- **Lighting acts on the negative in every pipe** (owner's calls, 2026-11-22 to 30): each slider moves the layers' log exposure and the film
  is developed again (`negative`); the inversion shows it, or the paper prints it. A negative, colour or black and white, scanned or a
  digital photo's scan, and a slide read from its densest, is read on its window's share as its odds (`negative::development`): no film's
  curve, so a stock chosen moves no pixel; Exposure gains the odds, Contrast turns them about the grey, the filters and colour tools move
  them, a stop the odds the pure inversion's code of twice and half a scene grey lays (`share_odds`); each channel takes a move's odds on
  its own odds, the moves reading a pixel within 5 % of the window's ends (`SHARE_FOOT`), where the odds would stretch a scan's grain
  without bound. The moves turn about the share the frame's paper prints a scene grey at, read once on its baked curves
  (`paper::printed_grey`: 0.300 on ONI Default, 0.32 to 0.33 on every sheet), the same on the three channels; on ONI Flat about the sRGB
  code of 0.184. Contrast runs from −200 % to +200 %, its slope at that grey 4^contrast on two arcs of odds, each channel's own contrast
  kept at ±50 % (`tone::CONTRAST_RANGE`); Highlights and Shadows turn about no grey, each pass weighing t 3.6 p² (1 − p) and t 3.6 p (1 −
  p)² over the window from black to white, monotone, their ends held (`stage47::ZONE_REACH`).
- **Lighting holds the photo's own black and white** (owner's calls, 2026-11-24 and 29): a photo's Black point and White point lay its
  window first (`Negative::pointed`), each channel's tone share read between them before any move; Exposure, Contrast, Highlights and
  Shadows then hold those ends, so no tone passes the photo's white. Exposure gains every tone share's odds `u / (1 − u)` by what the film's
  own stop lays on the grey's, the same on the three channels, any travel monotone; the automatic White point reads the frame's lights
  before every Lighting move.
- **A slide is read on a negative's chain, never projected** (owner's call, 2026-12-01): a scanned slide is read without inversion, each
  channel between its black, the densest its scan still resolves, and its white on the backlight at rest gains (no white is picked); the
  window's share is the sRGB code of its light, then the negatives' Lighting, read from the densest with its ends held, Tone, the finish and
  the output. Prepare lays a slide roll's black on the 2 % quantile of its slides' summed reading, the least dense of the three channels on
  all three (`SlideRoll::black`). A slide reads its ceiling as a negative does, a mosaic's 3.5 at rest. A new, prepared or reset slide rests
  on ONI Flat, every paper offered. A channel at or under the sensor's noise reads as the densest film, black.
- **Prepare the Roll is one step on screen, the window** (owner's calls, 2026-11-29 and 2026-12-01): no base step for any film, a slide's
  white included; the film step lives in the gallery's column on the roll the selection brings, a roll never prepared alone: the film
  type's tabs first, then stock, digitised with and flat-field, one PREPARE ROLL key across the column's foot, the bar holding no Prepare
  key. It goes on to the window, or writes a digital roll at once, no photo decoded nor read, each photo's automatic modes read as it opens;
  Back returns to the gallery, its choices kept; while a roll is prepared, the library column answers the roll. A photo of a roll never
  prepared opens nothing: from the gallery a notice says to prepare the roll first, from the editor it returns to the gallery, the photo
  selected, its column on the film step.
- **A roll's film base is picked in the editor or skipped** (owner's call, 2026-11-29): a negative roll prepared waits on its bare film,
  PICK FILM BASE armed by its keycap, the line above the loupe saying what to do; Skip beside it lets the roll go on with the blacks its
  frames read, written on every frame so no photo asks again, the pick still offered in its block. Armed, the canvas shows the whole
  scan, where bare film lies past the crop, and the crop again on every way out (`Ctl::base_picking`).
- **The sidecar format is ONI's to change** (`oni-frame`, plain `serde_json` of `oni_settings::document`): every older file migrates on its
  own (`oni_settings::migrate`, the launch's sweep or its first read), never lost; an older build opens it read-only.
- **A dust stroke is kept on the scan, not on the frame** (sidecar format 21): the corrections are laid before the crop,
  turns and angle, so no framing moves them.
- **A scratch is measured, never filled** (Scratches, sidecar format 95): a long scratch lets light through, read as a share of the silver
  it took, fitted along its path with its place and width, and taken away, so the film's own detail and grain stay
  (`oni_measure::scratch`). It is fitted only where the film holds over 0.1 of silver in natural log light: on bare film the share divides
  by almost nothing and the smoothing carries that error into the picture. A click follows it (`scratch::trace`) and changes nothing until
  Repair: a line strong all along and shown on 30 % of the film goes to both ends, any other as far as it shows, its ends trimmed of what
  wanders as the grain does and never the search itself, which would lose a drifting scratch, and its repair fades out there. The line is
  searched once, as faint as any, and Sensitivity (50 % at rest, kept) only tells whether it shows. The tool shows the whole scan, its crop
  removed from the render alone: a picture keeps the framing it was rendered under (`Placed::geometry`), which a click and the lines read.
  A roll with no film base takes a clear film picked in the tool (`clear_film`, each photo's own decode light), which no render, balance or
  patch key reads; a film base wins over it. The photo keeps a scratch's path and the base it was measured on at its Repair;
  one repair is made whole, then cut into parts laid as patches with no
  feather, which would fade them at the scan's edge, under the dust (`PipelineSettings::repairs`, what every reader of patches walks).
- **A dust patch lies on the decoded scan**, before the capture's exposure and the flat-field, and its file names the
  file's reading and the scratches repaired under it (`PatchKey::under`): a gain slider never drops or re-heals a patch, which
  takes the gain of where it lies; a scratch's part is named after those repaired before it, and measured over their repair.
- **The editor reads a RAW at LibRaw's half size** (owner's call, 2026-10-22): 3 to 5 times faster to open, no
  difference on screen; the whole decode is a Settings choice, and Details, De-dust and every export read it.
- **A photo is decoded on its selection**: a plain press leaving one photo selected decodes it into the disk cache behind the hand's work;
  an open photo's neighbours are decoded ahead, two either side (the next first), the photo after and the photo before kept on the GPU
  (`IN_MEMORY`), the farther two in the disk cache; an opening whose decode another thread runs waits for it and reads it back
  (`cache::Flight`), never LibRaw twice. The full resolution is built only once it serves (owner's call, 2026-11-29): De-dust, Details'
  loupe, the whole decode Settings asks, a view showing more pixels than the preview holds, and at fit past the preview only after the
  neighbours.
- **No empty frame between two photos** (owner's calls, 2026-11-29 and 30): an opening stands on its RAW's own embedded JPEG, framed as the
  photo is (`geometry::scan_from`), read ahead for the neighbours, then ONI's render dissolves over it (`Motion.dissolve-in`, 240 ms, none
  under Reduce Motion); until its first picture comes the canvas keeps the photo left, never a thumbnail between, and a file carrying no
  JPEG goes from the photo left to its render. From the gallery or zoomed, an opening lays its thumbnail as the flight lands.
- **femtovg is vendored** (`vendor/femtovg`, 0.27.0, `[patch.crates-io]`) to keep its wgpu pipelines across
  flushes: upstream drops them and an interface frame cost 8.7 ms instead of 1.9 ms; a frame is submitted every 16 passes, as
  Metal holds about 2.6 MB of driver memory per pass until its command buffer completes (590 MB on a first frame). Slint's femtovg renderer is
  vendored too (`vendor/i-slint-renderer-femtovg`, 1.18.1) for no vsync wait on present and three drawables
  (`ONI:` comments in `wgpu.rs`): the display link still paces the draws; with two, the interface waited on drawables.
- **wgpu-hal is vendored** (`vendor/wgpu-hal`, 30.0.1, `[patch.crates-io]`) for upstream's fix, in no release yet: a window's first
  frame owes nothing to AppKit's occlusion state. Without it Slint holds a window at alpha 0 until a frame wgpu refuses until that
  state says visible: where it never does, nothing shows and nothing is logged. The copy goes at the release that carries the fix.
- **wgpu-core is vendored** (`vendor/wgpu-core`, 30.0.1, `[patch.crates-io]`) for upstream's fix gfx-rs/wgpu#9958, on trunk for wgpu 31 and
  in no wgpu 30 release (`ONI:` comment in `src/device/resource.rs`): a poll's wait that ran out while another thread emptied the queue
  panicked on an assert, killing the render thread when the canvas waited on the GPU in slices as others submitted. The copy goes with wgpu
  31.
- **femtovg redraws the whole window at every frame**: the columns and the bar carry `cache-rendering-hint`, or a
  pan redraws every row of the tree. A gesture renders the view lighter, sharp once the hand rests (`SETTLE`).
- **The version's picture stays 3.4 s at every launch a person makes** (owner's call, 2026-11-27): a launch is the picture's showing, so
  the starter gives way once the kernels are compiled and `starter::HELD` has passed, longer only after an update while the kernels
  compile (6 to 8 s on an M2 Max); meanwhile it prepares, off the interface thread, the default film and the photo opened last, decoded,
  laid and scanned (`launch_ahead`), none of it holding the starter. A bench holds no picture and the window checks launch no starter.

## Build

`scripts/check` runs every check: one build (8 min from nothing, seconds when incremental), then every test binary at
once, the longest on the last run first: about 10 minutes on the M2 Max, nearly all of them the window checks, every
other binary under 30 s but roll #8's when `ONI_RAW_DIR` names it (up to 6 minutes). It runs at the end of a work
stream, at a milestone or before a release (owner's call, 2026-11-25); in between, the app is built and the owner tests
it live. `--release` is the shipped build and the
benches' only. LibRaw is vendored in `crates/oni-libraw/libraw` (master 4ebe3c74, 0.23's snapshot) and built by `build.rs`, so a new camera
arrives by updating that copy, never from the system.

- **`scripts/lint`** runs clippy on every target with warnings denied (`[workspace.lints.clippy]`); it is outside `scripts/check`. A lint is
  allowed once at workspace level with its reason, never per site, and no fix may rewrite arithmetic in the render, pipeline, colour or
  measure crates.
- **The loop stays under a minute, build and checks included.** The dev profile is incremental, the
  workspace at opt-level 1 and every dependency at 3. The Slint interface is its own crate (`oni-ui`),
  so a Rust change never rebuilds it.
- **One feature set for every command**: every crate depends on `oni-hack` (cargo-hakari), so `cargo run`,
  `scripts/check` and a one-crate test never rebuild Slint for another feature set. After any dependency
  change, run `cargo hakari generate && cargo hakari manage-deps`. The phone-link crates stay outside it.
- **Dev and test builds read the interface at run time** (Slint's live preview, set by `oni-ui/build.rs` for
  the `debug` profile): `oni-ui` is a thin layer compiled in seconds, a `.slint` edit reaches a window
  check in about 15 s; each window check compiles the interface again, 3 s. Its `@tr` texts stay English, so a French
  look is judged on the app profile. `--profile app` and `--release` compile the interface (about 12 min).
- **An interface edit needs no build in `scripts/live`**: the app reads the `.slint` files at launch and
  reloads them on each save (Slint's live preview), in `target/live`.
- **The design system is seen in the 2.5D lab** (`scripts/ds-lab`, `crates/oni-ui/lab`), never in the app:
  it reloads on each save and tunes `Depth` live; the app holds no showcase of its own.
- **The app the owner runs is `--profile app`** (release's numbers, incremental, 256 units): an edit
  relinks in seconds. `--release` stays the shipped build. Debug objects are not kept (`split-debuginfo
  = "off"`), so `target/` holds what is linked and nothing older. The window checks are one binary (`tests/window`) that runs each
  check in a process of its own, as Slint takes one platform a process and a check's workers outlive its shell: one a
  core, the longest on the last run first (`target/tmp/window-timings.tsv`), 303 checks in 540 to 580 s. A check mostly
  waits: a `settle` is 900 ms of real time, the springs running on the real clock. Never wait on a build: work on
  the next package while one builds.

- **Where the Xcode licence is not accepted**, the `/usr/bin` shims (`cc`, `clang`, `ar`, `git`) refuse to
  run. Point `CC`, `CXX`, `AR` and `CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER` at the binaries in
  `$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/bin` before any `cargo` command.
- **One target directory per checkout.** Worktrees sharing a `CARGO_TARGET_DIR` get the same artifact hash
  for workspace crates, so cargo links another worktree's build and calls it fresh. Run the final
  verification in one clean checkout.
- **`wgpu`'s major version matches Slint's** (`unstable-wgpu-30`): the canvas texture crosses between them.

---

## Goal and definition of done

The conversion is **ONI's own**: its result moves only on purpose, the change named in its task, proven by
the checks and judged by the owner's eye on the reference roll. Nothing is kept or refused because the Swift
app did it so; its hidden rules stay only where they earn their place.

**Flows, UX and UI** are judged on the benches and may be rethought whole, a sidebar or a flow included, as long as the result stays as
good. A step that secures a good conversion, such as the film base pick offered first in the editor's Colour tab, is never removed; Skip
passes it only on the hand's word.

**Done** means every feature present and working, each proven by a check.

- **`docs/parity/` is history** of the port: no change needs to update it, and no rule there binds.
- **Proof**: every result rule has its own check on ONI's own outputs; gestures are replayed through the
  command layer.
- **Green tests are not proof that the app works.** Before saying a feature works, drive the real app
  through the user's flows on a Mac: open the gallery, select, double-click to edit, edit, go back, and
  watch for crashes. A full set of green test targets once shipped an app that crashed on every edit,
  ignored double-click and let the gallery selection drift from the sidebar.
- **Real files**: the automated runs use a test copy of the reference roll. Original RAW and image files
  are never deleted or rewritten; sidecars and the library index may be, since a roll can be re-prepared.

## Performance targets

- **While a parameter slides**, the image follows each render's landing (one in flight, the latest
  waiting, at most one a 120 Hz frame) and the histogram counts at 30 fps, so fast-renewing caches never flood RAM or GPU (owner's call).
- **The rest of the interface** (knob, labels, hovers, scrolling) runs as fast as it can, 120 fps at
  least on Apple silicon.
- **Responsiveness beats frame rate**: a constant 60 fps with very low input-to-photon latency is
  preferred over a 120 fps that feels loose. Measure input-to-photon latency and frame-time consistency
  (no spikes, no deep buffering), never the average frame rate alone.
- **Benchmarks lift the frame cap and vsync**, so they measure the real rate, not the screen's.
- How: `docs/research/performance.md`. In short, the settings store stays in Rust with one Slint property
  per displayed value and one write per notch; a latest-value slot keeps one render in flight and one
  pending; full resolution renders only the visible region plus the filter margin, a preview pyramid
  serves gestures. The display path starts 8-bit, with the screen-profile conversion
  isolated in one kernel; 16-bit and EDR come later through a presentation ONI owns.

## Interface rules

- **Every screen is built from the design system** (`crates/oni-ui/ui/ds/`): no literal size, colour or
  radius outside it, so a change of look is one edit. The design system is ONI's own, its tokens kept by
  hand; its look follows the art direction and the UI bench.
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
- `docs/ui-spec.md` and the interface rows of `docs/parity/` are history from the rebuild: no interface
  change needs to update them.
- **Every text the app shows is translated**: English in the source, French and Spanish in
  `crates/oni-i18n/lang/<lang>/LC_MESSAGES/oni-ui.po`, which Slint bundles and the Rust side reads. Slint
  writes `@tr("…")` (arguments as `{}`), Rust `tr("…")`, `tr!("… {name}", name = …)`, `trn(one, many, n)` and
  `marked("…")` for a constant. `scripts/i18n` adds new texts to the catalogues; the catalogue check fails
  while one lacks a translation, loses a placeholder, or a `.slint` word sits outside `@tr`. Logs, keys and
  what files read stay English. The language is Settings > General's, else the system's
  (`ONI_LANGUAGE` for the checks, which read English).

## Working loop

- **The app is always launched in the background, without the focus** (owner's rule), so the owner keeps
  working: a bench does it by itself, any other launch sets `ONI_BACKGROUND=1`, the owner's app included.
- **Local first.** Build and test on a Mac; GitHub Actions only for Windows, started at the milestones
  that need it, and never something to wait on between steps.
- **The Windows CI holds 15 minutes a job** (owner's call, 2026-12-01): the dev profile, never `--release`; a run tests
  the packages its diff touches since the branch's last run whose builds all ended, those built on them and those reading
  their files (`scripts/ci-select.py`), a push of docs, tools, scripts or Markdown alone running nothing; nextest shards,
  ten of window checks and four of the rest, each restoring the last build and compiling only what changed. The five
  longest window checks run on the Mac alone; a manual run tests everything in the same 15 minutes.
- **Fast by default**: tests on two frames of the reference roll, the whole roll on demand. An
  adversarial review only for code that touches the user's files (settings, sidecars, library).
- **A cloud container's GPU is software** (lavapipe, 20 to 50 times slower): GPU-heavy checks and every
  window run on the Mac.
- **No release or publication** without the owner's word. Commits, pushes and merges of this repository
  need no confirmation.
- **Nothing private goes into this public repository**: no email address, no machine or account detail.
  A `User-Agent` sent to crates.io or any other service is generic.

## Roadmap

Desktop milestones, each closed by a measure or by the owner's judgement in hand:

1. First window on the reference roll (reached).
2. A usable editor, at the performance targets above.
3. Archive and rolls.
4. The full tool set (Scanner face, De-dust, flat-field, contact sheet, paper proof, full export).
5. Windows.
6. Public beta on both systems.

Mobile milestones (`5e1y/open-negative-initiative-mobile`, Android first): M1 the Android remote against
the demo host, M2 import from the phone (needs milestone 3), M3 the remote on the Rust app (needs the
Scanner face, milestone 4), M4 Bluetooth. Then the **Frontier Look Lab** (the measured SP-3000
table unbaked into parameters, the paper curve edited as a graph, each parameter showing a "neutral" and
a "Frontier" value; research in `docs/research/frontier/`) and **frame detection on a click** (the frame
edge in Crop, the measure window in Prepare the Roll). Later: tablets (iPad, Android), sending images to
the phone, a physical keyboard speaking the same commands, and a way to support the project.

The Swift app gets no work. The phone link crates (`oni-link`, `oni-localsend`,
`oni-link-ffi`, `oni-link-demo`) live here; the desktop drives them through `oni_link::Host`,
`HostEvents::next()` and `Host::publish(State)`, with relative commands (step, reset, machine, walk, undo,
redo).
