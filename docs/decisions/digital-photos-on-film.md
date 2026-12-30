# Digital photos, shot on a virtual film

Read before touching how a digital photo is converted: virtual films, their grain, halation and notches (`oni-pipeline`, `oni-settings/stocks`).

- **A digital photo is shot on a virtual film** (owner's call, 2026-11-21): no Digital pipeline of its own. Its scene, in the light its
  decode balanced (5000 K on a RAW), reaches layers balanced for the stock's own light (Portra 800: D55, Vision3 500T: tungsten), so a
  tungsten film turns a daylight scene blue as a real one does and the Source tab's Filtration takes the cast away (owner's call,
  2026-11-26). It is exposed through Otsu 2018's spectra of real objects (`irradiance_xy_otsu2018.npy`; slides and black and white films
  keep spektrafilm's table) and developed on its `curves`, its layers inhibiting one another through `couplers` (a negative term strengthens
  a layer), both fitted on a reference the owner chose for 16 films and the family's mean for the 30 others
  (`scripts/stocks-from-family.py`), the sheet staying the source of the sensitivities and the D-min (owner's call, 2026-11-27), over its
  bare film's Status M D-min (`film::status`): its negative is those densities, each channel its own layer, written less the veil its
  reading adds, no dye spectrum, lamp, sensor or matrix between (model S, owner's call, 2026-11-26). Its `curves` develop its
  sheet's own tone over the photo's whole range, black, grey and white in one place for every film (owner's call, 2026-12-24, in place of
  the family's one tone of 2026-12-01; next point). That
  negative is read by the negative pipeline unchanged, its reference derived on it: each channel's black on the bare film, no light, and its
  white on the sensor's saturation, the decode's 5000 K neutral at the white level, `2^0.48`; a neutral exposes the film's three layers at
  the same log exposure and the scene's chromaticity is read as it is, no layer offset and no gamut compressed (owner's call, 2026-11-26):
  each channel's two points are its black on the bare film and its white where a neutral at the sensor's saturation reads, nothing measured
  on the photos. A paper is a print laid over it, never its reader. The film of no character is the neutral one. spektrafilm's full chain,
  on its own profiles, stays a benchmark outside the app (`examples/film_compare.rs`, `docs/research/colour-diagnosis`).
- **A film's contrast is its sheet's, laid on the photo's whole range** (owner's call, 2026-12-24; `scripts/film-tones.py`): laying a film's own
  range inside a camera's blew the contrast up, so its two ends are never its sheet's. At each light the sheet's density from its grey over
  its family's mean gives a ratio, taken to the power 0.8 (what an RA-4 print keeps of a negative's gamma, held at its ends), which scales
  the logit of the screen's code from the grey's. Every film puts a grey on 0.398 of its window; three stops under it lie from 0.11 to 0.18,
  two stops over from 0.69 to 0.80. Contrast over the mean: Vision3 0.82 to 0.85, Portra 800 and UltraMax 0.88, Portra 160 and 400 0.90,
  Ektar 0.95, Superia 200 1.16; Retropan 0.70, Pan F 1.13. Colour films, cine included, read against the photographic negatives' mean, black
  and white against its own at its maker's normal development (`scripts/film-tones.json`: the Tri-X, Acros and Retropan traces were pushes).
  Vision3's grey stands a quarter of a log over its sheets' mark. The six couplers are fitted again so a chart of 123 colours keeps its
  colours (0.68 Oklab ΔE×100 apart on average, a third of a just visible step; Portra 800 pushed two stops 1.5, Vision3 250D 1.0), and so a
  ramp of greys balanced by a hand keeps its tints: the chart alone left 500T in daylight a wider crossover once filtered (0.138 between
  channels, 0.111 with the ramp). Past the white the slope comes back to the screen's in a tenth of a log, or a soft film's saturated reds
  ran away. Both ends' densities stay, so no reference moved and no sidecar migrates.
- **A grey takes the tint its film's sheet gives a scanner** (owner's call, 2026-12-24, on the leads page; `scripts/film-tones.py`,
  `scanned`): a sheet's three curves are not parallel, so a neutral scale is tinted from shadow to light, which every film's fit had thrown away.
  The balance decides which tint shows. A print balances the grey alone: quiet, and against the films' names (Superia 200 violet below).
  A scanner sets each channel's bare film on black and its grey on grey: Gold warm at both ends, Portra 400 cool below and warm above,
  Superia 1600 green below and pink above, nothing tuned by eye. The mean of Kodak's mean and Fujifilm's is taken off, so a film of no character
  stays neutral; the tint eases off from the grey (0.8 log) and is nil at both ends, so no reference moved and no sidecar migrates. It is laid
  after the couplers' fit, which would undo it, and moves a film's colours by 0.1 to 1.4 Oklab ΔE×100 on average. Signs are sure, sizes less: real negatives
  prove that films cross, not each sheet (public scans, ColorPlus 200's step test). X-TRA 400 shows no green, whatever its name.
- **Six scanned sheets were traced again** (2026-12-24; `scripts/retraced-sheets.json`): the traces stuck to the grid lines they crossed, and
  Fujifilm 160NL's green stood 0.03 D high. Kodak's six current sheets and the other vector ones are within 0.003 D of the print.
- **A sheet is held at its first density down to 2.7 log under a grey**: Foma's start at 1.2, and the black read on a sheet's first
  density cut everything under it to black.
- **A digital photo's virtual negative is a scan made once** (owner's call, 2026-11-26): its scene shot on its film (shooting
  exposure, halation, bloom, curves, grain) is rendered on the scan's grid before any crop or turn (`Pipeline::scan`) and kept in
  `rgba16float` as a decode is, at the editor's resolution, at full definition only once the view reads past it (100 %, export),
  made in 1 MP bands (`SCAN_BAND`) (`Graph::materialise_half`); the frame is read off it as a scanned negative's (`Pipeline::on_scan`),
  Lighting included. A film's setting under a hand renders on the preview's scan, sharp once the hand rests. The halation is red,
  never orange (owner's call, 2026-12-24): the red layer, the deepest, takes the light the base sends back, a hundredth of it reaching
  the green one (`HALATION_COLOUR`). CineStill's own sample of 800T (a street lamp on a night sky, discuss.pixls.us/t/48209/343) reads
  a hue of 4 to 9° around its lamp; a hundredth lays 2 to 12° at a strong light's edge, 0.02 up to 17°, 0.12 orange, none -2°.
- **A digital photo's scene is reduced by its mean, never by Lanczos** (owner's call, 2026-12-24; #6482): a lamp stands far over the white,
  and a kernel's negative lobes dug a dark ring round it in every small render (`Image::averaged`). Small pictures are 5 to 12 % softer; a
  scan already on its film keeps Lanczos.
- **A vivid colour prints deeper, never brighter** (owner's call, 2026-12-24, on the leads page): a colour negative's three layer
  densities fall together toward its bare film by the spread of their shares between the bare film and the sensor's white, past 0.0666 of it
  and easing off as it grows (`virtual_negative::deepened`, `film::DEPTH` 1.283). Chosen by eye, one constant for every colour film, no sheet's figure: 1.7 of
  Oklab lightness for each unit of chroma on ONI Default, read before the paper (0.9 ΔE×100 off that print on eight photos, which moves them by 1.9). A share past
  the white counts as the white, or a burnt white turned lilac. The spread is the smaller of the print's and the scene's, whose grey
  is a daylit one: read on the print alone, the blue a tungsten film lays on daylight took up to a stop off its greys, and read on the
  scene alone a lamp's light would darken what that film prints neutral. Greys, both ends and so every reference hold: no sidecar migrates. The neutral film, slides and silver take none.
- **A film's change of look is told to the pictures kept** (2026-12-24): `thumbnails::FILMED` goes up with it, so a digital photo's tile, its
  stand-in and its exported files made before read as left behind; what a hand edited does not.
- **A new digital photo is shot on the neutral film** (owner's calls, 2026-11-24 and 30): a film of no character, first in the list
  (`stocks/generic-neutral.json`, `VirtualStock::NEUTRAL`), its scan the decode as it is, its white on the sensor's saturation, so a paper's
  curve alone lies over it. Each layer's density above its clear bare film is its `range` times the sRGB code of its own working-space
  channel's light over the saturation (`neutral_negative`): no spectrum, no coupler, pure dyes, the scene's own light (`balance: scene`), no
  light exactly on the bare film; its scan is written less the pedestal its reading adds (0.2 % of light at mid-tone otherwise), so the
  window's share is that code and the pure inversion gives the light back, Colour sauce, Hue bands and Black lift at none (a digital
  photo rests on all three, since 2026-12-30: `inversion-and-lighting.md`). Its range, 1.0, is a real colour negative's window (Portra 800's
  green spans 0.99), so the gains and filters, laid in density, move it as they move a scan. It rests on halation 0.10 on 200 µm, the low
  notch (0.31 while a lamp fed its cut light alone, which showed almost nothing), a new photo taking all its rests. Digital (`stocks/generic-digital.json`), listed right after it, is the same film with no effect
  at rest: a lab's TIFF or JPEG on it, on no paper and those three at none, exports as its file holds it (0.28 of a level at worst). Portra 800 stays what a photo
  storing no film, or a key no file defines, reads.
- **A digital photo is read on the working primaries, and a file the RAW engine does not read lays its white on a RAW's** (owner's call,
  2026-11-29): `Reading::of` converts a digital photo's primaries whatever `primaries_converted` holds, which stays a scan's;
  `film::exposure` adds the saturation's 0.48 stop to the film's exposure of a digital photo decoded from no mosaic, so a JPEG's white lands
  on every film's white as a RAW's.
- **The grain lies on the developed film** (owner's call, 2026-11-24): a digital photo's alone, laid in the film's density after its
  curve (`grain`), so the inversion weakens it toward the white; each layer has its own grains, a colour negative's channel its own
  layer's, carrying 0.739 of its film's grain Amount (the Amount is the grain a scan shows, which a scanner's channels averaged over
  three layers: `grain::READ_ALONE`). A colour film's is even over its density; a silver film's grows as the square root of its density
  (`silver_share`), its granularity being measured at a density of 1: clean blacks, gritty skies. Blue's layer is twice as coarse as green's,
  red's 0.85 of it, as the Vision3 sheets' curves read (`LAYER_GRAIN`).
- **Each film's grain is its maker's figure** (asked by the owner, 2026-12-23): `scripts/grain-rms.json` holds each film's diffuse RMS granularity
  at 48 µm and where it comes from: printed on its sheet (Kodak's black and white, Foma, most Fujifilm), its granularity curve (Vision3),
  its Print Grain Index (Portra, Ektar, Gold, UltraMax), its family's, or an estimate (Ilford prints none).
  `scripts/datasheet-profiles.py --grain` lays it alone; the pipeline reads it back within 3 % (`a_films_grain_reads_its_makers_figure`).
  Colour stands on the owner's real Portra 800 scan, 6 % under the sheets' scale. The survey of reports it replaces spread the films ten
  times apart where their sheets hold them within three: T-Max 100 had a quarter of its grain, P3200 a third too much.
- **A lamp's halation starts from the light the sensor cut** (asked by the owner, 2026-12-23): a clipped light holds no more than a white
  wall, so its halo hardly showed on the highest notch while every bright scene took a pink veil, 8/255 of red in its shadows. The `lamp`
  stage gives a light past 0.7 of the saturation up to 36 times its own (`LAMP_GAIN`) on the glow's plate alone, never on the picture; the dose
  is `halation::dose`, 0.074 at 0.92 (CineStill 800T, no anti-halation layer) by the amount's power 1.5. There is still no threshold and
  a long tail (owner's calls, 2026-11-25 and 27): each layer's exposure spread as exp(−r / λ) over the width its film's file gives
  (`HALATION_TAIL`), laid before the film's curve. Each film's file gives its rests, the sliders free on top. A scan takes none.
- **CineStill's films are another's emulsion** (2026-12-24): 800T is Vision3 500T, 50D Vision3 50D and BwXX Double-X, read off that film's
  file (`emulsion`), so a curve redone there follows; 800T alone parts, its halation high. 400D's emulsion is not published: a roll names
  it, no digital photo is shot on it. A family's mean counts the emulsion once (`borrowed`).
- **A digital photo's film effects are notched** (owner's call, 2026-11-27): grain, halation, bloom and the shooting exposure step through
  named levels (`oni_settings::effect_levels`), each film's rests among them, ticked on the rail; grain's are shares of the film's own
  (none, half, its own, half again, twice; its width 0.7, 1 and 1.35 of it), so every film is offered less and more than itself; a key, an arrow or the value editor moves
  one notch, the knob standing on it in the same turn, no spring; under a drag the knob rests on each notch it crosses, the readout with
  it; a number typed lands on the nearest. At rest the render thread makes the preview scans one notch either side of each of the six
  fields, the one the hand moved last first, while no job waits (the studio's `canvas::rest`, twelve kept, about 255 MB on a 47 Mpx photo), so the
  notch beside lands in the next frame. Format 82 lays an older photo's values on their nearest levels, the person's own stock files
  read first; format 105 keeps the share of its film's former rest a stored grain held (`migrate::measured_grain`).
- **A digital photo is shot on no reversal film** (owner's call, 2026-12-01): Velvia 50, Velvia 100, Provia 100F and Ektachrome E100
  ship their identity alone, which a slide roll still names; their whole files lie in `crates/oni-settings/stocks/reversal/`, out of the
  build, kept for the work going on, and one copied into the support folder's `Stocks` shoots a digital photo again. A digital photo
  stored on one while no file defines it keeps its key, shown missing (`migrate::reversal_unshipped`, format 94).
- **A black and white virtual film is the colour negative's kernel on one layer**: its sensitivity on the three channels, no
  coupler, its silver neutral in one scanned band; its photo is then read as a monochrome roll's (`PipelineSettings::is_monochrome`).
- **Ilford's and Foma's sensitivities are their sheets' less the lamp's light** (owner's call, 2026-12-24, on the leads page): their
  wedge spectrograms are made with a 2850 K lamp, whose light the printed height holds, so their films loved red (`wedge_lamp` in
  `scripts/datasheet-profiles.py`; Fomapan 400's sheet does not name its lamp and takes its maker's). On HP5 reds, oranges and skin go
  darker, blue skies lighter; greys do not move. The whole lamp goes, though Ortho Plus's filter factors would fit a third of it: the
  owner chose the whole over a half.
- **A digital photo may be shown in its film and on a home scan's white** (asked by the owner, 2026-12-27, on a scan of his own): two things
  laid apart or together (`filmEdge`, format 109), the choice `film.edge` at the foot of the film's settings, none at rest. Measured on
  that scan: the holder leaves 0.74 mm of film above and below the photo and 0.86 mm beside it, cuts the perforations it lets through 0.24 mm in,
  and each perforation's bright rim goes on as a hair over the white. The film carries no writing, no number and no maker's name.
  - **The white is 0.5 mm wide** (owner's call, 2026-12-28: half the 1 mm it first had), alone as past the film, on every side.
  - **The photo loses nothing**: film and white are laid past it, the picture shown and exported grows (`film_edge::around`), and what
    lies on the photo (dust, the measure) is read off the photo alone (`render::photo_in`).
  - **Every length is in millimetres of a 24 mm frame**, its short side the unit, so an export, a thumbnail and a zoom show one film; the
    perforations run along the photo's long sides, whichever way it is turned.
  - **The film is the photo's own, unexposed** (`film_edge::unexposed`; the owner's night photo, 2026-12-28, whose shadows lay darker than its
    edge): the print of no light through every setting the photo's tones take, so nothing in the photo is darker, whatever the camera, and no
    camera's black is measured. A home scan's blue added to the paper's black (0.0065 of light) stood 45 times over what Portra 400 prints of no
    light. A vignette that darkens counts whole, as at the corners.
  - **The holder's wave, its tilt and the perforations' place come from the photo's own seed**, so no two photos share an edge and one never changes.
  - **Compare's before wears the same edge** (`compare::beside`): both sides hold the same region, and the edge is no correction to judge.
