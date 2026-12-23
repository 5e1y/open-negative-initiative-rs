# A colour negative's proportions on a camera scan under white light

The generic colour negative averaged nine data sheets read in Status M, a laboratory densitometer's bands: along a grey, red stands at 0.95 of green's density and blue at 1.09. A camera reads the same dyes otherwise, and on the sheets' spans its scans print green.

| Proportions over green | Red | Blue |
|---|---|---|
| The nine sheets' mean, Status M | 0.95 | 1.09 |
| OptiScan 135's Gold 200 (NordicLab, MIT), fitted on a Plustek 135's scans | 0.90 | 1.19 |
| Gold 200 drawn on a camera under a white LED (`ratios.py`) | 0.79 to 0.81 | 1.12 to 1.13 |
| **Neutral places of real scans, through the camera's matrix** | 0.76 to 0.82 | 0.84 to 0.95 |
| The generic film ONI ships | 0.783 | 0.88 |

## What was measured

Two scans of the owner's, of two scenes under two lights, on a full-frame camera under a white LED of CRI 95 near 6000 K, the camera's matrix on, printed on 0.783 and 1.12 with the white balance as shot. The print was taken back through the tone curve to each channel's density over its bare film.

| Place that is white or grey | Red | Blue |
|---|---|---|
| A white wall in daylight, five places | 0.76 to 0.79 | 0.84 to 0.88 |
| A white cotton in daylight, four places | 0.80 to 0.82 | 0.89 to 0.95 |
| White furniture under a flash at night, nine places | 0.77 to 0.80 | 0.85 to 0.88 |

The first scan was also printed with the matrix off. The matrix table of its camera, laid on that print, gives the print with the matrix on to 0.002 of the window: the matrix is laid as it should be. It leaves a neutral where it was, within 2 %, and moves colours away from it by a quarter: it deepens a cast and makes none.

The drawn figures had red right and blue 27 % too long: `ratios.py` reads the sheets' dyes through channels and a light nobody measured. A blue of 1.12 shipped on them and printed every scan yellow.

## Limits

- One camera and one light. The profile is one for every body, laid after its matrix, but no measure says yet how another body reads on it. Rolls measured before, on a Nikon and on other lights, stood near 0.87 and 1.2 to 1.3 on their extremes, a reading of the lights of a roll and of an earlier decode, not of a white place: a white place on such a roll is the check to make.
- The furniture and the wall weigh most in 0.88: cotton is often whitened to shine blue in daylight, which would read as its higher blue.
- A film scanner reads otherwise: Stretch brings it back.
- A measured profile takes a bare film and greys of one roll scanned on the camera and the light themselves.
