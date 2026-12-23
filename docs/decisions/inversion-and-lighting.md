# The inversion, Lighting and slides

Read before touching what turns a scan into a picture: the inversion, Lighting, Secret Sauce, a slide's reading (`oni-render/src/kernel`, `oni-pipeline`).

- **The render is the pure inversion, a paper a choice laid over it** (owner's call, 2026-11-24): a negative already holds the log of the
  light, so each channel's density, read between Prepare's black on the bare film and its white on the roll's lights, is shown as it is, as
  a black and white negative's: the window's share the sRGB code of its light in the working space, no curve, and no bound but the output
  clip's, a share past either end carried on along that code (`kernel::inversion`). `print_paper` absent is ONI Flat, the pure inversion;
  every new photo, every Prepare and a Reset take ONI Default (`PaperStock::ONI_DEFAULT`), a slide ONI Flat, and a photo stored on no paper
  stays on ONI Flat to the bit. A photo of an earlier format keeps a paper only where it chose one, from format 73, and that paper still
  ships (`migrate::papers_redone`, format 84).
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
- **The vignette is Exposure on the corners** (owner's call, 2026-12-23): its stops, −8 to +8, are laid on the odds in Exposure's own pass
  and at its gain a stop (`Negative::at`), whole at the corner, falling to none 30 % of the way out, on the frame's ellipse. So the corners
  lighten above 0 and darken below, the photo's black and white hold, and a light on that white stays white however far it is taken. Format
  101 turns the sign of every vignette stored before, which darkened above 0 (`migrate::exposed_corners`). A lens's optical vignetting
  stays a gain on the scene.
- **Secret Sauce bends the shares into a dome and lays the print lower** (owner's calls, 2026-11-29): Lighting's slider from −50 to +50
  (`print.shoulder`), each window share moved |g|/50 of the way to a bend x + x³((1 − x) S(x) + W − 1), between the windows and the paper or
  the pure inversion (`kernel::shoulder`): right of rest the lights rise in a dome to a white laid down to 0.77, flat there, and the print's
  light is laid a quarter lower at +50 past the output clip as White lift lays it (`Shoulder::lowering`), so at +50 it prints as the owner's
  reference did with White lift at 25 %, on any paper; left of it the mids darken and the top steepens onto the white held. A measure
  takes none.
- **A slide is read on a negative's chain, never projected** (owner's call, 2026-12-01): a scanned slide is read without inversion, each
  channel between its black, the densest its scan still resolves, and its white on the backlight at rest gains (no white is picked); the
  window's share is the sRGB code of its light, then the negatives' Lighting, read from the densest with its ends held, Tone, the finish and
  the output. Prepare lays a slide roll's black on the 2 % quantile of its slides' summed reading, the least dense of the three channels on
  all three (`SlideRoll::black`). A slide reads its ceiling as a negative does, a mosaic's 3.5 at rest. A new, prepared or reset slide rests
  on ONI Flat, every paper offered. A channel at or under the sensor's noise reads as the densest film, black.
