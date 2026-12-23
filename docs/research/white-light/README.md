# A colour negative's proportions on a camera scan under white light

The generic colour negative averaged nine data sheets read in Status M, a laboratory densitometer's bands: along a grey, red stands at 0.95 of green's density and blue at 1.09. A camera reads the same dyes otherwise, and on the sheets' spans its scans print green.

| Proportions over green | Red | Blue |
|---|---|---|
| The nine sheets' mean, Status M | 0.95 | 1.09 |
| OptiScan 135's Gold 200 (NordicLab, MIT), fitted on a Plustek 135's scans | 0.90 | 1.19 |
| Gold 200 drawn on a camera under a white LED (`ratios.py`) | 0.79 to 0.81 | 1.12 to 1.13 |
| **White furniture under a flash, one real scan, through the camera's matrix** | 0.783 | 0.86 |
| The same furniture in the camera's own channels, computed | 0.778 | 0.905 |
| The generic film ONI ships, no matrix | 0.778 | 0.905 |
| Gold 200 as ONI ships it, no matrix | 0.98 | 1.16 |

## What was measured

The owner chose the photo (owner's call, 2026-12-23): white furniture under a flash at night, on a full-frame camera under a white LED of CRI 95 near 6000 K, the camera's matrix on, printed on 0.783 and 1.12 with the white balance as shot. The print, a capture of the screen, was taken back through the tone curve to each channel's density over its bare film. Printed on 0.86, the furniture goes from 243, 241, 208 to 241, 241, 241 of 255.

A portrait of the same setup, kept out of the profile, reads near it: a white wall in daylight 0.76 to 0.79 of red and 0.81 to 0.88 of blue, a white cotton 0.80 to 0.82 and 0.89 to 0.95.

The matrix table of its camera, laid on the portrait's print with the matrix off, gives the print with it on to 0.002 of the window: the matrix is laid as it should be. It leaves a neutral where it was, within 2 %, and moves colours away from it by a quarter: it deepens a cast and makes none.

A blue of 1.12 shipped on drawn figures and printed every scan yellow: `ratios.py` reads the sheets' dyes through channels and a light nobody measured. It had red right.

## Without the matrix

The owner took the matrix off every negative (owner's call, 2026-12-23), so the profile is read in the camera's own channels: the proportions which, on the portrait's fitted bare film and through that camera's table, give 0.783 and 0.86. They move by less than 0.01 over a bare film a fifth redder or bluer and between densities of 0.4 and 0.8. The portrait, captured both ways, moves alike: red 0.793 to 0.783, blue 0.883 to 0.921. The furniture itself was not captured with the matrix off.

What the table of that 47 MP body does, against LibRaw's for fourteen others (Panasonic, Nikon, Sony, Canon), a neutral being left alone by each:

| A tint's distance from grey, out over in | That body | The others |
|---|---|---|
| Magenta or green | 1.04 | 1.30 to 1.69 |
| Red against green | 0.81 | 0.91 to 1.17 |
| Blue against green | 1.23 | 1.48 to 1.98 |

So it holds no correction of a magenta sensor: it is the mildest of the fifteen, and softens red alone. On orange film every table takes a share of green off blue, which is what deepens a cast there. Each body's own channels then differ: drawn back through their tables, the same grey asks 2 to 8 % more red and 2 to 6 % more blue than that body's, a cast the white balance takes. Digital photos keep the matrix: without it a colour chart lands 4.7 to 6.6 of ΔE2000 away on average, a fifth duller on most bodies, against 0.3 to 1.3 through it.

## Gold 200 on its own

The generic film prints Gold 200 magenta, on the owner's camera and, they report, on a Plustek film scanner, while Portra 800 and Candido 400 print clean on it: the film parts them, not the scan. Two RAWs read in the camera's own channels, each over its own bare film, place their whites at 0.967 and 1.22 (white cotton in a street) and 1.017 and 1.113 (a landscape, whose film the owner once doubted). 0.98 and 1.16, between the two, prints both without the cast, judged by the owner on the engine's own renders (owner's call, 2026-12-23). NordicLab's 0.90 and 1.19 leans the same way. It turns the white furniture above green, so it stays on Gold 200 alone. A third Gold 200 scan, off the film scanner, is still to be read.

## Whether one proportion a channel is the right model

- **Through that camera's matrix a grey keeps its proportion**: the matrix laid on a drawn grey moves blue from 0.861 to 0.857 between a density of 0.05 and 1.6, and red from 0.788 to 0.775.
- **An offset over the bare film gains nothing**: a line through the white places of both photos leaves as much scatter as a proportion (blue 0.018 either way, its offset 0.015). No dark grey was read, so the shadows are not proven.
- **A blue near zero is no trouble on a grey**: blue stays the least dense of the three. It falls to nothing or under on that camera only where blue stands 0.78 denser than green, a vivid blue subject; other bodies' tables put that between 0.30 and 0.67. The pedestal and the guard hold the logarithm, and blue prints at its full.
- **A shorter blue costs**: the same scan's blue noise shows 1.3 times what it did on 1.12, and vivid blues reach their full sooner.

## Limits

- One photo, one camera and one light. The profile is one for every body, read in its own channels, but no measure says yet how another body reads on it. Rolls measured before, on a Nikon and on other lights, stood near 0.87 and 1.2 to 1.3 on their extremes, a reading of the lights of a roll and of an earlier decode, not of a white place.
- NordicLab's own two frames of Gold 200, read against a Frontier's greys, part by 8 % on blue: one photo says no better.
- A film scanner reads otherwise: Stretch brings it back.
- A sounder reference is one roll scanned by a laboratory and on the camera, the laboratory's greys read on both.
