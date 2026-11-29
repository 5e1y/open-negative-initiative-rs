# A learned Auto White Balance on ONI's positives: FFCC and a local vision model (2026-11-28)

Question: does an estimator that reads the image and writes only Temperature and Tint beat the key (Shades of Gray, power 6, Newton on the two axes) on inverted negatives? FFCC read on the corrected key's pixels beats the corrected key on the billiard and the nights, ties it on daylight; FFCC alone and the vision model do not. Nothing here is merged.

## Candidates

- **FFCC** (Barron and Tsai, CVPR 2017), written from the paper: two log-chroma histograms (pixels and their 3 × 3 local absolute deviation) on a 64 × 64 torus, a learned filter pair and bias, the light the softmax's circular mean. Inference in plain Rust, no dependency (`crates/oni-app/examples/ffcc_probe/ffcc.rs`, its own 64-point FFT). It reads the positive the key reads (the pure inversion before the curves, linear Rec. 2020), converted to the camera space it learned in, and the key's own Newton brings its light onto grey.
- **A local vision model** through Ollama 0.24 (llama.cpp's engine, Metal): Qwen2.5-VL 3B and Moondream 2, asked for Temperature and Tint directly, and for the box of something neutral, which the key's Newton then greys.

## Licences

- FFCC code (github.com/google/ffcc): Apache-2.0, archived 2022, no trained model published. The prototype copies none of it.
- Training data: Cube++ / SimpleCube++ (Ershov et al. 2020, Zenodo record 4153431): CC BY 4.0, commercial use and derived models allowed with attribution. 2,234 Canon 550D / 600D frames with a SpyderCube's light; mostly outdoor daylight (1,255 natural, 89 artificial, 3 night).
- Qwen2.5-VL 3B: Qwen Research Licence, non-commercial (the 7B is Apache-2.0). Moondream 2, SmolVLM2: Apache-2.0.

## FFCC on Cube++ (448 test frames, camera space, angular error in degrees)

| | mean | median | worst 25 % |
|---|---|---|---|
| FFCC, two channels | 1.66 | 0.84 | 4.51 |
| FFCC, pixels only | 1.73 | 0.88 | 4.74 |
| Shades of Gray p6 (the key's estimator) | 3.38 | 1.56 | 9.35 |
| Grey World | 3.49 | 2.23 | 8.46 |

A first model trained in linear Rec. 2020 failed on ONI's positives: saturated colours left the torus's 2.5-unit window and wrapped (90 % of the billiard's pixels, 68 to 78 % of the night frames'), the blue cloth read as a warm lamp. Trained in the camera's own space with a 3.2-unit window, no frame wraps but the billiard.

## On ONI's positives

Reference: Rémi's hand balance on P1073620 (the only correct one he made); elsewhere the filters that grey hand-marked real neutrals (`neutrals.txt`: a white tuk-tuk and asphalt, a steel intercom, a white kiosk column, a white crosswalk, lobby tiles and wall, white steps and fence), by the same Newton. Distance in slider units, √(ΔT² + ΔN²).

| | billiard | day (4) | night (2) | all |
|---|---|---|---|---|
| original key (Shades of Gray p6, every printable pixel) | 0.42 (T +0.61, N −0.17) | 0.21 | 0.17 | 0.23 |
| corrected key (922a6d4b, #4804: pixels at most 5:1 between channels) | 0.84 (T −0.24, N +0.41) | 0.20 | 1.24 | 0.59 |
| FFCC on every printable pixel | 1.53 (T +2.00, N −0.34) | 0.19 | 0.27 | 0.40 |
| FFCC on the corrected key's pixels | 0.52 (T +0.09, N +0.37) | 0.19 | 0.28 | 0.26 |
| Qwen2.5-VL 3B, its box greyed | 0.20 (T +0.79, N +0.21) | 0.36 | 0.98 | 0.52 |
| no balance | 0.64 | 0.45 | 2.18 | 0.97 |

Rémi's balance on the billiard: T +0.59, N +0.25.

- FFCC alone reads the blue cloth as a blue light and warms the frame to the slider's stop: Cube++ holds no frame dominated by one saturated surface. Read on the corrected key's pixels, the cloth leaves its histogram and the billiard turns magenta as Rémi's does, too cool by 0.5.
- The corrected key keeps both night frames nearly as shot (T +0.17 and −1.94): its pixels at zero filters are mostly past 5:1 under sodium light. FFCC on the same pixels greys the nights' real neutrals.
- Qwen2.5-VL answered Temperature 0, Tint 0 on all seven frames. Its boxes are mostly invented ("white ball" in an empty corner); on the billiard it boxed the cue ball, hence its billiard score, by chance. Moondream returned unusable text.
- The night frames' neutrals need the Temperature past its −2 stop.

## Cost

- FFCC: 49 KB model; 6 to 8.5 ms an estimate on one M2 Max core (480 × 319 raster, optimised build); a press takes 7 to 24 renders through the Newton (200 to 700 ms in a debug build, its measuring copy made; the corrected key 20 to 140 ms on the same copy). Rust only, so Mac and Windows alike; a WGSL histogram pass is possible but not needed. The Rust inference matches the numpy one to four decimals.
- Qwen2.5-VL 3B: 3.2 GB, 0.6 to 2.3 s an image warm, 27 s cold, an engine (llama.cpp: Metal, Vulkan or CPU on Windows), non-commercial weights. Moondream 1.7 GB.

## Recommendation

FFCC on the corrected key's pixels beats the corrected key on the billiard (0.52 against 0.84) and on the nights' real neutrals (0.28 against 1.24), and ties it on daylight (0.19 against 0.20); the original key stays nearer the billiard by distance (0.42), its Tint the wrong way. The vision model does not ship: no answer of its own, 3.2 GB, an engine, non-commercial weights. Whether FFCC replaces the estimator is Rémi's call on the board; if it does, it plugs into `oni_measure::key::filters` as the read of the Newton on `Reader::balance_raster`, its model (49 KB) built into the binary, Cube++ credited (CC BY 4.0).

Board: `ffcc-planche-2026-11-29.jpg` in the sessions' notes folder (not committed: the photos are private).

## In the app (2026-11-29, #4952)

Rémi adopted FFCC on the corrected key's pixels: AUTO lays its correction at Auto White Balance Strength 100 %, AUTO SOFT at 50 %. The model is `crates/oni-measure/models/ffcc-cube.bin`, `ffcc_train.py`'s `ffcc_cam.bin`.

- Read once and corrected in one go, as FFCC is used on cameras, it under-corrects ONI's positives: its prior holds each reading short of the cast (billiard T +0.01, N +0.07; nights 1.4 to 2.6 off). The key's walk makes up for it, reading FFCC again at each step until it reads grey.
- Its long steps reached filters where no witness was left, and the whole press read nothing (two of the six Roll #8 frames of the window check). Each step is now halved until the frame reads there and lies nearer grey.
- On canvas 6c263474, distance to the reference: billiard 0.49 (T +0.11, N +0.32, Rémi +0.59, +0.25); daylight 0.12, 0.14, 0.24, 0.13; night P1073625 0.09. P1073628 stays as shot (2.84 off): FFCC reads its light near neutral at no filter and no step reads nearer grey.
- Cost: 49 KB in the binary, 6 to 8.5 ms an estimate on one M2 Max core; a press about 0.5 s on the measuring copy in a debug build.

## The night left as shot, then cooled (2026-11-29, #4953)

- P1073628 stayed as shot: at no filter almost every sodium-lit pixel lies past five to one, so the witnesses were the few white-lit ones, which FFCC reads near grey (19,000 of 153,000 pixels). Cooling first turned those blue before the lamp-lit ones joined, so a walk keeping only steps nearer grey stayed at zero. Mapped over Temperature and Tint, FFCC reads it grey at T −2.5, N +1.0 (140,000 witnesses), where its real neutrals are grey (T −2.61, N +1.12).
- A witness is now a pixel within five to one of grey or within 0.8 in log chroma of a light on the Planckian locus, 1667 K to 25000 K: a grey under a sodium lamp shows the light, the felt, past any sky, does not. Five to one stays: a frame with a strong green or magenta cast has no pixel near the locus. The walk keeps the point it read nearest grey, a step halved only where the frame reads nothing.
- On canvas 6c263474, distance to the reference: billiard 0.51 (T +0.09, N +0.32); nights P1073628 0.13 (T −2.50, N +1.06), P1073625 0.32 (T −2.50, N +0.88); daylight 0.12, 0.14, 0.24, 0.13.

## The select (2026-11-29, #4954)

The two keys became one select, Auto White Balance, as Rémi asked: Auto Neutral lays the correction at Strength 100 %, Auto Natural at 50 %, Auto Warm and Auto Cold lay Auto Neutral with Temperature moved `oni_core::balance::WARMTH` (0.5 EV) either way, part of the correction that Strength doses. On the billiard Auto Warm lands at T +0.59, N +0.32, 0.08 from Rémi's own balance.

## Manual (2026-11-29, #4956)

The select shows the choice that laid the photo's balance, kept with the photo (`balanceMode`, sidecar format 88), and Manual once a hand moves Temperature, Tint or a C, M or Y filter, a paste lays another photo's filters, or the filters are no longer exactly what the choice laid at the photo's Balance strength (`PipelineSettings::auto_balance_mode`). Picking Manual moves no value. An older photo opens on Auto Neutral where its filters are exactly its key's at its strength, Auto Natural at half, else Manual.

## The night turned magenta (2026-11-29, #4957)

- On the app's own reader, with the roll's custom flat-field mask laid, P1073628 landed at T −4, N +4, the corner of the range, as Rémi's sidecar held it: the first Newton step warmed (T +1.34, N −0.52), the second reached the corner, where 3,174 of 146,400 pixels were still witnesses; FFCC read them 0.24 from grey, nearer than the 0.49 it read unfiltered on 79,682, so the walk kept the corner. Without the mask the same walk converged, which is why the trial's board never showed it.
- The witnesses are now chosen once, on the frame unfiltered, and every step reads them: the walk can no longer win by filtering its witnesses away. The locus band and the nearest-grey walk of #4953 stay, the readings they compare being taken on the same pixels.
- Distances on the app's chain, mask laid: P1073628 T −2.37, N +1.08 (before −4.00, +4.00; its real neutrals −2.81, +1.24); P1073625 −2.50, +0.99 (neutrals −2.27, +1.01); billiard +0.05, +0.39 (Auto Warm +0.55, +0.39, 0.15 from Rémi's); daylight P1072478 −0.10, +0.10 and P1072335 +0.30, −0.15, unchanged.
