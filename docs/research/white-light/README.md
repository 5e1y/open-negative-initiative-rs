# A colour negative's proportions on a camera scan under white light

The generic colour negative averages nine data sheets read in Status M, a laboratory densitometer's bands: along a grey, red stands at 0.95 of green's density and blue at 1.09. A camera's broader channels read the same dyes otherwise, red shallower and blue deeper, so on the sheets' spans red never reaches its white and the print turns cyan or green.

`ratios.py` reads the nine films' own dyes through three drawn Bayer channels under a drawn high-CRI LED near 6000 K:

| Proportions over green | Red | Blue |
|---|---|---|
| Generic colour negative, Status M | 0.95 | 1.09 |
| OptiScan 135's Gold 200 (NordicLab, MIT), fitted on a Plustek 135's scans | 0.90 | 1.19 |
| The nine films on a camera under a white LED, mean | 0.82 | 1.16 to 1.18 |
| Gold 200 alone, same reading | 0.79 to 0.81 | 1.12 to 1.13 |
| The stock ONI ships | 0.783 | 1.12 |

`generic-color-negative-white-light.json` holds 0.783 and 1.12: Stretch at red +21 % and blue -3 % over the generic film. The mean came first (red +16 %, blue -7 %); on a picture meant to be white, the owner still saw a little green on it and the nearest neutral on Gold 200's own figures. The mean is drawn off by the Fujifilm sheets, whose red stands at 0.87 where Kodak's stands at 0.79.

## Limits

- The camera's channels and the LED are drawn, not measured, and the figures shipped rest on one judgement by eye, not on a measure.
- The films spread by 0.04 in red and 0.09 in blue: Kodak's stand near 0.79 and 1.21, Fujifilm's near 0.87 and 1.07.
- The figures are the sensor's own channels; a camera's matrix moves them by about 0.02.
- A measured profile takes a bare film and greys of one roll scanned on the camera and the light themselves.
