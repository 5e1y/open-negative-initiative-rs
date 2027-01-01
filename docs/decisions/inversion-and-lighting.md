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
- **The automatic White point aims at a photo paper's white, not the screen's** (owner's ask, 2026-12-24, `auto::paper_white`): the
  photo's lights print at 90 % of the screen's light (the pick among 80, 85 and 90; a paper gives back about 80), so they keep their
  matter and the print reads less digital. One-shot readings already lay the lights on the window's white, which left the key nothing to
  do. The White point alone darkens the greys by some 0.5 stop, so an Exposure at rest is laid with it (+0.6), where a grey holds; one the
  hand set stays and the lights still land there. The reading itself (`autoWhite`, `autoWhitePoint`) stays the one onto the screen's
  white: a photo laid before the aim keeps its look as it opens, a press, a Reset or a new Prepare lays the aim. A roll or a photo laid
  with no frame read opens on it too, its lights its own.
- **On the phone every photo's automatic White point follows its film's black** (owner's ask, 2026-12-24). No light reads right before the
  base is answered, so Prepare lays the aim on an assumed reading (`auto::ASSUMED`, the lights on the window's white) and each photo then
  reads its own: the open one within the step that picks or skips the base, the others behind the hand, their tiles and exports first where
  they are asked sooner. A black, a conversion, a film or a measuring window moved reads it again (`auto::waiting`, `roll/own.rs`). It moves
  only while the White point and the Exposure are those it laid (`auto::stands`): one the hand set, or a photo laid before the aim, stays,
  and no reading is a step nor marks a photo edited. A crop, dust or a hand's levels read nothing again. Five RAWs read from −0.12 to +0.02
  where 0 was assumed, some 0.1 s each on the software GPU.
- **The vignette is Exposure on the corners** (owner's call, 2026-12-23): its stops, −8 to +8, are laid on the odds in Exposure's own pass
  and at its gain a stop (`Negative::at`), whole at the corner, falling to none toward the centre. So the corners
  lighten above 0 and darken below, the photo's black and white hold, and a light on that white stays white however far it is taken. Format
  101 turns the sign of every vignette stored before, which darkened above 0 (`migrate::exposed_corners`). A lens's optical vignetting
  stays a gain on the scene.
- **The vignette's mask is chosen: its reach and its shape** (owner's call, 2026-12-24). `vignette.reach` is the share of the way from the
  corner to the centre the fall takes, 10 to 100 %, resting at 70 %, where every vignette lay before; `vignette.circular` reads it on a true
  circle in pixels, whole at the corners too, in place of the frame's ellipse. Both wait, idle with their reason, until a vignette is laid.
  Format 108 holds them; an older file rests on what it drew.
- **A digital photo rests on lifted blacks and a round vignette** (owner's call, 2026-12-30): Black lift at 0.3 % (`Print::DIGITAL_BLACK_LIFT`),
  and a vignette once laid is a circle reaching 85 % (`Vignette::DIGITAL`), its stops still at none. A scan keeps pure black, 70 % and the
  oval. One stored before format 111 takes each value it left on the former rest there (`migrate::digital_rests`); a hand's other value stays.
- **Secret Sauce bends the shares into a dome and lays the print lower** (owner's calls, 2026-11-29): Lighting's slider from −50 to +50
  (`print.shoulder`), each window share moved |g|/50 of the way to a bend x + x³((1 − x) S(x) + W − 1), between the windows and the paper or
  the pure inversion (`kernel::shoulder`): right of rest the lights rise in a dome to a white laid down to 0.77, flat there, and the print's
  light is laid a quarter lower at +50 past the output clip as White lift lays it (`Shoulder::lowering`), so at +50 it prints as the owner's
  reference did with White lift at 25 %, on any paper; left of it the mids darken and the top steepens onto the white held. A measure
  takes none.
- **Hyper-Tone lifts the dark places and holds the light ones, their texture kept** (owner's calls, 2026-12-30, on a trial page of nine real
  scans): the Frontier's automatic dodging and burning (`print.hyperTone`, 0 to 1, `kernel::hyper_tone`), on the window's shares past
  Lighting, before the colour laws and the paper, as Fuji lays it before its colour and its paper. The shares' lightness (0.30, 0.59, 0.11)
  is read off a map of the framed photo at 320 px, blurred by 5 % of its long side, an edge holding part of its own lightness (15 on the
  page, a variance of 0.237 kept by half). The three shares then move by one gain, 2^(e / 2.2): e rises to +3 stops where the surroundings
  are black, falls to −2 where they are white, none at the photo's mean lightness held from 0.36 to 0.60, so a night stays a night. **One
  slider**, the owner's dose at its half: dark and light 50 on the page are 1.5 and 1 stop; Shadows and Highlights already part the two. The
  blur and the edge are constants. At 100 % a pale rim shows round a figure on a sky.
- **Hyper-Tone rests on none, on every photo** (owner's call, 2026-12-30): no photo changes until a hand lays it; format 112 holds it. A
  measure takes none, so no balance and no automatic point moves with it. The map is drawn off the preview on the screen and off the frame
  itself in an export: they agree within 0.004. The engine and the page agree within 3/255 on 99 % of the pixels, the skins' beige aside.
- **Hyper-Tone reads the picture alone** (owner's report, 2027-01-01: a white halo round the photo): its map is drawn inside the measuring
  window, 8 % in as every reading is, its edge carried outward; the whole frame where no window lies (a digital photo, whose Bords is laid past
  it all). Read over the whole scan, bare film was a dark place and the holder a light one: the picture paled along them, by up to 19 levels of
  255 within 2 % of its edge at 100 %, against 1 to 3 now on a plain sky. Inside the window's own edge alone, film would still lie on the
  map's edge wherever the window is a little too wide: 30 % of 53 borrowed colour scans, against 6 % read 8 % in. Past the picture's edges
  the tone fades to none over the map's blur: the film and the holder keep their tones.
- **The colours lie as a paper's dyes lay them, before the paper** (owner's call, 2026-12-28, on a trial page): a full dye holds its own
  light back, so a real paper's vivid colours stop on a plateau, and both laws act on the window's three shares, before Secret Sauce
  (`kernel::colour_sauce`). **Hue bands** (`print.hueBands`, 0 to 1) comes first: the strongest and the weakest share stay and the third
  slides between them toward the centre of its hue's family, five of them, edges and centres held, whole past a saturation of 0.6. Laid
  after the paper in Oklab at a lightness held, as it was first, it turned an orange to a pink, not a red: a pale rim between red and
  yellow. One set of families serves every paper, each printing it its own way. No family holds the skins: a beige one, centred on 0.40 of the
  shares' wheel between edges at 0.25 and 0.55, kept a face under a lamp from burning red, and the owner took it back the same day
  (2026-12-30), the beiges turning red being close to a Frontier's print. **Colour sauce** (`print.colourSauce`, 0 to 1) is Secret
  Sauce's dome on the vivid colours, not the lights: a pixel's strongest share rises then lies flat on its hue's plateau, its three
  shares moved by one gain. The plateaus are the mean of the seven data sheets' papers, read as a share of ONI Default's window with the
  weak layers at 0.1: red 0.47, yellow 0.73, green 0.40, cyan 0.62, blue 0.51, magenta 0.52. It comes in between the saturations 0.3 and
  0.7: greys, skins and grain keep their light. A law that darkened the vivid colours was refused by the owner; a dome on the saturation
  turned skins orange, or reds pink as the compression does; the dyes simulated whole tinted skins and hair.
- **Colour sauce rests on none where the paper already lays them flat** (2026-12-28): its file's `rests.sauce` is 0 on a data sheet's paper
  and on ONI 1.6 Frontier, whose dyes hold their own plateau and would darken a red twice, 1 on ONI's tones and, since 2027-01-01, on the
  Frontier SP-3000, which was judged with it whole on real scans (Claude's choice, the owner's word awaited); ONI Flat takes it whole. As the
  compression, a paper picked lays its own. Both rest so on a scanned colour negative. **On a digital photo both rest whole, always**
  (owner's call, 2026-12-30, "les deux effets de couleurs en bandes réduites au max en permanence"), whatever its paper and its film, one
  edited before included. Hue bands lay at 50 % there first: whole, they burnt a skin under a lamp red, speckled, and turned a bougainvillea
  from pink to red; a lamp's halo in the night reads a hue of 12° beside it instead of 7°, still red. A scanned slide and a black and white picture take none. A photo storing neither rests on them, so one converted before
  takes them too (owner's call, 2026-12-28); format 110 holds a hand's. As its settings do
  not move, `thumbnails::COLOURED` goes up with any change of these laws or rests, or its tile and its exported files would read as up to date. Colour compression shows only where a paper or a photo holds one.
- **A slide is read on a negative's chain, never projected** (owner's call, 2026-12-01): a scanned slide is read without inversion, each
  channel between its black, the densest its scan still resolves, and its white on the backlight at rest gains (no white is picked); the
  window's share is the sRGB code of its light, then the negatives' Lighting, read from the densest with its ends held, Tone, the finish and
  the output. Prepare lays a slide roll's black on the 2 % quantile of its slides' summed reading, the least dense of the three channels on
  all three (`SlideRoll::black`). A slide reads its ceiling as a negative does, a mosaic's 3.5 at rest. A new, prepared or reset slide rests
  on ONI Flat, every paper offered. A channel at or under the sensor's noise reads as the densest film, black.
- **A laboratory for ruined negatives, its recipes named by letters alone** (owner's call, 2026-12-24): a negative too thin, fogged or
  crossed for any conversion is drawn by one of eight ways of bringing its three layers together (`oni_rescue`), crude on purpose, A to H on
  the screen: a name after a defect promises what no one can check, so the person tries them and keeps the best picture. A the three votes of
  the conversion (`Method::Regards`), B each layer's ends, C rank for rank, D the middles and their mean departure, E the cast of the greys
  tone by tone, F the slow drift taken off, G the layer holding least over its grain drawn from the two others, H one grey. One finish, the
  same for all, measures the light, contrast and calm the picture asks for. No conversion balances; the laboratory alone may.
- **A recipe is a map drawn once on the whole scan at 900 px**, before the crop and the turns, then laid on every render before the inversion
  (`kernel::rescue`): each layer's share, and how much of the pixel's own density it keeps, so a zoom or an export shows the same picture with
  its own detail. It is written back as a density between the film's black and white, so every later setting acts on it as on a sound
  negative; the levels are read without it. The photo keeps the recipe and its amount (`rescue`, format 104). Only a negative standing on its
  bare film takes one; a black and white film is offered F and H, its layers being one. The phone alone lays it (`Prefs::laboratory`).
