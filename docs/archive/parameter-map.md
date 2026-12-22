# ONI parameter map

This is the first deliverable of the parameter redesign: an inventory of every value a person can set or see, written as a component spec. It was read from the `canvas` checkout of `open-negative-initiative-rs` on 2026-12-08, without building or running anything. Paths are relative to the repository root.

## How to read this map

- A **parameter** is one value a person can set or see. Its **sidecar path** is its JSON key in the photo's sidecar, under `Document.settings` (`PipelineSettings`, format "oni-frame" version 95, `crates/oni-settings/src/document.rs`). When a value is kept anywhere else, the map says where.
- **Family** is the tag in the sidecar field table (`crates/oni-settings/src/fields.rs`):
  - **Roll**: shared by the whole roll (`roll_settings::Field`).
  - **Look**: carried by Paste and Apply to Roll (`look_settings::copied`).
  - **Frame**: belongs to this photo alone.
  - **Outside**: not in the sidecar's settings.
- **Stage** points to the numbered stages in Part 1.
- **`#n`** is the app's `Field` index (`crates/oni-app/src/fields.rs`). The Slint panels hard-code it as `field: n`.
- **Readout scale**:
  - A percent readout shows the stored value × 100. Contrast at 2 shows "+200 %".
  - A slider's step is one unit of its readout's last digit. The ± keys move 3 steps and Shift+arrow moves 10 steps (`SliderStyle.press`, `big: 10`).
  - A notched slider steps one notch, and a typed number lands on the nearest notch (`crates/oni-app/src/slider_track.rs`).
- **Display scale**: every track is linear except where a bend is noted (`Spec.bend`). The only bent track found is Sharpen Radius.
- **Double-click** puts a field on its rest, `Field::base_under` (`crates/oni-app/src/fields.rs`):
  - The rest starts from the bare rest `PipelineSettings::rest(mode, mosaic)`, with the auto modes' kept findings laid on top.
  - White point, Temperature and Tint ignore the auto findings and go to the centre.
  - The Filtration gains rest on the roll's measure, then the slide's measure, then the film's reference.
  - Colour compression rests on its paper's rest.
  - A digital photo's film effects rest on its stock's rests.
- **Block reset** puts every field of a block on that rest (`store::reset`), with two exceptions (`Ctl::reset_block`, `crates/oni-app/src/app/publishing.rs`):
  - The Colour block lays the Settings' balance choice on the reading kept for the photo (`balance::rest_read`).
  - The Lighting block lays the kept Auto White Point reading (`auto::rest_white`).
- **Readout formats** (`crates/oni-app/src/fields/readout.rs`):

  | Format | Decimal places | Signed | Unit |
  |---|---|---|---|
  | Stops | 2 | yes | EV |
  | SignedPercent | 0 | yes | % |
  | Percent | 0 | no | % |
  | FinePercent | 1 | no | % |
  | Decimal | 2 | no | none |
  | Ceiling | 3 | no | none |
  | Degrees | 2 | yes | ° |
  | Times | 2 | no | × |
  | SignedTimes | 2 | yes | × |
  | Pixels | 1 | no | px |
  | Microns | 0 | no | µm |
  | FineMicrons | 1 | no | µm |
  | SignedWhole | 0 | yes | none |

  - Two axes name a slider's ends: Warmth ("Cool" and "Warm") and Tint ("Green" and "Magenta").

## 0. Where parameters are declared today

Each parameter is listed by hand in each of these places. The redesign would make one declaration feed them all.

| List | Where | Entries | Drives |
|---|---|---|---|
| Sidecar field table | `crates/oni-settings/src/fields.rs` (`fields!`) | 44 top-level fields: Roll 11, Look 18, Frame 15 | families, Paste, Apply to Roll |
| Settings structs | `crates/oni-settings/src/`: `settings.rs`, `blocks.rs`, `blocks/grain.rs`, `tone.rs`, `tone/read.rs`, `levels.rs`, `curves.rs`, `spectrogram.rs`, `frame.rs`, `lens.rs`, `virtual_film.rs`, `axis.rs`, `effect_levels.rs` | not counted | storage, ranges, rests, notches, tolerant reading |
| App slider fields | `crates/oni-app/src/fields.rs`, plus `fields/{readout,knob,names,block}.rs` | 59 fields, 13 reset blocks | label, range, bend, readout, axis, inverted, rest, notches, Slint stem, block |
| Knobs | `crates/oni-core/src/knob.rs`, `knob/gains.rs` | one per app field, plus `Level(channel, handle)` and `Filtration(c)` | get, set and range used by commands |
| Commands | `crates/oni-core/src/command.rs` | 9 kinds: `Set`, `Step`, `Write`, `Mode`, `Each`, `Reset`, `Walk`, `Undo`, `Redo` | undo history, phone, agents |
| Preset rows | `crates/oni-core/src/parameters.rs` | 26 rows | presets, Copy and Paste carry |
| Preset blocks | `crates/oni-core/src/preset_parameters.rs` | 4 blocks: Settings, Colour, Details, Film Effects; plus a White Balance choice (None, Manual, Automatic) | the preset sheet |
| Fields no preset carries | `crates/oni-core/src/parameters/excluded.rs` | 18 | none |
| Roll-shared fields | `crates/oni-settings/src/settings/roll_settings.rs` | 8 | roll propagation |
| Phone panel | `crates/oni-link/src/panel.rs` (`Param`), mapped in `crates/oni-app/src/app/phone_link/panel.rs` | 29 entries, 27 of them mapped | phone remote |
| Slint store | `crates/oni-ui/ui/store.slint`, `parts.slint` | per field `-fraction`, `-readout`, `-value`; 13 `-modified` flags; `rests`, `beyond`, `marks`, `notches` arrays | panel binding |
| Editors | `crates/oni-app/src/editors/` | Curves, Levels, Colour Mixer, Saturation Curve | plots and their own resets |
| Preferences | `crates/oni-app/src/preferences.rs` | 15 keys | defaults and display choices |

## 1. Render chain

There are two pipes, and `Pipeline::image` (`crates/oni-pipeline/src/chain.rs`) chooses between them:

- **Film pipe** (negative, positive/slide, black and white): `framed`, then the fused stages 4 to 7, then `finishing`.
- **Digital pipe**: first `shot` (`Pipeline::scan`), the virtual negative made once on the scan's grid; then `read_scan` (`Pipeline::on_scan`), where it is read as a scanned negative.

"Spatial" stages look at neighbouring pixels. The others work pixel by pixel.

| # | Stage | Pipe | What it does | Reads | Kind |
|---|---|---|---|---|---|
| 1 | Decode | all | LibRaw at half size, or the whole decode when Settings, De-dust, Details or export ask for it; other files through the image reader. Gives camera channels or the camera matrix and the working primaries (`Reading::of`). | `sourceEncoding`, `cameraChannels`, `primariesConverted`, `decodedFromMosaic`, `rgbPasses`, `passOf`; preference `fullDecode` | decode |
| 2 | Input reduction | all | Lanczos down to the request's scale | none | spatial |
| 3 | Dust patches | all | Heals each stroke on the decoded scan, before the crop and before exposure (`healing::Healing::laid`; kernels stroke_mask, gaussian, blend_with_mask) | `corrections[].id`, `.stroke`, `.radius` | spatial |
| 4 | Optical vignetting | digital | Lens fall-off correction (`stages::optical_vignette`) | `lensCorrection.vignetting` | pixel |
| 5 | Capture exposure | film | Takes away the capture's exposure | `captureStops` | pixel |
| 6 | Flat-field | film | Evens out the backlight with a mask, with its strength and colour | `flatField.mask`, `.custom`, `.amount`, `.temperature`, `.tint` | pixel |
| 7 | Scene white | digital, except on the neutral film | Moves the decode's white to the stock's light (`conversion::scene_white`) | `virtualFilm.stock`, `decodedFromMosaic` | pixel |
| 8 | Film exposure | digital | Exposes the virtual film: `neutral_negative` on the neutral film, `virtual_exposure` on a data-sheet stock. `film::exposure` adds 0.48 stop when there is no mosaic. | `virtualFilm.stock`, `virtualFilm.exposure`, `decodedFromMosaic` | pixel |
| 9 | Layer effects | digital | Bloom, then red halation (three Gaussians plus a tail, on a 2000 px plate), both laid before the film's curve (`layers::laid`). Skipped in a measure. | `bloom.size`, `halation.amount`, `halation.size`, stock | spatial |
| 10 | Development | digital | The stock's curves and couplers (`virtual_development`; fused with stage 8 when no effect is on) | `virtualFilm.stock` | pixel |
| 11 | Grain | digital | Grain on the developed film, one set per layer (`grain::grain`). Skipped in a measure. | `grain.amount`, `grain.size`, stock, seed | spatial |
| (between 11 and 12) | Scan kept | digital | Stages 7 to 11 are rendered once and kept as rgba16f (`Engine::scanned`, `crates/oni-app/src/render/engine/scans.rs`): the preview scan in 4 MP bands, the full scan in 1 MP bands (`SCAN_BAND`) | none | none |
| 12 | Geometry | all | Quarter turns, mirrors, angle and crop; on a digital photo also the lens warp (`geometry::apply`) | `geometry.quarterTurns`, `.mirrored`, `.mirroredVertically`, `.angle`, `.crop`; on digital `lensCorrection.distortion`, `.red`, `.blue` | spatial |
| 13 | Reciprocal | film | Turns back a source stored inverted | `invertedSource` | pixel |
| 14 | Lighting on the negative | all | Moves each layer's log exposure: global and per-channel points, Exposure, Contrast, Highlights, Shadows, filters, colour density, Colour Mixer and Saturation Curve. The moves turn about the grey that the frame's paper prints (`negative::negative`; kernels negative, negative_plain, negative_colour). | `print.exposure`, `.contrast`, `.highlights`, `.shadows`, `.red/.green/.blue.exposure`, `.blackPoint`, `.whitePoint`, `.channelBlack`, `.channelWhite`, `.channelMid`, `.channelContrast`; `density`; `spectrogram`; `saturation.points`; anchored on `levels`, `gains`, `densityCeiling`, `printPaper` | pixel |
| 15 | Negative window | all | Reads each channel's density between its black and its white and gives the window's share (stage47) | `gains.stops`, `densityCeiling`, `levels.*`, `mode` (the invert flag); in measures only (`print.bypassed`), `chromaDecompression` and `rollReference` | pixel |
| 16 | Secret Sauce | all | Bends the shares into a dome (`kernel::shoulder`) | `print.shoulder` | pixel |
| 17 | Inversion or paper | all | The pure inversion when there is no paper or an unknown one; otherwise the paper's baked look | `printPaper` and that paper's file | pixel |
| 18 | Finish | all | Eases Oklab chroma toward a ceiling (`kernel::finish`) | `print.colourCompression`, else the paper's rest | pixel |
| 19 | Curves | all | Manual tone curves | `manualCurves.contrast`, `.luma`, `.linked`, `.red`, `.green`, `.blue` | pixel |
| 20 | Vignette | all | Creative vignette. Hunt is 0.19, and 0 on a monochrome photo. | `vignette.stops` | pixel, by position |
| 21 | Detail | all except a contact sheet | Chroma denoise, then sharpening when Texture is 0 | `chroma.radius`, `chroma.force`; `sharpen.*` | spatial |
| 22 | Texture | all except a contact sheet | Texture | `texture.amount` | spatial |
| 23 | Sharpen alone | when Texture is not 0 | Sharpening after Texture | `sharpen.amount`, `.radius`, `.halo` | spatial |
| 24 | Output | all | Chrome (saturation_curve kernel, capped at 1.5); luma only on a monochrome photo; the output clip; then Black lift, White lift, the Secret Sauce lowering and the paper's tints (`output_clip::Ends`) | `secretSauce`, `print.blackLift`, `print.whiteLift`, `print.shoulder`, `printPaper` | pixel |
| 25 | Sheet ground | contact sheet | Lays the frames on the sheet's ground (`OnGround`) | `sheet` | none |
| 26 | Proof | proof view and export | Proof space and ICC correction (`Proofing::laid`, `crates/oni-app/src/proof.rs`) | `paperCorrection.stops`; the export's colour space | pixel |

Some modes change what the stages read:

- **Monochrome**, including a black and white virtual film (`is_monochrome`):
  - Stage 14 keeps only the global points. Filters, channel tone, density, Colour Mixer and Saturation Curve are not read.
  - The paper prints in luma, and the ends are untinted.
- **Positive (slide)**, including a reversal stock:
  - The invert flag is 0, and Lighting reads from the densest.
  - A new, prepared or reset slide rests on no paper (ONI Flat).
- **Thumbnails** (`per_pixel_only`) skip stages 21 to 23.

These fields reach no render stage:

| Field | Status |
|---|---|
| `film`, `manualOrder`, `passOf` | not read by any stage |
| `measuredGains` | used only as a rest |
| `balanceMethod` | not read by any stage |
| `balanceFilters`, `balanceMode`, `autoWhitePoint` | bookkeeping for the auto modes |
| `chromaDecompressionByHand` | not read by any stage |
| `dyeSet` | written when a stock is picked; no reader found |
| `geometry.ratio`, `geometry.portrait`, `geometry.measureWindow` | used by the crop tool and the measures |
| `paperCorrection` | read by proof and export only |

`docs/archive/pipeline-map.md` no longer matches this chain.

## 2. Parameters by location

The first three groups below are **user parameters**. They are followed by the **automatic values** and the **measured internal state**.

### 2.1 Colour tab (`crates/oni-ui/ui/panel/color_tab.slint`)

The blocks appear in this order:

1. Film Base
2. Film (digital only)
3. Colour
4. More Colour Settings
5. Lighting
6. Tone
7. ICC Profile Correction
8. Effects
9. Curves
10. Colour Mixer
11. Saturation Curve

#### Film Base block (`panel/base_block.slint`)

- **Visible when** `base-shown`: a negative roll that is waiting for its base, or that offers the pick. Never on a digital photo.
- **Reset block**: none.
- **Preset row**: none; `rollReference` is excluded from presets.
- **Phone**: none.

| Label | Path | Typology | Range | Step | Rest | Readout | Family | Stage | Notes |
|---|---|---|---|---|---|---|---|---|---|
| PICK FILM BASE (keycap) | `rollReference` (base, `awaitingBase`) | Canvas tool, pipette variant | a point on the bare film | none | awaiting | none | Frame | 15 | Arms a canvas pipette. The exact writes were not traced line by line. |
| Skip (keycap) | the frames' blacks | Action key | none | none | none | none | Frame | 15 | Lets the roll go on with the blacks its frames read, written on every frame |
| Picker size | preference `roll::BASE_RADIUS_KEY` | Continuous slider | not found | not found | not found | not found | Outside | none | The same value as Prepare's Picker Size (Prepare slider index 3) |

#### Film block (`panel/film_block.slint`, reset block 12 "Film")

- **Visible when**: digital only (`Field::shown_in`).
- **Preset rows**: `grain`, `halation` and `bloom` (preset block "Film Effects"). `virtualFilm` is excluded from presets.
- **Phone**: none.
- **Rests** come from the stock's file (`PipelineSettings::picking`). On the neutral film: halation 0.31 at 200 µm, grain 0.2545 at 30 µm.
- **Notched tracks**: each notch is drawn as a tick, and the readout shows "value · name".
- **Prepare ahead**: at rest, the render thread prepares the scans one notch either side of each of the six fields (`render::ahead`).

| # | Label | Path | Typology | Range | Notches | Rest | Readout | Family | Stage | Notes |
|---|---|---|---|---|---|---|---|---|---|---|
| none | Film stock (StockHero, "Change") | `virtualFilm.stock` | Picker with live preview | the stock catalogue (`crates/oni-settings/stocks/`) | none | the neutral film for a new digital photo; Portra 800 when none is stored | the stock's name | Roll | 7, 8, 10, 11 | The pointer's line previews on the photo without writing. A key with no file is kept and shown missing. Picking a stock also writes `gains.stops`, `levels`, `dyeSet` and the film effect rests (`on_stock`, `picking`). |
| 51 | Shooting exposure | `virtualFilm.exposure` | Notched slider | stored −4 to +4 (`EXPOSURE_RANGE`) | −2 to +2 in thirds, 13 notches | 0 | Stops | Roll | 8 | Names of the notches: not found |
| 36 | Grain | `grain.amount` | Notched slider | 0 to 1, shown 0 to 100 % | 0, 0.11, 0.1719, 0.2545, 0.3783, 0.5708 (No grain, Very light, Light, Medium, Strong, Very strong) | the stock's rest; 0.2545 on the neutral film | Percent | Look | 11 | none |
| 37 | Grain size | `grain.size` | Notched slider | 10 to 60 µm | 19, 24, 30, 38, 48 µm (Very fine, Fine, Medium, Coarse, Very coarse) | the stock's rest; 30 µm (`SIZE_REST`) | Microns | Look | 11 | Shown in px once the photo's long side is known: px = µm × long side / 36000 (`blocks/grain.rs`) |
| 38 | Halation | `halation.amount` | Notched slider | 0 to 1 | 0, 0.10, 0.31, 0.92 (No halation, Low, Moderate, High) | the stock's rest; 0.31 on the neutral film | Percent | Look | 9 | Applied dose = amount × 0.05 / 0.31 |
| 39 | Halation size | `halation.size` | Notched slider | 25 to 400 µm | 100, 200, 400 µm (Narrow, Average, Wide) | 200 µm (`SIZE_REST`) | Microns | Look | 9 | none |
| 44 | Bloom | `bloom.size` | Notched slider | 0 to 20 µm | With an MTF on the sheet: 0, 1, 1.5, 2 × the sheet's MTF width (No bloom, Data sheet, Data sheet ×1.5, Data sheet ×2). Without one: 0, 2.5, 3.4, 4.5 µm (No bloom, Fine, Medium, Wide). | the stock's rest (neutral film's value: not found) | FineMicrons | Look | 9 | The notches depend on the stock |

#### Colour block (reset block 0 "Color")

- **Visible when**: not monochrome.
- **Preset rows**:
  - `curves`, labelled "Colour (Temperature, Tint)" in the preset block "Colour". It carries `print.red/green/blue` and clears `balanceMode`.
  - `density`, labelled "Saturation".
- **Phone**: Temperature, Tint, ColorDensity.
- **Block reset** lays the Settings' balance choice on the kept reading. A double-click on Temperature or Tint centres them.

| # | Label | Path | Typology | Range | Step | Rest | Readout | Family | Stage | Notes |
|---|---|---|---|---|---|---|---|---|---|---|
| none | Auto White Balance segments: Original, Neutral, Soft, Warm, Cold | `balanceMode`; also writes `print.red/green/blue.exposure` | Segmented choice, the trigger of the linked colour group | 5 choices | none | a photo never balanced opens on the Settings' choice, Auto Soft by default (`balance::opened`) | the lit segment | Look | none (it writes stage 14's filters) | The strength of each choice (`filter_balance::Auto`): Original 0, Neutral 1, Soft 0.5, Warm 1 with warmth +0.5, Cold 1 with warmth −0.5. No segment is lit once a hand moves a filter. A "Change default balance" action opens Settings. A crop-first warning shows over the segments (`crop-first`). |
| 0 | Temperature | `print.red.exposure − print.blue.exposure`, moved along `TEMPERATURE_AXIS` [0.5, 0, −0.5] | Linked colour group (axis slider) | ±4 | 0.01 EV | 0, centre | Stops, Warmth axis (Cool to Warm) | Look | 14 | A derived value. Moving it clears `balanceMode`. Shown when the Settings' Colour Filtration is "Temperature and Tint". |
| 1 | Tint | `(red + blue)/2 − green`, along `TINT_AXIS` [1/3, −2/3, 1/3] | Linked colour group (axis slider) | ±4 | 0.01 EV | 0, centre | Stops, Tint axis (Green to Magenta) | Look | 14 | Same as Temperature |
| 52, 53, 54 | C, M, Y | `print.red.exposure`, `print.green.exposure`, `print.blue.exposure` (`Knob::Filtration`) | Linked colour group (three sliders) | ±4 each (`FILTER_RANGE`) | 0.01 EV | 0 | Stops | Look | 14 | Shown instead of Temperature and Tint when Colour Filtration is "C, M and Y". In no reset block of their own. |
| 2 | Saturation | `density` (`tone/color_density.rs`) | Continuous slider | ±1, shown ±100 % | 1 % | 0 | SignedPercent | Look | 14 | Called "Colour Density" in code and "Saturation" in the preset |

A "filters shared" note sits under the block.

#### More Colour Settings (reset block 10 "ChannelPoints"; folded by default)

- **Visible when**: not monochrome.
- **Layout**: R, G and B tabs. A tab is marked when its channel has moved (`channel-marked`).
- **Preset row**: `levelsGlobal`, labelled "Lighting", carries these values.
- **Phone**: none.
- **Rest**: 0 for all twelve. A channel point adds to the global point (`tone.rs`).

| # | Label | Path | Typology | Range | Step | Readout | Family | Stage | Notes |
|---|---|---|---|---|---|---|---|---|---|
| 30, 31, 32 | Red, Green, Blue white point | `print.channelWhite[0..2]` | Continuous slider | ±1/3, shown ±33 % | 1 % | SignedPercent | Look | 14 | none |
| 33, 34, 35 | Red, Green, Blue black point | `print.channelBlack[0..2]` | Continuous slider, inverted | ±0.2, shown ±20 % | 1 % | SignedPercent | Look | 14 | The track runs backwards |
| 45, 46, 47 | Red, Green, Blue mid | `print.channelMid[0..2]` | Continuous slider | ±0.25 | 1 % | SignedPercent | Look | 14 | none |
| 48, 49, 50 | Red, Green, Blue contrast | `print.channelContrast[0..2]` | Continuous slider | ±0.5 | 1 % | SignedPercent | Look | 14 | none |

#### Lighting (reset block 1 "Lighting")

- **Visible when**: always.
- **Auto action**: the block's "Auto" action, hidden on a digital photo, lays the Auto White Point.
- **Preset row**: `levelsGlobal`, labelled "Lighting". It carries `print` and `printPaper` whole and keeps the target's filters.
- **Phone**: Exposure, Highlights, Shadows, WhitePoint, BlackPoint, Contrast.
- **Behaviour**:
  - Black point and White point lay the window first.
  - Exposure, Contrast, Highlights and Shadows hold the window's two ends.
  - The moves turn about the paper's printed grey (`paper::printed_grey`).

| # | Label | Path | Typology | Range | Step | Rest | Readout | Family | Stage | Notes |
|---|---|---|---|---|---|---|---|---|---|---|
| 3 | Exposure | `print.exposure` | Continuous slider | ±4 | 0.01 EV | 0 | Stops | Look | 14 | none |
| 8 | Contrast | `print.contrast` | Continuous slider | ±2, shown ±200 % | 1 % | 0 | SignedPercent | Look | 14 | The slope at the grey is 4^contrast |
| 4 | Highlights | `print.highlights` | Continuous slider | ±0.5 (`QUARTER`) | 1 % | 0 | SignedPercent | Look | 14 | none |
| 5 | Shadows | `print.shadows` | Continuous slider | ±0.5 | 1 % | 0 | SignedPercent | Look | 14 | none |
| 6 | White point | `print.whitePoint` | Continuous slider, white ramp | ±1 | 1 % | Double-click: 0 (centre). Block reset: the Auto White Point reading. | SignedPercent | Look | 14 | Auto White Point writes it (see 2.9). The global black and white are kept at least 0.02 apart (`MINIMUM_SPAN`). |
| 7 | Black point | `print.blackPoint` | Continuous slider, black ramp, inverted | ±1 | 1 % | 0 (`RESTING_BLACK_POINT`) | SignedPercent | Look | 14 | none |
| 58 | Secret Sauce | `print.shoulder` | Continuous slider | ±50 | 1 | 0 | SignedWhole | Look | 16, 24 | Shown if `paper-offered`, a condition that is always true (anomaly A9) |

#### Tone (`PaperPicker` and three sliders; no reset block)

- **Visible when**: `paper-offered`, which is always true.
- **Preset row**: `levelsGlobal` carries all four values, without slider ids.
- **Phone**: none.

| # | Label | Path | Typology | Range | Step | Rest | Readout | Family | Stage | Notes |
|---|---|---|---|---|---|---|---|---|---|---|
| none | Paper (PaperPicker, StockMenu) | `printPaper` | Picker with live preview | none (ONI Flat), the ONI papers, the data-sheet papers, Frontier, ONI 1.6 | none | ONI Default; none (ONI Flat) on a slide | the paper's name | Look | 14, 17, 24 | A lit preview under the pointer. Changing the paper clears the stored compression (`on_paper`). A key with no file renders on no paper. A "paper filtration" note is shown. |
| 55 | Colour compression | `print.colourCompression` (optional) | Continuous slider | 0 to 2.5 | 0.01 | the paper's own rest (`Rests.compression`), else 0 | Decimal | Look | 18 | When no value is stored, the paper's rest is used (`colour_compression()`) |
| 56 | Black lift | `print.blackLift` | Continuous slider, with a mark | 0 to 0.05, shown 0 to 5.0 % | 0.1 % | 0 | FinePercent | Look | 24 | A mark shows the paper's own black (`Rests.lifts()`, `Field::mark`) |
| 57 | White lift | `print.whiteLift` | Continuous slider, with a mark | 0 to 0.5 | 1 % | 0 | Percent | Look | 24 | A mark shows the paper's own white |

#### ICC Profile Correction (reset block 7 "PaperCorrection")

- **Visible when** `Exporting.on-paper`, meaning the export targets a paper profile.
- **Preset row**: `paperCorrection`, labelled "Paper Correction".
- **Phone**: Paper red, green, blue.

| # | Label | Path | Typology | Range | Step | Rest | Readout | Family | Stage | Notes |
|---|---|---|---|---|---|---|---|---|---|---|
| none | AUTO ICC CORRECTION (keycap) | writes `paperCorrection.stops` | Action key | none | none | none | none | Look | 26 | none |
| 19, 20, 21 | Red, Green, Blue | `paperCorrection.stops[0..2]` | Continuous slider | ±0.5 | 0.01 EV | 0 | Stops | Look | 26 | Read only by proof and export |

#### Effects (reset block 2 "Effects")

- **Preset rows**: `vignette`; `secretSauce`, labelled "Chrome".
- **Phone**: Vignette, Chrome.

| # | Label | Path | Typology | Range | Step | Rest | Readout | Family | Stage | Visible when |
|---|---|---|---|---|---|---|---|---|---|---|
| 9 | Vignette | `vignette.stops` | Continuous slider | ±4 | 0.01 EV | 0 | Stops | Look | 20 | always |
| 10 | Chrome | `secretSauce` | Continuous slider, metal fill | 0 to 1.5 (`SAUCE_RANGE`), shown 0 to 150 % | 1 % | 0 | Percent | Look | 24 | not monochrome |

#### Curves editor (EditorBlock; plot 0; its own reset `Editors.reset`)

- **Preset rows**: `manualCurves`; `manualContrast`.
- **Phone**: none.
- **Visible when**: always.
- **Model** (`crates/oni-settings/src/curves.rs`):
  - Each curve is a list of points, by default (0,0) and (1,1).
  - The curve is a natural cubic spline, and its two end points stay.
  - Points stay 0.001 apart (`MARGIN`).
- **Gestures**:
  - Dragging moves a point.
  - Clicking adds a point.
  - A double-click release removes a point.

| Tab | Path | Family | Stage |
|---|---|---|---|
| RGB | `manualCurves.linked` | Look | 19 |
| Luma | `manualCurves.luma` | Look | 19 |
| R | `manualCurves.red` | Look | 19 |
| G | `manualCurves.green` | Look | 19 |
| B | `manualCurves.blue` | Look | 19 |
| (no control) | `manualCurves.contrast` (a number) | Look | 19 |

#### Colour Mixer (EditorBlock; plot 2; its own reset)

- **Visible when**: not monochrome.
- **Preset row**: `spectrogram`, labelled "Colour Mixer".
- **Phone**: none.
- **Layout**: a hue wheel, 8 band tabs with swatches, and three band sliders for the selected band.
- **Stored in** `spectrogram`, by band (`crates/oni-settings/src/spectrogram.rs`). Family Look, read at stage 14.
- **Bands and centres**: Red 0°, Orange 30°, Yellow 60°, Green 120°, Aqua 180°, Blue 240°, Purple 270°, Magenta 300°.

| Slider | Range | Step | Rest | Readout |
|---|---|---|---|---|
| Hue | depends on the band (below) | 1° | 0 (double-click) | degrees, 0 places, signed |
| Saturation | ±1 | 0.01 | 0 | SignedPercent |
| Luminance | ±1 | 0.01 | 0 | SignedPercent |

Each band's hue reaches its neighbour's centre less 3° (`hue_range`):

| Band | Hue range |
|---|---|
| Red | −57° to +27° |
| Orange | ±27° |
| Yellow | −27° to +57° |
| Green | ±57° |
| Aqua | ±57° |
| Blue | −57° to +27° |
| Purple | ±27° |
| Magenta | −27° to +57° |

The mixer's step preference (`DEFAULT_STEP` 0.02) is in no sidecar.

#### Saturation Curve (EditorBlock; plot 3; its own reset)

- **Visible when**: not monochrome.
- **Preset row**: `saturation`, labelled "Saturation Curve".
- **Phone**: none.

| Label | Path | Typology | Range | Rest | Family | Stage | Notes |
|---|---|---|---|---|---|---|---|
| 5 points at luma 0, 0.25, 0.5, 0.75 and 1 | `saturation.points[0..4]` (the y of each) | Point equaliser | y from 0 (grey) to 1 (doubled) | 0.5 (neutral) | Look | 14 | Points stay 0.04 apart (`SPACING`). A double-click puts a point back at 0.5. |

### 2.2 Details tab (`panel/details_tab.slint`)

- **Preset rows**: `sharpen`, `chroma`, `texture` (preset block "Details").
- **Phone**: Sharpen ×3, Chroma ×2, Texture.
- **Component**: DetailSlider, disabled on a contact sheet (`sheet`).

| Block | # | Label | Path | Typology | Range | Step | Rest | Readout | Family | Stage | Visible when |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Sharpening (4) | 13 | Amount | `sharpen.amount` | Continuous slider | 0 to 3 | 0.01× | 1.0 | Times | Look | 21, 23 | always |
| Sharpening (4) | 14 | Radius | `sharpen.radius` | Continuous slider, bent so the rest sits at the centre (`Bend::Centre(2.092)`) | about 0.675 to 8.0 px (`radius_range`) | 0.1 px | 2.092 (`RADIUS_ANCHOR`) | Pixels | Look | 21, 23 | always |
| Sharpening (4) | 15 | Halo suppression | `sharpen.halo` | Continuous slider | 0 to 1 | 1 % | 0.5 | Percent | Look | 21, 23 | always |
| Chroma Denoise (5) | 16 | Amount | `chroma.force` | Continuous slider | 0 to 1 (`CHROMA_FORCE_RANGE`) | 1 % | 0.2 | Percent | Look | 21 | not monochrome |
| Chroma Denoise (5) | 17 | Radius | `chroma.radius` | Continuous slider | 0 to 6 px | 0.1 px | 4.0 | Pixels | Look | 21 | not monochrome |
| Texture (6) | 18 | Texture | `texture.amount` | Continuous slider | −1 to 2 | 0.01× | 0 | SignedTimes | Look | 22 | always |

### 2.3 Crop tab (`panel/crop_tab.slint`)

- **Preset row**: none; `geometry` is excluded from presets.
- **Phone**: none.
- **Family**: all Frame.
- **Kept readout**: an LCD readout of the frame kept, with a Reset.

| Label | Path | Typology | Range | Step | Rest | Stage | Notes |
|---|---|---|---|---|---|---|---|
| Crop frame on the canvas | `geometry.crop` (a rectangle) | Canvas tool, rectangle variant | 0 to 1 of the scan | none | the whole frame | 12 | Copy Crop, Paste Crop and Paste Crop to Roll are action keys |
| Aspect Ratio: Free, 3:2, 4:3, 1:1, 6:7, 5:4 | `geometry.ratio` (optional) | Segmented choice | 6 choices | none | Free | none | Constrains the crop tool; the render does not read it |
| Vertical | `geometry.portrait` | Toggle | on, off | none | off | none | Shown if the ratio can be turned |
| Angle (Straighten) | `geometry.angle` | Continuous slider, dial variant (shows lowest and highest) | ±8° | 0.01° | 0 | 12 | Field #12. In no reset block; the tab's Reset covers it. |
| Rotate, Mirror | `geometry.quarterTurns`, `.mirrored`, `.mirroredVertically` | Action key, stepping a value | 0 to 3 quarter turns; on, off | one quarter turn | 0, off | 12 | none |
| Measuring Window: Set/Apply latch, Copy, Paste, reset | `geometry.measureWindow` (optional rectangle) | Canvas tool, rectangle variant | 0 to 1 | none | none | none | Read by the measures (Auto White Point, balance), not by the render |

### 2.4 Roll tab (`panel/roll_tab.slint`)

| Block | # | Label | Path | Typology | Range | Step | Rest | Readout | Family | Stage | Visible when | Preset row and phone |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Prepared Roll | none | status; Prepare, Include and Move keys | roll membership | Action key | none | none | none | none | Outside | none | not digital | none |
| Film Type | none | Negative, Positive, B&W, Digital | `mode` | Segmented choice | 4 choices | none | set by Prepare | none | Roll | 1, 13, 15 and every mode switch | always | excluded from presets; `Command::Mode` |
| Film Stock | none | StockHero and StockPickerSheet | `virtualFilm.stock` (also writes `dyeSet`, `gains.stops`, `levels`) | Picker with live preview | the catalogue, searchable, with a brand filter | none | Portra 800 when none is stored; the generic C-41 set for the dyes | the stock's name | Roll | 15 through gains and levels | not digital | `dyeSet`, labelled "Film Stock" (preset block "Settings") |
| Flat-Field (9, folded) | none | Flat-field on | `flatField.mask` (none or a mask) | Toggle | on, off | none | off | none | Roll | 6 | not digital | `flatField` |
| Flat-Field (9) | none | Mask picker: Valoi Easy35 V1, Custom | `flatField.mask` | Picker (menu) | the masks | none | none | the mask's name | Roll | 6 | not digital, flat-field on | `flatField` |
| Flat-Field (9) | none | Use This Photo as Flat-Field | `flatField.custom` | Action key | none | none | none | none | Roll | 6 | not digital | `flatField` |
| Flat-Field (9) | 25 | Amount | `flatField.amount` | Continuous slider | 0 to 1 | 1 % | 1.0 | Percent | Roll | 6 | behind the block's settings key | `flatField`; phone Flat amount |
| Flat-Field (9) | 26 | Temperature | `flatField.temperature` | Continuous slider, Warmth axis | ±1 | 1 % | 0 | SignedPercent | Roll | 6 | not monochrome; enabled when a mask is on | phone Flat temperature |
| Flat-Field (9) | 27 | Tint | `flatField.tint` | Continuous slider, Tint axis | ±1 | 1 % | 0 | SignedPercent | Roll | 6 | not monochrome; enabled when a mask is on | phone Flat tint |
| Flat-Field (9) | none | Load, Rename, Folder, Apply to Selection | the mask files | Action key | none | none | none | none | Outside | none | not digital | none |
| Scan Profile | none | sRGB, Linear, Display P3 | `sourceEncoding` | Segmented choice | 3 choices | none | sRGB | none | Roll | 1 | the source's encoding is undeclared | `sourceEncoding`, labelled "Scan Profile" |
| Camera Matrix | none | Camera colour matrix | `cameraChannels` (the toggle shows its inverse) | Toggle | on, off | none | a film RAW: camera channels (matrix off); a digital RAW: matrix on | none | Frame | 1 | a RAW file | excluded from presets |
| Lens Corrections (11) | 40 | Distortion | `lensCorrection.distortion` | Continuous slider | ±100; 100 equals 0.2 | 1 | 0 | SignedWhole | Look | 12 | digital only | `lensCorrection` (not offered in the preset sheet) |
| Lens Corrections (11) | 41 | Red fringe | `lensCorrection.red` | Continuous slider | ±100; 100 equals 0.002 | 1 | 0 | SignedWhole | Look | 12 | digital only | same |
| Lens Corrections (11) | 42 | Blue fringe | `lensCorrection.blue` | Continuous slider | ±100 | 1 | 0 | SignedWhole | Look | 12 | digital only | same |
| Lens Corrections (11) | 43 | Vignetting | `lensCorrection.vignetting` | Continuous slider | ±100; 100 equals 2 stops | 1 | 0 | SignedWhole | Look | 4 | digital only | same |
| Filtration (8 "SourceBalance", folded) | 22, 23, 24 | "Cyan ↔ Red", "Magenta ↔ Green", "Yellow ↔ Blue" (the ends swap when `gains-inverted`) | `gains.stops[0..2]` | Linked gain group (three sliders) | ±3 each | 0.01 EV | the roll's measure (`rollReference.stops`), else the slide's (`measuredGains`), else the stock's reference, else 0 | Stops | Roll | 15 | not a slide | `gains`; phone Gain red, green, blue |
| Filtration (8) | 28, 29 | "Blue ↔ Amber", "Magenta ↔ Green" | `gains.stops`: (r − b)/2 and g − (r + b)/2 (`knob/gains.rs`) | Linked gain group (pair) | ±3, each gain held in its own range | 0.01 EV | same as above | Stops | Roll | 15 | slide | same |
| Highlight Detail (3, folded) | 11 | Ceiling | `densityCeiling` | Continuous slider | 2.097 to 4.0 for a mosaic or digital file; 2.097 to 2.6 for a scanner file (`axis::range_for`) | 0.001 | 3.5 for a mosaic or digital file; 2.097 otherwise | Ceiling | Roll | 15 | not a slide | `densityCeiling`, labelled "Highlight Detail"; phone DensityCeiling |
| Per-Channel Levels (EditorBlock) | none | the R, G, B tabs; histogram; LevelsTrack with 5 grips and readouts | `levels.{red,green,blue}.{black,white,mid,shadows,highlights}` | Levels track | black 0 to white 1; mid 0.15 to 0.85; shadows 0.05 to 0.45; highlights 0.55 to 0.95; each grip held between its neighbours | not found | (0, 1, 0.5, 0.25, 0.75); mid 0.67 and a computed black on a positive (`levels.rs`) | density, 3 decimal places | Roll | 15 | always | `levelsPerChannel`, which also carries `balanceMethod`; 15 handle ids |

More on the Roll tab:

- An 8-bit badge marks an 8-bit source.
- Each levels grip resets alone, and a grip move is written as `Knob::Level`, not as an app field.

### 2.5 De-dust tab (`panel/dedust_tab.slint`)

| Label | Path | Typology | Range | Rest | Family | Stage | Notes |
|---|---|---|---|---|---|---|---|
| Sensitivity | preference `autoDustSensitivity` | Continuous slider | not found | not found | Outside | none | Drives DETECT |
| DETECT, REMOVE (keycaps) | `corrections` | Action key | none | none | Frame | 3 | Writes strokes found by the detector |
| Brush size | preference `correctionBrushRadius` | Continuous slider | 4 to 120 (`Correction::RANGE`) | 12 (`Correction::DEFAULT`) | Outside | none | Becomes each new stroke's `radius` |
| Brush strokes on the canvas; correction tiles, each with a remove key | `corrections[]` (`id`, `stroke`, `radius`, `gesture`) | Canvas tool, brush variant | none | none | Frame | 3 | Laid on the scan before the crop; no framing moves them. Excluded from presets. |

### 2.6 Prepare the Roll (`prepare.slint`, `prepare_state.slint`; draft kept in `.oni-prepare.json`, `crates/oni-settings/src/prepare.rs`)

The film step sits in the gallery column; the window step follows in the editor.

| Label | Path | Typology | Range | Rest | Family | Notes |
|---|---|---|---|---|---|---|
| Film type tabs | draft `mode`, then each frame's `mode` | Segmented choice | Negative, Positive, B&W, Digital | none | Roll | Same value as the Roll tab's Film Type |
| Stock | draft `stock`, then `virtualFilm.stock` | Picker | the catalogue | none | Roll | Same value as the Roll tab's Film Stock |
| Digitised with: Scanner, DSLR Scan, RGB Passes | draft `capture` (`Capture`, default Camera) | Segmented choice | 3 choices | DSLR Scan | Outside | Not stored in `PipelineSettings`. It shapes `captureStops`, `rgbPasses` and `passOf`. |
| Pass order (PassReorder) | draft `passOrder`, then `rgbPasses` | Segmented choice, reorder variant | 6 orders (`PassOrder`) | not found | Frame | RGB Passes only |
| Shift by One File | draft `passOffset` | Action key | none | 0 | Outside | RGB Passes only |
| Even out the light (toggle), Mask picker, Use This Frame, Load | draft `flatField`, then `flatField` | Toggle, Picker, Action key | as on the Roll tab | as on the Roll tab | Roll | Same value as the Roll tab's Flat-Field |
| Amount, Temperature, Tint (RollSlider fields 0, 1, 2) | `flatField.amount`, `.temperature`, `.tint` | Continuous slider | as on the Roll tab | as on the Roll tab | Roll | A second component (RollSlider) and a second index space for the same values |
| Picker Size (RollSlider field 3) | preference `roll::BASE_RADIUS_KEY` | Continuous slider | not found | not found | Outside | Same value as the Film Base block's Picker size |
| Window: a measuring window drawn on the card, Frame slider (RollSlider field 4), Pager | draft `window`; frames ticked | Canvas tool, rectangle variant; slider for navigation | 0 to 1 | not found | Outside, then the roll's measure (`rollReference`, `levels`, `gains`) | The Frame slider picks the frame shown, not a value |
| PREPARE ROLL (keycap) | writes `mode`, `virtualFilm`, `flatField`, `gains`, `levels`, `rollReference` | Action key | none | none | Roll | A digital roll is written at once, with no decode |

### 2.7 Settings (`settings.slint`; preferences in `crates/oni-app/src/preferences.rs`)

| Label | Key | Typology | Choices | Default | Effect on the conversion |
|---|---|---|---|---|---|
| Colour Filtration | `filtrationCmy` | Segmented choice | Temperature and Tint; C, M and Y | Temperature and Tint | Which typology draws the filters. The help text speaks of CC ("a stop thirty CC"). |
| RAW Files: full resolution | `fullDecode` | Toggle | on, off | off | Stage 1 decodes the whole file instead of half size |
| Auto White Point after Prepare | `autoWhitePoint` | Toggle | on, off | on | Whether resets and Prepare lay the Auto White Point |
| Auto White Balance | `autoBalance` | Segmented choice | Off, Original, Neutral, Soft, Warm, Cold | Soft (`DEFAULT_BALANCE`) | The choice a photo never balanced opens on, and that Reset lays |
| Language, Appearance, Key clicks, Sharing invite; Viewing: keep zoom, open the whole roll after Prepare, show the gamut warning | `language`, `appearance`, `soundMuted`, `exportInviteHidden`, `keepZoom`, `wholeRollAfterPrepare` (gamut warning key: not found) | Segmented choice, Toggle | none | none | None: app preferences, outside the conversion |
| Phone, The Lens DB, About, Credits, Help | none | none | none | none | None |

### 2.8 Outside the conversion, listed for completeness

| Where | Values | Stored in |
|---|---|---|
| Bar and gallery | medal (`label`), trash (`trashedAt`), versions (`versions[]`: name, kept at, settings) | `Document` |
| Info sidebar | Camera Body, Lens, Shot Date, Film Stock, ISO, Artist, Copyright, Description | the roll marker `.oni-roll.json` (`Film`: name, stock, shot date, camera body, lens) and `exifLine` |
| Export | Format, Size, Pixels, Quality, Bit depth, Colour space or Profile, Compression ZIP, "Brighter on HDR screens", Paper Profiles, Presets | export state, outside the sidecar |
| Copy and Paste | what a copy carries (`copyCarries`) | preference |

### 2.9 Automatic values, shown and editable

An auto mode writes only values the person sees, and the person can move each of them afterwards.

| Value shown | Written by | When | What else it records | What a hand move does |
|---|---|---|---|---|
| Filters `print.red/green/blue.exposure` (shown as Temperature and Tint, or as C, M, Y) | Auto White Balance (FFCC, `oni_measure::ffcc`; the key walks Temperature and Tint toward the nearest grey) | When a photo opens or a neighbour is read ahead; on a segment press; on a reset; on Prepare | `balanceMode` (Look), the choice lit; `balanceFilters` (Frame), the full reading; `Document.autoBalance` {fingerprint, filters, reference}, the reading kept under the fingerprint of what the walk renders (`key::balance_inputs`) | Clears `balanceMode`; no segment is lit (`auto_balance_mode` compares the filters with `auto.laid(balanceFilters)`) |
| `print.whitePoint` | Auto White Point (`auto::whitened`) | Only by a rest, a Reset, the Lighting block reset or Prepare, while Settings has it on. Never on a digital photo (`auto::whitens`). | `autoWhitePoint` (Frame); `Document.autoWhite` {fingerprint, white} | Kept. A double-click centres it at 0, whatever the mode laid. |
| `gains.stops` | The roll's measure at Prepare (`rollReference.stops`), the slide's measure (`measuredGains`), or the stock's reference (`on_stock`) | Prepare, a stock pick | `rollReference`, `measuredGains` | Kept; Filtration's rest stays on the measure |
| `levels.*` blacks | Film base pick, Skip, or the Prepare measure | Prepare, PICK FILM BASE, Skip | `rollReference` (black, white, base, median, `awaitingBase`) | Kept; each grip resets alone |
| Film effect rests (`grain.*`, `halation.*`, `bloom.size`) | The stock's file (`picking`) | A stock pick on a digital photo | none | Kept; notched |
| Colour compression rest | The paper's file (`Rests.compression`) | Computed while `print.colourCompression` is empty | none | Writes the value; picking a paper clears it |
| Black lift and White lift marks | The paper's file (`Rests.lifts()`) | Shown as marks, not laid | none | Not applicable |
| `densityCeiling` rest | The mode and mosaic (`density_axis::rest`) | `PipelineSettings::rest` | none | Kept |
| `paperCorrection.stops` | AUTO ICC CORRECTION | On its press | none | Kept |

### 2.10 Measured or internal state, with no control

| Path | Family | Written by | Read by | Notes |
|---|---|---|---|---|
| `rollReference` {id, stops, black, white, base, median, `awaitingBase`, `cameraChannels`} | Frame | Prepare's measure, the film base pick | rests (gains), stage 15 in measures | Partly set by the pipette. Excluded from presets. |
| `measuredGains` | Frame | the slide measure | the Filtration rest | Excluded from presets |
| `balanceFilters` | Frame | Auto White Balance | `auto_balance_mode` | Excluded from presets |
| `autoWhitePoint` | Frame | Auto White Point | bookkeeping | Excluded from presets |
| `balanceMethod` | Frame | not traced | no render stage | Carried by the `levelsPerChannel` preset row |
| `captureStops` | Frame | Prepare (capture) | stage 5 | Excluded from presets |
| `decodedFromMosaic` | Frame | decode | stages 1, 7, 8; the rests | Excluded from presets |
| `primariesConverted` | Frame | decode | stage 1 (`Reading::of`) | Excluded from presets |
| `rgbPasses` {registration fit} | Frame | Prepare, RGB Passes | stage 1 | Excluded from presets |
| `passOf` | Frame | Prepare, RGB Passes | stage 1 | Excluded from presets |
| `sheet` | Frame | the contact sheet | stages 21 to 25 | Excluded from presets |
| `manualOrder` | Frame | not traced | none | Excluded from presets |
| `film` (roll metadata struct) | Frame | the roll marker | the Info sidebar | Excluded from presets |
| `invertedSource` | Roll | no writer in the app (tests only) | stage 13 | Excluded from presets |
| `dyeSet` | Roll | a stock pick (`on_stock`) | none found in pipeline or render | Its comments say Lighting reads it (`dyes.rs`) |
| `chromaDecompression` (rest 0.5) | Roll | not traced | stage 15 in measures only | Has a preset row in the Colour block, yet no control |
| `chromaDecompressionByHand` | Roll | not traced | none | Same preset row |
| `manualCurves.contrast` | Look | presets only (`manualContrast` row) | stage 19 | Rendered, with no control |
| `print.red/green/blue` other Tone fields | Look | older files | dropped by the reader (`tone/read.rs` keeps `exposure` only) | Vestigial structure |
| `print.bypassed`, `geometry.crop_bypassed` | none | measures | stages 12 and 15 | Never stored (skipped by serde) |
| `Document.autoBalance`, `Document.autoWhite` | Outside | the auto modes | the rests | Readings kept under fingerprints |
| `Document.original`, `importedAt`, `exifLine` | Outside | import | Info | none |

## 3. Typology catalogue

Every slider-type control has these states:

- **rest**: shown as the `-modified` flag on its block being off.
- **modified**.
- **dragging**: the image renders lighter and becomes sharp once the hand rests (`SETTLE`).
- **disabled**.
- **hidden**: by a visibility condition.
- **keyboard focus**: arrows, the ± keys, Shift, and typing a value.

| # | Typology | Props | Variants | States beyond the common ones | Parameters | Component today |
|---|---|---|---|---|---|---|
| T1 | Continuous slider | label; field; min; max; rest (static or derived from settings); readout (format, places, sign, unit); display scale (linear or bent at an anchor); axis (Warmth, Tint) with end names; inverted; ramp (white, black); fill (metal); `beyond` (the unreachable part of the track); `mark` (another reference value); ± key step = 3 units; double-click to rest | bipolar or unipolar; axis-coloured; ramp; inverted; with a mark; dial (Angle); detail (disabled on a sheet); roll (Prepare) | enabled only under a condition (flat temperature and tint need a mask) | 43 sidecar values and 3 preferences (Part 5) | `StoreSlider` → `Slider` (`parts.slint`), `DetailSlider`, `RollSlider`, `BrushSlider`; the Angle dial |
| T2 | Notched slider | everything in T1, plus a list of notches (values and names, which may depend on the stock) and the readout "value · name" | the stock-dependent notch list (Bloom) | the neighbouring notches made ahead (`render::ahead`) | 6 (digital film effects) | `StoreSlider` with `notches` |
| T3 | Linked group | several axis sliders over one stored vector; the axis vectors; the alternate views; a trigger that lays the whole vector; the per-component clamp | Filters: Temperature and Tint, or C, M, Y, plus the AWB segments. Gains: R, G, B, or the slide's pair. | auto-laid (a segment lit), cleared by any hand move | 6 stored values (filters 3, gains 3) through 10 sliders and 5 segments | `StoreSlider` ×2 or ×3 plus `Tabs`; `GainPanel` |
| T4 | Segmented choice | options (value, label, availability); value; default from Settings; action link | tabs; reorder strip (pass order); with an action key beside it | auto-lit; per-option availability (a Display P3 option, a Vertical toggle shown only when orientable) | 8 values: `balanceMode`, `mode`, `sourceEncoding`, `geometry.ratio`, capture, pass order, the AWB default, the filtration display | `Tabs`, `PassReorder` |
| T5 | Toggle | label; value; value inverted for display | none | none | 4 values: `geometry.portrait`, `cameraChannels`, the AWP default, full decode; plus the flat-field switch on `flatField.mask` | `Toggle` |
| T6 | Picker with live preview | a catalogue (built-in plus the person's files, watched); search; brand filter; preview under the pointer without writing; missing-key state; what else a pick lays | menu (PaperPicker, StockMenu); hero with a drop menu (StockHero, StockField); sheet (StockPickerSheet); plain picker (flat-field mask) | previewing; missing file | 3 values: `virtualFilm.stock`, `printPaper`, `flatField.mask` | `PaperPicker`, `StockMenu`, `StockHero`, `StockField`, `StockPickerSheet`, `Picker` |
| T7 | Curve editor | channels (tabs); points list; spline; end rules; minimum spacing; the editor's own reset | none | channel tab selected | 5 values (`manualCurves.*`) | `CurvesEditor` on `Plot` 0 |
| T8 | Point equaliser | a fixed x grid; y range; neutral y; spacing | none | none | 5 values (`saturation.points`) | `SaturationEditor` on `Plot` 3 |
| T9 | Levels track | channels; five grips (black, shadows, mid, highlights, white), each held between its neighbours; a histogram underneath; per-grip reset; density readout | none | 8-bit badge | 15 values (`levels`) | `LevelsEditor`, `LevelsTrack` on `Plot` 1 and 4 |
| T10 | Hue wheel and band sliders | bands (centre, swatch); per band, three sliders (hue range depending on the band, saturation, luminance); step preference | none | band selected | 24 values (`spectrogram`) | `SpectrogramEditor` on `Plot` 2, `BandSlider` |
| T11 | Canvas tool | the tool armed; the geometry kind (point, rectangle, stroke); the size from a preference; where it is laid (scan or frame) | pipette (film base); rectangle (crop, measuring window); brush (dust) | armed; awaiting (film base); a hint line above the loupe | 4 values: `rollReference` (pick), `geometry.crop`, `geometry.measureWindow`, `corrections` | `FrameOverlay`, `Pick`, `Ring`, the de-dust brush, `CorrectionTile` |
| T12 | Action key | label; the command it runs; the values it writes; a confirmation if any | keycap (AUTO ICC CORRECTION, Auto, DETECT, REMOVE, PICK FILM BASE, Skip, PREPARE ROLL); step button (Rotate, Mirror, Shift by One File); copy and paste (Crop, Window) | busy; disabled | 5 values: `quarterTurns`, `mirrored`, `mirroredVertically`, `flatField.custom`, `passOffset`; plus actions that write values counted elsewhere | `Keycap`, flat buttons |

The ± stepper the brief mentions is not a typology here. Every T1 and T2 slider already carries ± keys that move 3 steps (`SliderStyle.press`).

## 4. Anomalies worth fixing in the redesign

### A1. The parameter list is copied by hand many times

A parameter appears in at least seven places:

1. the sidecar table (`fields.rs`);
2. the app `Field` and its `Spec`, `knob`, `names` and `block` files;
3. the core `Knob`;
4. the preset rows, `BLOCKS` and `EXCLUDED`;
5. `roll_settings::Field`;
6. the phone `Param`;
7. the Slint store, by numeric index.

The Slint panels hard-code `field: n` in three separate index spaces:

- the 59 app fields;
- the mixer's band sliders, where 0, 1, 2 mean Hue, Saturation and Luminance;
- Prepare's `RollSlider`, where 0 to 4 mean Amount, Temperature, Tint, Picker Size and Frame.

So `field: 0` means Temperature, Hue or Amount depending on the file.

### A2. The phone list has drifted

- The phone `Param` (`crates/oni-link/src/panel.rs`) has 29 entries.
- BalanceStrength and DyeSeparation map to nothing, and the face choice (Pro, Scanner) is retired.
- 32 of the 59 app fields have no phone entry, and no editor value has one either. The 32 include all film effects, C, M, Y, Tone, Secret Sauce, the channel points, Angle, the lens and the slide's gain pair.

### A3. One stored value, several typologies and names

| Stored as | Drawn or named as |
|---|---|
| The filters `print.red/green/blue.exposure` | Temperature and Tint (T3), C, M, Y (T3), the AWB segments (T4), and the preset row named `curves` |
| `gains.stops` | three sliders, or the slide's pair. The UI says "Filtration", the reset block says `SourceBalance`, the code says `GainPanel`. |
| `flatField` | drawn in Prepare (RollSlider) and on the Roll tab (StoreSlider) |
| `mode` and the stock | drawn in Prepare and on the Roll tab; a digital photo's stock is drawn on the Colour tab instead |
| Picker size | drawn in Prepare and in the Film Base block |

### A4. Naming collisions

| Stored as | Shown as | Collision |
|---|---|---|
| `secretSauce` | "Chrome" | none on its own |
| `print.shoulder` | "Secret Sauce" | the name `secretSauce` belongs to Chrome |
| `density` | "Saturation" | "Saturation" also names a Colour Mixer axis and the Saturation Curve block |
| the `levelsGlobal` preset row | "Lighting" | none on its own |
| the `curves` preset row | Temperature and Tint | the name `curves` suggests the Curves editor |
| `paperCorrection` | "ICC Profile Correction" | the preset calls it "Paper Correction" |
| `densityCeiling` | "Ceiling" | the preset calls it "Highlight Detail" |
| Vignette (Effects, stops) | "Vignette" | Lens "Vignetting" (±100), at a different stage |
| several fields | "Amount" ×3, "Radius" ×2, "Temperature" and "Tint" ×2 each | need their block to be understood |
| `chroma.force` | "Amount" | none on its own |
| the Roll tab | "Roll" | the film block's help calls it the "Source tab" |

### A5. Auto modes keep the same fact in three or four places

Auto White Balance writes four things:

- the filters in `print`;
- `balanceMode` (Look);
- `balanceFilters` (Frame);
- `Document.autoBalance`.

Auto White Point writes three:

- `print.whitePoint`;
- `autoWhitePoint`;
- `Document.autoWhite`.

The rest is also not consistent:

- A double-click centres White point, Temperature and Tint, but the block reset lays the auto reading.
- Every other field's double-click lands on the auto-laid rest.

A schema needs props for "auto source", "reading kept" and "rest policy" (centre, bare rest, auto-laid, measured, stock, paper).

### A6. Values with no control, no reader or no writer

These conflict with hard rule 1, "nothing is hidden".

| Field | Problem |
|---|---|
| `manualCurves.contrast` | rendered at stage 19 with no control, carried by a preset row |
| `chromaDecompression` and `chromaDecompressionByHand` | no control, yet a preset entry |
| `dyeSet` | written, with no reader found. Its comment and `dyes.rs` say Lighting reads it, while CLAUDE.md says a stock chosen moves no pixel. |
| `balanceMethod` | not read by any stage, yet carried by a preset row |
| `invertedSource` | no writer outside the tests |
| `geometry.ratio`, `geometry.portrait` | stored and shown, but not rendered (they only constrain the crop tool) |
| `print.red/green/blue` | Tone structs of which only `exposure` survives the reader |

### A7. Values outside `PipelineSettings` that drive the conversion

| Value | Kept in |
|---|---|
| the capture method (Scanner, DSLR, RGB Passes) and the pass offset | Prepare's draft |
| picker size, brush size, dust sensitivity, Mixer step, full decode | preferences |
| the AWB and AWP defaults, the filtration display | Settings |
| the auto readings | `Document` |
| the roll's stock name and gear | the roll marker |
| the proof space | export |

A component spec needs a "storage" prop with at least these targets: sidecar, roll marker, preferences, Prepare draft, document.

### A8. Props that depend on context

A schema must express rules for ranges, rests, notches, readouts, visibility and coupling.

**Ranges**:
- The Ceiling's range depends on mosaic or digital versus a scanner file.
- The levels grips are bounded by their neighbours.
- The Mixer hue range depends on the band.
- Temperature and Tint are derived values with a ±4 range, while each filter is clamped to ±4 on its own, so the reachable box is not the track.
- The gain pair is held per gain.
- Sharpen Radius has a computed minimum (`preview_visible_radius`).

**Rests**:

| Depends on | Values |
|---|---|
| the mode | paper, levels mid and black, Ceiling |
| the stock | film effects, gains |
| the paper | compression, lift marks |
| the roll's measure | gains |
| Settings | the AWB choice, AWP |

**Notches**:
- Only on a digital photo.
- Bloom's notches depend on the stock's MTF.
- Shooting exposure is stored with a ±4 range but notched only to ±2, so typing cannot reach past ±2.

**Readouts**: Grain size switches from µm to px once the photo's size is known.

**Visibility**: depends on monochrome, digital, slide, RAW, undeclared encoding, exporting on paper, and the flat-field mask.

**Coupling**:
- Any filter move clears `balanceMode`.
- A stock pick writes gains, levels, dyes and the effect rests.
- A paper pick clears the compression.

### A9. Dead conditions and stale text

- `offers_paper` (`crates/oni-app/src/app/stock_picker.rs`) is `paper().is_some() || shows_inversion()`, which is always true. So the `paper-offered` condition that guards Tone and Secret Sauce never hides anything.
- Settings' Colour Filtration help and the `Knob::Filtration` doc speak of CC ("a stop thirty CC"), while every filter reads in EV with a ±4 stop range. `CC_PER_STOP` is defined and unused.
- CLAUDE.md says the full scan is made in 4 MP bands; the code makes it in 1 MP bands (`SCAN_BAND`).
- `docs/archive/pipeline-map.md` is out of date.
- The `density` preset row's comment speaks of "A digital photo's own windows".

### A10. Reset coverage is uneven

- Angle, C, M, Y, Colour compression, Black lift and White lift belong to no reset block.
- The Tone block has no reset key at all.
- The editors reset through `Editors.reset`, and each levels grip resets alone through `Knob::Level`, outside the 59-field store and its `rests` array.

### A11. Families disagree with where controls live

| Value | Family | Drawn on |
|---|---|---|
| `lensCorrection` | Look (copied by Paste) | the Roll tab |
| `virtualFilm` | Roll | the Colour tab (digital) |
| its effects: grain, halation, bloom | Look | beside `virtualFilm` |
| `chroma` | Look | next to `chromaDecompression` (Roll) |
| `balanceMode` | Look | next to `balanceFilters` (Frame) |
| `film` (roll metadata) | Frame | the Info sidebar |

### A12. Presets do not see slider granularity everywhere

- The `levelsGlobal` row carries `print` and `printPaper` whole: shoulder, compression and the lifts have no slider ids.
- `lensCorrection` has a preset row but is not offered in the preset sheet (`UNPROPOSED`).

## 5. Counts

- **Sidecar fields**: 44 top-level (Roll 11, Look 18, Frame 15). 28 of them have a control; 16 have none.
- **Leaf values with a control**: 121 in the sidecar, plus 10 outside it (capture, pass order, pass offset, picker size, brush size, dust sensitivity, AWB default, AWP default, filtration display, full decode). That makes 131 conversion parameters.
- **App preferences outside the conversion**: 7 (language, appearance, key clicks, sharing invite, keep zoom, whole roll after Prepare, gamut warning).
- **Controls**:
  - 59 app slider fields.
  - 4 editors: Curves (5 channels), Levels (3 × 5 grips), Colour Mixer (8 × 3 sliders), Saturation Curve (5 points).
  - 13 reset blocks.
  - 26 preset rows, 4 preset blocks, 18 excluded fields.
  - 8 roll-shared fields.
  - 29 phone parameters (27 mapped).

The tables below cover the 131 conversion parameters.

| Typology | Values |
|---|---|
| T1 Continuous slider | 46 (43 sidecar, 3 preferences) |
| T2 Notched slider | 6 |
| T3 Linked group | 6 (filters 3, gains 3) |
| T4 Segmented choice | 8 |
| T5 Toggle | 4 |
| T6 Picker with live preview | 3 |
| T7 Curve editor | 5 |
| T8 Point equaliser | 5 |
| T9 Levels track | 15 |
| T10 Hue wheel and band sliders | 24 |
| T11 Canvas tool | 4 |
| T12 Action key | 5 |
| **Total** | **131** |

| Family (sidecar leaf values with a control) | Values |
|---|---|
| Look | 82 |
| Roll | 28 |
| Frame | 11 |
| **Total** | **121** |

| Stage (sidecar leaf values with a control) | Values |
|---|---|
| 1 Decode | 2 |
| 3 Dust | 1 |
| 4 Optical vignetting | 1 |
| 6 Flat-field | 5 |
| 7 to 10 Virtual film | 2 |
| 9 Layer effects | 3 |
| 11 Grain | 2 |
| 12 Geometry | 8 |
| 14 Lighting on the negative | 51 |
| 15 Negative window | 21 |
| 16 Secret Sauce | 1 |
| 17 Inversion or paper | 1 |
| 18 Finish | 1 |
| 19 Curves | 5 |
| 20 Vignette | 1 |
| 21 and 23 Detail | 5 |
| 22 Texture | 1 |
| 24 Output | 3 |
| 26 Proof | 3 |
| Read by no render stage (ratio, portrait, measuring window, balance mode) | 4 |
| **Total** | **121** |

- Each value is counted at the first stage that reads it.
- `print.shoulder` is counted at stage 16, though stage 24 also reads it.
- `printPaper` is counted at stage 17, though stages 14 and 24 also read it.
- The stock is counted at stages 7 to 10, though stage 11 also reads it.
