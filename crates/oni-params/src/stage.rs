//! The render's stages in the order a photo crosses them: where a parameter acts, and where its automation looks.

/// A stage of the render, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// The file read: LibRaw's pinned demosaic or a file's pixels, in the working space.
    Decode,
    /// Dust patches laid on the decoded scan.
    Heal,
    /// The capture evened: its exposure and the flat-field on a scan, the lens's vignetting on a digital photo.
    Capture,
    /// A digital photo shot on its virtual film: shooting exposure, halation, bloom, development, grain.
    Film,
    /// The laboratory's recipe drawn on a ruined negative.
    Rescue,
    /// The frame: crop, turns, angle and the lens's map.
    Frame,
    /// Each channel's window: Prepare's black and white, the gains, the density ceiling.
    Window,
    /// Lighting, the vignette and colour moving the negative's odds.
    Negative,
    /// Colour sauce, then Secret Sauce's dome, on the window's shares.
    Shoulder,
    /// The paper's curves, or the pure inversion.
    Paper,
    /// The print finished: its saturated colours eased, its hues drawn together.
    Finish,
    /// Curves, denoise, sharpening, texture and Chrome.
    Effects,
    /// The output clip and the lifts past it.
    Ends,
    /// The film and the white laid round a digital photo's print.
    Edge,
    /// The screen's encode, dithered to 8 bits.
    Display,
}

