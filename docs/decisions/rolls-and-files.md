# Rolls, single photos and what is written on disk

Read before touching Prepare the Roll, a roll's or a single photo's reference, the film base, the sidecars or the dust.

- **Prepare the Roll is one step on screen, the window** (owner's calls, 2026-11-29 and 2026-12-01): no base step for any film, a slide's
  white included; the film step lives in the gallery's column on the roll the selection brings, a roll never prepared alone: the film
  type's tabs first, then stock, digitised with and flat-field, one PREPARE ROLL key across the column's foot, the bar holding no Prepare
  key. It goes on to the window, or writes a digital roll at once, no photo decoded nor read, each photo's automatic modes read as it opens;
  Back returns to the gallery, its choices kept; while a roll is prepared, the library column answers the roll. A photo of a roll never
  prepared opens nothing: from the gallery a notice says to prepare the roll first, from the editor it returns to the gallery, the photo
  selected, its column on the film step.
- **A colour roll can stand on the generic film** (owner's call, 2026-12-19, the phone's single images): `prepare_generic` lays every
  frame on the mean of the generic C-41 films' references (`StockReference::generic_colour`) through the camera's matrix, no frame
  read, its base picked as any roll's, each white carried a generic span above its black; a stock whose film says `rolls_on_sheet`
  (Portra 800, Gold 200: owner's call, 2026-12-20) lays its own sheet's reference instead (`StockReference::laid_roll`), read off the sheet's printed Status M curves over its D-min with no virtual film between (`roll_reference`, `film::derive_sheet`); a roll measured later keeps it as its other
  profile (`RollReference::kept`) and `set_colour_profile` switches them, each with its own pick and its own decode, the camera's matrix on or off (`set_camera_matrix`, owner's call, 2026-12-20: its base picked again). A third profile, the plain one
  (`RollReference::plain`, owner's call, 2026-12-20, a roll or a single photo), lays no film's curve: the picked black alone, one span on
  every channel, the hand's stretch (`Knob::Stretch`, the white moved from the anchored black) its only slope. No reference carries a gain
  (owner's call, 2026-12-20): a gain is a translation the black follows, so `ungained` folds it into the black and Prepare moves no channel onto another's.
  A single photo's whites are placed from the photo alone (`oni_measure::span`, owner's call, 2026-12-20): the film's spans fitted to its longest channel at its first pick, or each channel's own tail (`set_span_method`); no other photo is read.
  A roll's measure places its whites by each channel's extreme or on the film's spans fitted to its longest channel (`Asked::span`, owner's call, 2026-12-20). The studio's Prepare still measures.
- **Single photos stand on no roll** (owner's call, 2026-12-20, the phone): `open_photos` keeps them listed in a folder of the app's own,
  their sidecars there and never beside the photo (`sidecar::keep_apart`), a roll's photo among them keeping one in each place, its roll opened again reading its own (`keep_beside`); each is laid on its own generic reference, colour or black and
  white as its embedded preview's hues spread, a colour one under no orange mask a digital photo shot on the neutral film
  (`prepare::film_read`); `set_stock` lays one stock's reference or virtual film on it, its base kept, and `set_film` reads it again
  as another type where its picture misread it.
- **A roll's film base is picked in the editor or skipped** (owner's call, 2026-11-29): a negative roll prepared waits on its bare film,
  PICK FILM BASE armed by its keycap, the line above the loupe saying what to do; Skip beside it lets the roll go on with the blacks its
  frames read, written on every frame so no photo asks again, the pick still offered in its block.
- **The sidecar format is ONI's to change** (`oni-frame`, plain `serde_json` of `oni_settings::document`): every older file migrates on its
  own (`oni_settings::migrate`, the launch's sweep or its first read), never lost; an older build opens it read-only.
- **A dust stroke is kept on the scan, not on the frame** (sidecar format 21): the corrections are laid before the crop,
  turns and angle, so no framing moves them.
- **A dust patch lies on the decoded scan**, before the capture's exposure and the flat-field, and its file names the
  file's reading alone (`Reading::stamp`): a gain slider never drops or re-heals a patch, which takes the gain of where it lies.
