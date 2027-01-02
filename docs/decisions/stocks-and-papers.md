# Film stocks and papers

Read before touching a file of `crates/oni-settings/stocks`, a paper, the finish or a script that bakes one.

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
- **A canister is drawn from a photograph of the real one** (owner's call, 2026-12-24, #6480): the photo's front, its words, their way of
  reading and its colours, never a layout from memory. Of 158, 105 follow a photo of their own cartridge, 11 their box, 8 a sister
  film's can; 34 have no photo and follow their maker's family soberly, no number or code added. The photographs belong to others and
  stay out of the repository. Two exceptions read like mistakes: today's ColorPlus can does print "Kodacolor", and Nexia's label is
  its APS cartridge's on a 35 mm can.
- **What the binary carries of them is packed** (`oni-packed`): the stock files, their canisters and the virtual films' spectra are deflated by
  the build script, 25.4 MB held in 6, and come back to the bit, each checked by a test against its file. A canister is unpacked when it is
  drawn and the spectra when a film is baked; the stock files are read once a launch, on every core.
- **The Frontier is a paper** (owner's calls, 2026-11-22 to 29): the Fujifilm Frontier SP-3000 prints in the paper list, its look baked from
  its measured table (`frontier.cube`): its greys on Crystal Archive DP II's tone curve, a tenth softer at the grey, between its own black
  and white, and a crosstalk fitted on the 1,440 nodes its measurements constrain, nothing extrapolated past them
  (`docs/research/frontier/frontier-paper.md`); its middle tones lifted as every paper's. **Its table is
  read and printed in the working space alike, no conversion** (owner's calls, 2027-01-01, on real scans). Its light alone carried from
  sRGB, as it was, dulled every photo by about a quarter; the constant −7° turn laid with it (#4415) turned reds pink and is cancelled.
  Carried to sRGB and back, the table's own space, the image lies 0.4 of Oklab × 100 away at the median, but vivid reds and greens come
  out darker and the owner saw banding and stray pixels in them: refused. Without it the vivid colours are brighter and may print past
  sRGB. A photo of ONI 1.6 migrates onto the 2.0 chain, its Lighting as the chain reads it, and prints on its face's 1.6 paper (owner's call, 2026-12-01): ONI 1.6 for Pro, ONI 1.6 Scanner and
  ONI 1.6 Frontier for the Scanner face's machines, Tone papers baked by `scripts/oni-16-papers.py` on pairs of 1.6.0's renders and ONI
  Flat's; the Scanner keys lie in the gains (`migrate::sixteen`), the Frontier's rest D+0.5 M+2 Y−2 in its paper.
- **A paper is its curves** (owner's calls, 2026-11-23 to 29): a paper is a look at the chain's end, three curves from the window's share to
  each layer's dye amount, the dyes' crosstalk, the light, then its ends, every number baked in its file by `scripts/paper-looks.py` and
  nothing solved in the app. Each layer develops its dye on its own curve (contrast, shape, the layers' drift, D-min and Dmax), each channel
  reads the dyes through a broad-band crosstalk: the 3 × 3 that best stands for the print through its sheet's dye spectra under a D50
  viewing light, read by the 1931 observer, its curves unmixed through it so a grey keeps the sheet's Status A densities; each density
  absorbs its own Rec. 2020 channel alone. The broad band prints as fitted (`scripts/paper-looks.py` reads the dye
  spectra in the emulsion dataset; no spectrum ships), but on Crystal Archive DP II and Pearl, which keep 0.73 of its side reads
  (`SIDE_READS`; owner's call, 2027-01-02, on real scans with Colour sauce and Hue bands whole). A camera's broad channels already mix a
  negative's layers, which a paper reads apart (`docs/research/dye-spill.md`), so the whole spill dulled a scan twice: at even tones they
  printed 0.67 of ONI Default's chroma, now 0.74, greys and ends unmoved. **The cure lies in the paper, never before it** (owner's call,
  2027-01-01): what enters a paper is taken as right, whatever the scanner or the camera. Their colour compression's rest stays the whole
  band's, or it would take that colour back. Every data sheet and the Frontier lift their middle tones as ONI Default does
  (owner's call, 2026-11-29): the bake reads their curves at a share whose odds a gain raises, black and white held, the gain solved so a
  scene grey prints where Exposure at +1.5 stops lays it on the pure inversion (0.432 of light), 0.88 to 1.33 stops, kept as the look's
  `lift`; their colour, crosstalk and ends stay their own.
- **ONI's tones are papers** (owner's call, 2026-11-29): ONI Default, the owner's curve, its middle tones where Exposure at +1.5 stops lays
  them; ONI Shadows deeper under the grey, ONI Highlights brighter over it; written by `scripts/oni-papers.py`, no dye and no crosstalk,
  each density the one whose light is the sRGB code of the curve. ONI Flat, first in the menu, is no paper: the pure inversion. The block
  that lays them is named Tone.
- **A data sheet's paper lays Prepare's window on its useful range** (owner's calls, 2026-11-22 to 24): no ONI print and no enlarger switch;
  the bare film exposes the paper's black end (0.9 Dmax on its neutral) and the window's white
  its white end (D-min + 0.04, ISO 6846), whatever the frame: no grey placed, no time solved. Each layer's offset, the paper's own
  filtration, is baked once by least squares so equal shares print neutral along the whole range (`scripts/paper-looks.py`). The picked
  black never lifts and lies on pure black, the window's white on pure white (its lifts on its marks lay the paper's own); Lighting but
  Exposure moves the whites freely.
- **The print is finished past its paper or its inversion** (owner's calls, 2026-11-29): its Oklab chroma past 0.10 eased toward a ceiling,
  lightness and hue kept (`kernel::finish`, Colour compression, 0 to 2.5), then the output clip, and past it Black lift and White lift
  (`output_clip::Ends`, `paper::ends`, in the paper's tints): a black the points crushed is lifted whole and a burnt white lowered whole, no
  detail coming back. A paper's file bakes its compression's rest (where its print keeps as much of a ring of vivid hues' chroma as its
  spectral print or its table does) and its own black and white, which the lifts' tracks mark; at rest the lifts lie at none on every paper
  and the three sliders act with or without one. Print lift is gone into the lifts (format 89).
