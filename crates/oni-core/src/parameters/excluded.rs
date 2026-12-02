//! The settings no preset row carries, each with why.

/// Fields outside every row, with the reason: absent rather than unticked, so none is ticked by mistake.
pub const EXCLUDED: [(&str, &str); 20] = [
    ("geometry", "depends on this frame's content: pasting one destroys hand-made cropping"),
    ("mode", "negative or positive is what the frame is, not a look one applies"),
    ("invertedSource", "a positive read as its own negative is what the frame is, as its mode"),
    ("virtualFilm", "the film a digital photo is shot on is what it is, as a film's mode"),
    ("film", "which roll a frame belongs to: pasting a look would move photographs about"),
    ("manualOrder", "a frame's own hand-placed position among its siblings"),
    ("sheet", "a contact sheet's own grid, what this scan is"),
    ("corrections", "a defect on this negative, which pasted would paint dust onto another photograph"),
    ("scratches", "a defect on this negative, as its dust: pasted, it would change another photograph along a line it never had"),
    ("clearFilm", "the clear film's light in this scan's own decode, which no other scan's is"),
    ("decodedFromMosaic", "which decoder read the file, a fact of the file setting its axis's rest"),
    ("primariesConverted", "the decode this frame's windows were measured on"),
    ("cameraChannels", "whether the decode reads the camera's own channels, a fact of the file's reading its windows stand on"),
    ("rollReference", "the window this frame's roll was measured on, which a look from another roll must not move"),
    ("measuredGains", "the gains this slide's own measure placed, which no other frame's measure is"),
    ("balanceFilters", "the light Auto White Balance read on this photo, which its rest lays and no other photo's light is"),
    ("autoWhitePoint", "the White point Auto White Point found on this photo's own lights, which its rest lays"),
    ("captureStops", "how this scan's capture was exposed against its roll's"),
    ("rgbPasses", "the three files this frame is composed of"),
    ("passOf", "the frame a pass belongs to"),
];
