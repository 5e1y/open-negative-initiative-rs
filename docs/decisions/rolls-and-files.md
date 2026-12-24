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
- **A colour negative is converted on what the photo itself shows** (owner's call, 2026-12-23, `frame::Whites`), three ways in the place
  of its film's proportions: Two camps (what its whites say against what its contrasts say), Three views (the contrast of layers evenly
  exposed beside them), Grand jury (every reading melted into one). Each gives red's and blue's spread over green's above the picked black
  (`oni-spreads`, twenty readings, half a second a photo on software), the photo reaching its own light. No other photo, no preset
  fitted on photos, no white balance: a coloured light moves a layer, the film and the scanner stretch it, and only the stretch is undone.
  The port says what the owner judged on 222 pictures: a median 0.0009 to 0.003 apart in natural log. The fourth way stays, each
  channel on its own extremes. A roll laid before on its film keeps its picture and that choice until a hand leaves it (format 102);
  black and white keeps its film's spans and its extremes. Two camps is where a new roll or photo rests, its best liked by the owner's hand.
- **A roll is converted photo by photo first, its black alone shared; read together on a hand's word** (owner's call, 2026-12-23,
  `Core::measure_roll`): each reading takes its median over the roll before they are combined (`oni_spreads::over_roll`), and the roll
  shares those proportions, each photo still reaching its own light, so no photo darkens as its roll is read. Over 74 photos of two films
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
- **The measuring window is found on the scan** (owner's call, 2026-12-22, the phone, `prepare::window_found`): read off the file's
  own preview at 640 pixels (some 20 ms), from each side inward past the opaque holder, then the bare film, the lightest colour three sides
  share (perforations, lighter, lie on two), to where a fifth of the side's lines turn denser on one line; the window stands a hundredth
  inside. A side as clear as the film, a night photo's, stops past its perforations. With no film's edge to find, a scan cropped to its
  picture, it stays a tenth in (`geometry::proposal`). It is laid as a photo of a film opens with none (`Core::open_photo`), no undo step, and a window
  drawn by hand is never moved. A roll's is the one nine in ten of its photos hold (`Core::found_window`), proposed before its measure.
  Over 75 real scans no window held the holder; four or five cut up to a tenth into the picture on one side, which moves no light much.
- **A 35 mm film scanned with its whole border is read by its perforations** (owner's question, 2026-12-23): a row along two facing sides
  where the lamp shows on a fifth to seven tenths of the lines, clearer in blue than the bare film. The picture starts past them by the
  film's own geometry (25.4 mm between the rows, 24 mm of picture), so no edge print nor perforation is ever in the window; the bare film
  is read there where neighbours hide it. On 90 borders laid round ten real pictures, 89 windows hold the picture alone, 22 before.
- **The window is found whatever the film's format and what stands round it** (owner's ask, 2026-12-22; `window_found::frames`): the bare
  lamp's white is left out as the holder is; the bare film may show on two facing sides alone, the film running on under the others; and
  where a scan shows a frame's neighbours, as a 6x7 on a 3:2 sensor, the clear line between two frames is its edge, taken from the middle
  out where it leaves a camera's format. A clear wall round a painting has no picture past it, so it parts nothing. With no edge at all the
  window stays inside the holder, never a share of the scan. On 2,000 drawn scans of nine formats, 1 % hold what is no picture, 66 % before.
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
- **A roll's film base is picked in the editor or skipped** (owner's call, 2026-11-29): a negative roll prepared waits on its bare film,
  PICK FILM BASE armed by its keycap, the line above the loupe saying what to do; Skip beside it lets the roll go on with the blacks its
  frames read, its film's own where none was read, written on every frame so no photo asks again, the pick still offered in its block.
- **On the phone a folder is one roll, and one black holds for all of it** (owner's call, 2026-12-23): a pick, a conversion or a film chosen
  lands on every prepared photo of the folder of the open one's type, whatever reference each was left on (`store::Reach::Frames`), so one
  pick brings back together photos left on different blacks. A photo opened alone keeps its own; the desktop goes by the reference.
- **A scan of several pictures stands as as many photos, on the phone** (owner's call, 2026-12-24): each is a small file, `<scan>-<n>.oniframe`,
  beside the sidecars, naming its scan and the part it takes (`oni_settings::cut`). Every reader opens it as a photo and is given that part of
  the scan's own decode (`oni_decode::cut`); the scan is never copied nor rewritten, and leaves the roll while a cut of it stands. Cut again,
  a picture lying over most of one before keeps its file, so its settings. The desktop lists none of them yet: it shows the whole scan.
- **Strips are found on the embedded preview** (`prepare::strips`), never on a decode, by the bare film between pictures, its scans' formats read together:
  of 168 borrowed scans of one picture, 167 stayed whole and the other does show two; of 28 strips, 19 were given the right count and 15 every
  edge within 5 %. So the hand always sees the parting before a file is written. Nothing is straightened: a leaning strip's pictures are drawn in to stay
  on the picture. A flat-field shot for the whole scan does not fit a cut, and a tight one leaves little bare film to pick the base on.
- **The sidecar format is ONI's to change** (`oni-frame`, plain `serde_json` of `oni_settings::document`): every older file migrates on its
  own (`oni_settings::migrate`, the launch's sweep or its first read), never lost; an older build opens it read-only.
- **A dust stroke is kept on the scan, not on the frame** (sidecar format 21): the corrections are laid before the crop,
  turns and angle, so no framing moves them.
- **A dust patch lies on the decoded scan**, before the capture's exposure and the flat-field, and its file names the
  file's reading alone (`Reading::stamp`): a gain slider never drops or re-heals a patch, which takes the gain of where it lies.
- **On the phone the dust is a tool on the photo, with no Sensitivity** (2026-12-24): one tap removes what `dust::proposed` finds, so it
  proposes only a speck whose steepest edge makes 3 times those of the 40 pixels around it. On five of the owner's RAWs it kept 41 of the
  specks read, nearly all dust, and dropped spokes, grass and chrome; what it leaves out a tap finds (`dust::touched`), dark or light, and
  a tap where nothing stands heals a dot. A tap on a corrected place gives it back whole, with the parts its gesture laid touching it.
- **The phone's patches are cut on the half decode** (2026-12-24), 0.2 s against 4 to 7 s for the whole one, on a thread of their own, the photo
  drawn without a patch until it lands: no frame waits on a search. Each is written in a file of its own (`-h2.reduced.tiff`), which says
  the scale it was cut at and the place it was copied from. An export cuts the whole decode's patch from that same place, so what is seen is what is written.
