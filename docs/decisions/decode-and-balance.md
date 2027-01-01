# Decode and white balance

Read before touching `oni-decode`, `oni-libraw`, `oni-measure` or an automatic key. Each is a decision that looks like a mistake and is not.

- **LibRaw replaces Apple's `CIRAWFilter`**, in its own colours on every camera and both systems: no
  per-camera matrix (owner's call, 2026-11-02). A frame edited under the former Mac matrices keeps its look
  through its gains (`migrate::matrices`, sidecar format 20) until its roll is measured again. Linear TIFF
  and DNG renders must not move. A film's RAW, negative, slide or black and white, rests in its camera's own channels,
  balanced at its decode's white, no colour matrix; a digital photo's RAW rests on its camera's matrix, the scene its
  virtual films were tuned on (owner's calls, 2026-12-08). Nothing turns it on a film or off a digital photo (owner's call,
  2026-12-23, `rolls-and-files.md`): without it a colour chart lands 5 to 7 of ΔE2000 away (`docs/research/white-light`).
- **How far a file is read is left in memory by its reader** (`oni_decode::share`, #6492), after each piece of 1 MB, and whoever asks looks
  there alone: a question put to the file waits on Linux for the read under way, 0.24 s of a 0.3 s one, so a disk that stalls held the screen
  and every other decode. A picture cut from a scan is told by the scan its decode found, the cut never read again. A bare jump in the file
  tells nothing, so the share never goes back. A whole decode therefore goes by handle but on the Mac, in pieces of 1 MB; a header is still
  read by name, a wide buffer refilled at each jump costing more there. Same pixels to the bit on a Nikon, a Sony, a Canon and a Lumix, in the
  same time; a Fujifilm X-T3's half size differs from one read to the next by either route, on several cores alone.
- **A camera LibRaw's table does not list reads on the matrix its DNG carries** (#6443), as every phone's does: the one measured nearest D65,
  as the table's are, under the body's CameraCalibration and AnalogBalance, laid where the table's would be (`oni_files_matrix`). A camera the
  table lists never reads its file's. A sensor with no colour filter has no matrix nor balance: its greys, alike on the three channels.
- **A light the sensor cut is rebuilt on a digital photo** (owner's call, 2026-12-24; #6481): green saturates first and the balance leaves red
  and blue over it, so a lamp turned pink once the photo was exposed less. Between 92 and 99 % of its ceiling a channel takes the middle of the
  two others where they pass it, and a pixel cut on all three is neutral (`linear::unclipped`); a vivid colour cut in its own channel alone
  stays. At rest 0.25 % of the pixels move at most. A film's own channels are left as read: the light round a negative is no light of its picture.
- **The balance is 5000 K / tint 0** (Planckian; a slide's RAW 5500 K, `neutral::SLIDE_KELVIN`), derived from the camera's own matrix
  and adapted to D65 by Bradford; never the as-shot one or `pre_mul`. LibRaw's highlight mode 1 keeps
  every channel under the 16-bit ceiling. The exposure is 2^BaselineExposure, 0.48 stop when absent.
- **Auto White Balance is learned** (owner's call, 2026-11-29): FFCC (Barron and Tsai 2017) reads the print's light on the frame's
  witnesses, pixels within five to one of grey or near a lamp's or a sky's light on the Planckian locus (a billiard's felt is neither), its
  49 KB model fitted on Cube++ (CC BY 4.0, credited in About); the key walks Temperature and Tint to where it reads nearest grey, a step
  halved until the frame reads there, every step on the witnesses the frame shows unfiltered (`oni_measure::ffcc`, `key::filters`). It is
  read once a photo, ahead (the open photo, its neighbours, the gallery's selection), kept in its sidecar under the fingerprint of what the
  walk renders (`key::balance_inputs`), read again only when that moves (a base picked, a roll redone), never for a Lighting move or a
  paper: it reads the photo before Lighting and its paper, as Auto White Point does, and neither reads the other (owner's call, 2026-11-29).
  The segments' choices derive from it unread: Original lays none, the filters at rest and the photo as its decode holds it (owner's call,
  2026-11-29); Neutral lays it whole, Soft half, Warm and Cold Neutral with Temperature moved `balance::WARMTH` (0.5 EV) either way. A photo
  never balanced opens on Settings' choice, Auto Soft by default (owner's call, 2026-12-02; the Colour block's Change default balance key
  opens Settings there), its Reset back on it; the phone lays none, Original its default (owner's call, 2026-12-23, on trial there alone); a photo's own choice, Original included, a slide, a
  monochrome photo and a hand's balance keep theirs (`balance::opened`). The segments show the choice the photo keeps (`balanceMode`), none
  once a hand moves Temperature, Tint or a filter; a press and a Reset lay a choice alike, on the reading kept for the photo as it rests
  (`balance::rest_read`). The phone shows Temperature, Tint and the segments as one square (`Core::panel`'s `Control::Field`, owner's call,
  2026-12-23), the three stored and undone as here. Auto White Point is read the same way as a photo opens (`autoLights`) and laid only by a rest, a Reset, a block's
  reset or a Prepare, while Settings keeps it on, as it does at first; a digital photo takes none, its white its sensor's saturation, so no
  film or exposure laid later clips a light a reading placed, and Lighting shows it no Auto key (owner's call, 2026-12-02, `auto::whitens`).
  A photo keeps both as its own values when Settings change. A double click centres White point, Temperature and Tint whatever the modes laid
  (`oni_params::Rest::Centred`).
