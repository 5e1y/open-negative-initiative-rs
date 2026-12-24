# Canister labels, drawn flat

Every canister is its label drawn flat here, `<key>.svg`, wrapped onto the shared can by
`python3 scripts/canister-wrap.py <key>`, which writes `../<key>.svg`. Edit the flat label, never the wrapped can.

## The sheet

- `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 380 368" width="380" height="368">`: the visible half of the
  can's round unrolled, ten units to one of the can's across, 10.4 down. X runs along the round, Y down the label.
- The wrap compresses X toward both edges as a cylinder does (X = 190 faces the eye, X = 0 and 380 are the
  silhouettes) and bows every row down toward the middle as the caps do. Draw straight: the bend is the wrap's.
- **Bleed**: grounds and bands span the whole sheet, X 0 to 380 and Y 0 to 368, past it if you like.
- **Safe area**: anything to be read lies within X 65 to 325 and Y 22 to 352. The can's seam lip, at the left as on a real
  one with its knob up, covers X 0 to 43; under Y 22 the top cap, over Y 352 the foot. Near X 65 or 325 a letter is already squeezed to half its width,
  so a word wants to sit within X 80 to 300.
- At the size the app shows a can (48 to 96 px), the label is about 1 px for 4 to 8 units: text under 14 units
  high is a texture, not words. Lead with one big mark (the brand, the speed, the name), as the real cans do.

## What a label holds

- `rect`, `circle`, `ellipse`, `line`, `polygon`, `polyline`, `path`, `text` (and `tspan`), `g`, with `transform`
  (rotate a line of text for a vertical one), flat `fill` and `stroke` colours, `opacity`, `fill-opacity`.
- No gradient, pattern, filter, mask, clip path or image: the can lays its own light, shade and grain over the label.
- Slanted lettering is upright text under `skewX(-12)` in its `transform`, for the faces carry no italic.
- A can whose caps are bare tin, not black, says so with `data-caps="tin"` on its root;
  painted ones name their colour, `data-caps="#e94b32"`. The knob stays black.
- A light label may ask a softer shade with `data-shade="soft"` on its root.
- Text names one of the faces in `assets/canister-fonts` by `font-family` and `font-weight` (`font-style` normal):
  Abril Fatface, Alfa Slab One, Anton, Archivo (100 to 900), Archivo Black, Archivo Narrow (400 to 700), Barlow,
  Barlow Condensed, Barlow Semi Condensed (100 to 900), Bebas Neue, Big Shoulders Display, Bodoni Moda, Chakra Petch,
  Cormorant Garamond, Courier Prime, DM Sans, DM Serif Display, Dancing Script, Exo 2, Fjalla One, Great Vibes,
  IBM Plex Sans Condensed, Inter, Jost, Kaushan Script, League Gothic, Libre Baskerville, Libre Franklin, Lobster,
  Michroma, Montserrat, Orbitron, Oswald, Pacifico, Passion One, Permanent Marker, Playfair Display, Rajdhani,
  Righteous, Roboto Condensed, Russo One, Saira Extra Condensed, Saira Semi Condensed, Space Grotesk, Squada One,
  Staatliches, Syncopate, Teko, Unbounded, Work Sans, Yellowtail, Zalando Sans Expanded (900), WenQuanYi Zen Hei.
  A face not there fails the wrap rather than falling back.
- A brand's logo is drawn with shapes and a face near its own; nothing is traced from a file.
