# Rolls, single photos and what is written on disk

Read before touching Prepare the Roll, a roll's or a single photo's reference, the film base, the sidecars or the dust.

- **Prepare the Roll is one step on screen, the window** (owner's calls, 2026-11-29 and 2026-12-01): no base step for any film, a slide's
  white included; the film step lives in the gallery's column on the roll the selection brings, a roll never prepared alone: the film
  type's tabs first, then stock, digitised with and flat-field, one PREPARE ROLL key across the column's foot, the bar holding no Prepare
  key. It goes on to the window, or writes a digital roll at once, no photo decoded nor read, each photo's automatic modes read as it opens;
  Back returns to the gallery, its choices kept; while a roll is prepared, the library column answers the roll. A photo of a roll never
  prepared opens nothing: from the gallery a notice says to prepare the roll first, from the editor it returns to the gallery, the photo
  selected, its column on the film step.
- **A colour roll can stand on its film with no photo read** (owner's call, 2026-12-19, the phone): `prepare_generic` lays every
  photo on the generic film, in the camera's own channels, its base picked as any roll's: the black and the green span of the C-41
  films' mean (`StockReference::generic_colour`), red at 0.778 of green and blue at 0.905, as white furniture
  under a flash reads there on one scan the owner chose: the sheets' 0.95 and 1.09 left every scan green, and a blue of 1.12,
  drawn from the sheets, yellow (owner's call, 2026-12-23, `docs/research/white-light`).
  Every named film lies on it too, Portra 800 included, whose own sheets left the same cast (owner's call, 2026-12-23), but one whose
  file states its own `proportions`: Kodak Gold 200, red at 0.98 and blue at 1.16, which the generic film prints magenta on a camera
  as on a film scanner (owner's call, 2026-12-23, on two of their scans, format 100). Naming the film brings them, no control added.
  A roll laid before takes it on its own as it is read, its base, its lights and the hand's moves kept, and nothing lays the sheets'
  spans any more (owner's call, 2026-12-23, `migrate::one_film`, format 98, then 99 with the matrix gone, then 100). The studio's Prepare still measures.
- **A colour negative is converted on what the photo itself shows** (owner's call, 2026-12-23, `frame::Whites`), four ways in the place
  of its film's proportions: Two camps (what its whites say against what its contrasts say), Three views (the contrast of layers evenly
  exposed beside them), Grand jury (every reading melted into one). Each gives red's and blue's spread over green's above the picked black
  (`oni-spreads`, twenty readings, half a second a photo on software), the photo reaching its own light. No other photo, no preset
  fitted on photos, no white balance: a coloured light moves a layer, the film and the scanner stretch it, and only the stretch is undone.
  The port says what the owner judged on 222 pictures: a median 0.0009 to 0.003 apart in natural log. The fourth way stays, each
  channel on its own extremes. A roll laid before on its film keeps its picture and that choice until a hand leaves it (format 102);
  black and white keeps its film's spans and its extremes.
- **Straightened, the fourth reading, is where a new roll or photo rests** (owner's call, 2026-12-24, on real scans alone,
  `Method::Straightened`); one laid before keeps its own, Two camps most often. A layer the light starves lies
  in its film's toe, where it moves less than it should, and reads as a short one. The toe is undone (`D + 0.1 ln(1 − exp(−D / 0.1))`) before
  the contrasts are read, the whites read on the film as it is; the readings are melted layer by layer, and none leans on a simulated
  film. Fourteen of the page's fifteen: the thread through the patches is left out, as it lands elsewhere when its patches start elsewhere
  (two draws move the answer by up to 0.19 in natural log), and the answer is no further from the page's without it. On its 137 real scans
  the port stands a median 0.001 from the page less that thread, 0.0055 from the page. A roll or a photo read before format 107 lacks it
  and is read again once put there, its picture untouched until then (`Spreads::holds`).
- **A roll is converted photo by photo first, its black alone shared; read together on a hand's word** (owner's call, 2026-12-23,
  `Core::measure_roll`): each reading takes its median over the roll before they are combined (`oni_spreads::over_roll`), and the roll
  shares those proportions, each photo still reaching its own light, so no photo darkens as its roll is read. They are read over the
  roll's black: a base picked since is laid at once on those it had, its photos read again behind the hand, and what they say lands with no
  step of its own (`roll::together`, 2026-12-24), an export waiting for it. Over 74 photos of two films
  the badly read ones go from 30 % off to 5 %, and twelve photos are enough. The reference keeps both what the roll says (`lights`, `spreads`) and what the
  photo says alone (`own`), so a photo is put back on its own (`alone`, `Core::set_linked`), or tied again, reading nothing. On its extremes
  or its film a roll read together shares its lights, as before.
- **A photo's own reading is made behind the hand** (`roll/own.rs`, `behind::Task::Own`): before it is shown, else in the background, kept with
  the measure's copies; a black picked anew asks for it again, since the readings stand on it. The film a hand aims at is read over once
  it has stood there 120 ms (`behind::Task::Aimed`), so the pick lays what is already read: 10 to 25 ms for 970 on the bench. What is read
  behind waits for the hand to rest and keeps its decode for the photo's opening.
- **A reference's whites are a function of what was read, never of the whites already laid** (`oni_measure::span::placed`): its black,
  its film's spans (`film`), what the roll and the photo itself read (`lights`, `spreads`, `own`) and the choice. A width read back off a window a pick had already moved would
  narrow it at each change, until no pick could bring the photo back.
- **The measuring window is found on the scan by small networks** (owner's call, 2026-12-22, the phone; rebuilt 2026-12-24 on the owner's
  ask that the frame lie on the picture's edges; `prepare::window_found`): the first reads the file's preview brought to 192 pixels and
  says about where each side lies, two sets of its weights voting together since each errs on other scans; the second reads a band laid along each side of the preview at 640 pixels and puts the side on its
  edge. Their weights, 710 kB, are files beside the code (`whole.bin`, `whole-again.bin`, `band.bin`), trained on drawn scans alone, laid round
  photographs of Open Images (CC BY 2.0): holders, perforations,
  neighbours, straight lines of the scene that are no edge, in colour, black and white and slides alike. A scan cropped to its picture is
  its own window. No library runs them, a forward pass of 200 lines does. On 196 real scans, 111 of them kept from
  whoever made the methods and used only to choose between what they made, so a little flattering:

  | On those 111 | Before | Now | Now, their format told |
  |---|---|---|---|
  | The rectangle read, 8 % in, wholly in the picture | 60 % | 96 % | 99 % |
  | Its four sides within 1 % of the picture's | 0 % | 76 % | 83 % |

  The last column is over the 88 of the 111 whose format is known: 97 % and 77 % without it. What still fails: two half frames read as one,
  a line of the scene taken for a side, the bare film beside a picture in a tight holder taken in. A longer training on harder drawn scans alone did worse
  on the real ones than the weights before it: drawn scans never choose the weights.
- **A roll puts right the photo it disagrees with** (2026-12-24, `window_found::agree`): one camera and one holder give one size of picture,
  so once three of its photos are read, a length one photo alone gives is put to the one most give, from the side it read right. On a roll of
  21 frames the four sides within 1 % go from 33 % to 86 %, its night scenes melting into the bare film. A length that makes a camera's frame with the other is heard louder, or the
  holder's opening, taken for the picture on many dark photos, would win the vote. A photo asks only what is already read of the others, never a reading of them, and each
  reading is kept with the measure's copies, on the file, the format told and the finding's own code and weights; the whole roll is read
  before it is written or measured together (`Scanned::windows`), so every window of it is agreed on then.
- **A window is laid as a photo of a film opens with none** (`Core::open_photo`), no undo step, and one drawn by hand is never moved. A roll's is
  the one nine in ten of its photos hold (`Core::found_window`), proposed before its measure.
- **The film's format may be said before a roll is prepared** (owner's offer, 2026-12-24, `Core::set_format`): full frame, half frame, 6x4.5,
  6x6, 6x7, 6x9, panoramic, the camera's gate in millimetres; none said, each picture is found by itself. It holds for the open roll alone
  and is not written beside its photos; the windows already laid stay.
- **The measuring window is laid on the picture's edges, and read 8 % inside them on every side** (owner's ask, 2026-12-24:
  "a safety margin, so the work is only to lay the frame on the photo's edges"). The margin has one place,
  `geometry::MEASURE_MARGIN`, taken by `Geometry::read_in_crop`: the lights, the spreads, the automatic keys and the histogram all read
  through it, on the phone and the desktop, and both draw a fainter line round what is read. A sheet's cells, cut by their own grid, are
  read whole. Format 106 widens an older window so it reads the same film as before (one near the scan's edge stops there and reads up to
  8 % less); nothing else in the file moves, no kept light, white or balance. `.oni-prepare.json` goes to 4 the same way.
  Measured on 17 real RAWs laid in a drawn border (1 % of bare film, then the holder), against the frame well laid and read 8 % in,
  the middle photo's error:

  | Frame too wide by | Read in by | Black | Lights | Widths, one shot | Widths, full shot |
  |---|---|---|---|---|---|
  | 0 % | 0, 4, 12 % | 0.00 D | 0.01 to 0.03 D | 0.4 to 1.8 % | under 1 % |
  | 3 % | 0 % | 0.23 D | 1.8 D | 23 to 24 % | 21 % |
  | 3 % | 4, 8, 12 % | 0.00 D | 0.01 to 0.03 D | 0.5 to 1.5 % | 0.2 to 1.2 % |
  | 5 % | 0 % | 0.23 D | 1.8 D | 22 to 26 % | 16 to 22 % |
  | 5 % | 4 % | 0.23 D | 0.02 D | 1.3 to 2.7 % | 0.7 to 1.1 % |
  | 5 % | 8, 12 % | 0.00 D | 0.00 to 0.03 D | 0.4 to 1.2 % | 0.1 to 0.7 % |

  8 % a side holds a frame up to 9.5 % too wide on each side; 8 % in all, 4 a side, gives way past 4.3 %, the bare film then read as the
  photo's black. A single photo may still turn on what lies in the margin: the worst of the seventeen moves by 0.25 D in its lights and
  13 % in its widths between no margin and 8 %, the frame well laid; its roll read together moves by under 1 %.
- **A hidden file is no photo** (`roll::is_photo`): a Mac lays a `._` twin of each file on a card, of a photo's name and holding none.
- **A photo's own lights are read clear of its holder** (2026-12-22): a window over the whole scan counted the holder, opaque, as the
  photo's lights: every white at the axis' end, a black picture, both conversions alike. None is written but a drawn or a found one.
- **A window moved on the open photo** (`Core::set_window`) reads again what was read through the last one, in one undo step: a single
  photo's lights and whites, and each automatic key that stands. A measured roll's lights are combined again with that photo's, on every
  photo of it (2026-12-23); a roll never measured is read by no window.
- **A photo is measured as it is decoded, asked or not** (owner's ask, 2026-12-23, the phone): its first decode leaves a copy reduced to the
  measure's 1400 pixels (`render::copies`, 8 MB in half floats, 600 MB at most), its tails and median are read on it in its own window and
  kept beside it (`prepare::lights`) under a print of its file, its framing, its window and the reading's code, never its look nor its roll.
  A roll is then measured from what its photos said, with no matrix as they are decoded, and a tile is drawn again from the copy. It lies in the
  app's cache, not in the sidecar: it is remade from the photo, and a sidecar would travel with a reading another code made.
  Twelve 47 MP photos on software rendering: 24.8 s before, 0.02 s once drawn, 2.6 s from the copies alone, the roll's ends within 0.002.
- **A roll is decoded while its film is chosen** (owner's ask, 2026-12-23, the phone): `Core::prepare_ahead` makes the copies the Prepare
  will read, on the reading it will lay, one photo at a time behind any decode a hand waits on (`behind.rs`), each kept on disk and none in
  memory. A photo two threads ask is decoded by the first alone. The photo the roll opens on keeps its opening's decode as well, and a
  tile no longer waits for its photo's lights, read behind it. Another roll opened calls it off; leaving Prepare does not.
  Twelve 47 MP photos with no copy yet, on software rendering: 12 s of tiles before, 2 s once read ahead, no more memory at the peak.
- **One measure serves every way**: `measure_roll` reads a prepared roll's lights, each photo in its own window, never one shared: a
  window misplaced on one photo is one voice in the median. It leaves its base, its decode and its photos' edits; `set_whites` then turns
  the roll any way, reading nothing, and `whites_picture` draws the open photo on any of them, laying nothing. The hand's own moves
  (black, stretch, gains) are kept as moves off the reference, whatever becomes of it (`oni_core::balance::carried`), and a pick on one
  photo carries nothing of it to the others.
- **No negative goes through a colour matrix, and no switch offers one** (owner's call, 2026-12-23): it bent an orange negative's
  tints, and a body's own rendering is its own. A roll or a photo laid through one is read off it (`migrate::own_channels`, format 99):
  the pick it once had in the own channels, else its base and its lights carried back through the matrix read off its RAW's header, the
  hand's stretch kept; a file away waits, as stored. A roll an older Mac measured through one keeps its picture until measured again.
- **No reference carries a gain** (owner's call, 2026-12-20): a gain is a translation the black follows, so it is folded into the black
  and Prepare moves no channel onto another's.
- **A roll's scans are evened out on their own exposures** (owner's ask, 2026-12-24, `prepare::captures`): Prepare writes on each photo its
  stops off the settings most of the roll shares (`captureStops`), so one black lies on every photo's bare film. A RAW's shutter, aperture and
  ISO are read by LibRaw, whatever place its maker keeps them in (a Lumix's ISO lies out of its EXIF), then by its first directory, where
  Android writes a DNG's. A lens that tells no aperture leaves the shutter and the ISO. A photo added later is evened out with the roll it joins. A
  roll prepared before keeps what it stands on until it is prepared again. One frame of a real roll at half its counts and half its
  shutter: 72 levels off its twin before, 0.1 after.
- **An ISO counts for what the decode gives, not for its name**: a Lumix S1R writes ISO 50 as ISO 100 at half the counts under half the
  white level, so both decode alike and no stop parts them (`CaptureExposure::reach`). A body that writes its lowest, extended ISO with the
  counts and the white of the one above says so nowhere: a roll mixing the two on such a body is evened a stop too far.
- **Single photos stand on no roll** (owner's call, 2026-12-20, the phone): `open_photos` keeps them listed in a folder of the app's own,
  their sidecars there and never beside the photo (`sidecar::keep_apart`), a roll's photo among them keeping one in each place, its roll opened again reading its own (`keep_beside`); each is laid on its own generic reference, colour or black and
  white as its embedded preview's hues spread, a colour one under no orange mask a digital photo shot on the neutral film
  (`prepare::film_read`); `set_stock` lays one stock's reference or virtual film on it, its base kept, and `set_film` reads it again
  as another type where its picture misread it. Its lights are its own until `read_together` reads it with other photos of its roll,
  each then keeping its own base on the reach of them all. A photo whose file is away stays on the list, left out of what opens.
- **A photo alone tells its film by where the orange lies** (2026-12-24, `prepare::film_read`): a colour negative is orange everywhere, its
  brightest film and its least orange tenth included, where a sunset keeps a light or a shadow off it. Two things hid it: a white balance
  picked on the film, which makes the preview neutral, so a RAW whose as-shot balance lifts blue over red past 1.5 in log against its camera's
  daylight is a negative at once; and the lamp seen through the perforations or beside the film, left out with its glow. A file other than a RAW is
  read in the colours it shows (`preview::as_shown`), its bare channels making any warm photo orange. Judged on real files, before then after:
  colour negatives in RAW 74 then 80 of 80, off film archives 149 then 168 of 174, off the web in JPEG 26 then 25 of 41; black and white 64 then 73 of
  90; digital RAWs 189 then 191 of 198, digital JPEGs 2259 then 2325 of 2500. Still misread: a holder or a table filling the picture, a
  black and white film tinted by its lamp, a linear scan read in a scanner's own channels, a photo orange all over. The type is one tap to change.
- **A roll's film base is picked in the editor or skipped** (owner's call, 2026-11-29): a negative roll prepared waits on its bare film,
  PICK FILM BASE armed by its keycap, the line above the loupe saying what to do; Skip beside it lets the roll go on with the blacks its
  frames read, its film's own where none was read, written on every frame so no photo asks again, the pick still offered in its block.
- **On the phone the film base is found with no hand** (owner's ask, 2026-12-24; `oni_measure::bare_film`, `prepare::bare_film`): Prepare reads six
  photos spread over the roll on their reduced copies, a photo alone is read as it opens. Sure, the black is laid by the pick's own disc at the
  point found, so a pick there lays the same; unsure, the photo waits on the hand as before, the point already standing on the best guess
  (`Photo.base_shown`). Two readings: the lightest flat tone that most photos share round their pictures, the lamp set aside by the orange mask's
  step (`tones`), and a flat band outside straight sides (`sides`), alone trusted on a silver film, whose lamp has no colour to tell it by.
  Two photos sure of different tones, or a point whose own disc misses the tone found, leave the roll to the hand.
  Judged on 414 real scans, the truth picked by eye, 211 of them kept apart until the end: a photo alone showing its base is sure 74 times in 103
  on those, none past 0.06 of density, 72 within 0.03; rolls lit alike were found on every draw of six photos; none of 198 scans showing no base was
  sure. Left to the hand: rolls whose files tell no exposure while it varies, most lone black and white scans, scans cut to their picture.
  Dropped: a learned reader, no better than these rules; the measuring window; the roll's shadow floor on cut scans, sure on 3 rolls of 19 for a
  read of every photo; the gap between frames, which a door's jambs drew. Known miss: a paper print's negative copy, its white border taken for film.
- **The found base withstands an attack** (2026-12-24): the same scans cut, turned and darkened, some 1,800 draws. A lamp is told from film by the
  orange mask alone, so a colour film showing a hole and no mask is never sure, nor a tone the lamp's own fall-off reaches, nor a band under 60 rows.
  Both readings agreeing on a tone that stands clear of the lamp is sure. Lone colour photos showing their base: 223 sure in 258, turned or not; on every draw
  of a whole roll the point stood on the base, sure or not. Still wrong and sure: 3 cut scans, 0.09 to 0.13 of density off, and the paper print's copy.
- **The point stands where the photo on screen holds the black it wears** (`Core::find_base`), looked for by its tone on that very photo, so
  never the place of another photo's pick; kept beside the base it was read on, an undo or another pick drops it. None on a photo that shows no bare film.
- **On the phone a folder is one roll, and one black holds for all of it** (owner's call, 2026-12-23): a pick, a conversion or a film chosen
  lands on every prepared photo of the folder of the open one's type, whatever reference each was left on (`store::Reach::Frames`), so one
  pick brings back together photos left on different blacks. A photo opened alone keeps its own; the desktop goes by the reference.
- **A scan of several pictures stands as as many photos, on the phone** (owner's call, 2026-12-24): each is a small file, `<scan>-<n>.oniframe`,
  beside the sidecars, naming its scan and the part it takes (`oni_settings::cut`). Every reader opens it as a photo and is given that part of
  the scan's own decode (`oni_decode::cut`); the scan is never copied nor rewritten, and leaves the roll while a cut of it stands. Cut again,
  a picture lying over most of one before keeps its file, so its settings. The desktop lists none of them yet: it shows the whole scan.
- **The engine says what it does while a hand waits** (owner's ask, 2026-12-24, the phone): `Core::doing` names the step under way, read
  without a lock on the roll, and counts it where it goes over several photos. The latest work alone holds the word (`counter::Acting`), so an
  open overtaken by the next never silences it. `progress` stays the count of a Prepare or an export.
  An opening is `Waiting` until the disk lists the folder, then counts each photo once its sidecar and its header are read, which the
  screen's later `frame_sizes` finds kept. One photo read tells the `share` of its file come from the disk (`decode-and-balance.md`).
- **On the phone a choice is seen on the open photo before it is laid** (owner's call, 2026-12-25): `Core::film_picture`, `mirror_picture` and
  `choice_picture` draw it as the choice would leave it and lay nothing. A type is read the way `set_film` reads it, a digital one off its own
  decode; a picture gives way to a photo asked after it, and never holds the roll while it decodes.
- **Strips are found on the embedded preview** (`prepare::strips`), never on a decode, by the bare film between pictures, its scans' formats read together:
  of 168 borrowed scans of one picture, 167 stayed whole and the other does show two; of 28 strips, 19 were given the right count and 15 every
  edge within 5 %. So the hand always sees the parting before a file is written. Nothing is straightened: a leaning strip's pictures are drawn in to stay
  on the picture. A flat-field shot for the whole scan does not fit a cut, and a tight one leaves little bare film to pick the base on.
- **The sidecar format is ONI's to change** (`oni-frame`, plain `serde_json` of `oni_settings::document`): every older file migrates on its
  own (`oni_settings::migrate`, the launch's sweep or its first read), never lost; an older build opens it read-only.
- **A crop, an angle and a turn stay on what they were laid on** (2026-12-27): a turn carries the crop and the measuring window the way the
  screen shows it, mirrored or not, and stands a locked ratio the other way up, so it cuts nothing; a mirror takes the angle to its other side.
- **The phone crops the photo whole as the screen turns it** (`oni-mobile-ffi`'s `crop.rs`): `Core::whole_picture` draws it straight, uncropped and
  bare of the film a digital photo has round it (owner's call), `Core::crop` lays quarters, angle, frame and format in one step. 16:9 and the photo's own shape
  are no ratio the sidecar locks: the frame's shape tells them when the tool opens again, so the format stays as it was.
- **A dust stroke is kept on the scan, not on the frame** (sidecar format 21): the corrections are laid before the crop,
  turns and angle, so no framing moves them.
- **A dust patch lies on the decoded scan**, before the capture's exposure and the flat-field, and its file names the
  file's reading alone (`Reading::stamp`): a gain slider never drops or re-heals a patch, which takes the gain of where it lies.
- **On the phone the dust is a tool on the photo, with no Sensitivity** (2026-12-24): it proposes what `dust::proposed` finds, so
  only a speck whose steepest edge makes 3 times those of the 40 pixels around it. On five of the owner's RAWs it kept 41 of the
  specks read, nearly all dust, and dropped spokes, grass and chrome; what it leaves out a tap finds (`dust::touched`), dark or light.
  Nothing is healed until the hand agrees (owner's call, 2026-12-25): what it agrees to is one undo step, each tap or stroke is its own
  however soon it follows another (`EditorStore::part`), where notches of one setting within 0.4 s are one. A tap where nothing stands
  heals nothing and says so. A defect given back is given back whole, with the parts its gesture laid touching it.
- **The phone's search reads the photo in bands** (2026-12-25), to say how far it is and hand each defect over as it is found. A defect is
  judged in the band that has read all around it, so what is found is what one whole reading finds: the same on 14 of the owner's RAWs. A tool put down ends it at the next band.
- **The patches of what is found are cut ahead**, while the hand looks, so agreeing shows them at once; none enters the sidecar before.
- **The phone's patches are cut on the half decode** (2026-12-24), 0.2 s against 4 to 7 s for the whole one, on a thread of their own, the photo
  drawn without a patch until it lands: no frame waits on a search. Each is written in a file of its own (`-h2.reduced.tiff`), which says
  the scale it was cut at and the place it was copied from. An export cuts the whole decode's patch from that same place, so what is seen is what is written.
