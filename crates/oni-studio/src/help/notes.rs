//! Each block's note, the one its "?" shows, worded for what the photo and Settings show.

use oni_i18n::tr;
use std::cell::Cell;

/// What a note's words follow: Colour's filters shown as C, M and Y, and a contact sheet's scan, whose frames are small
/// copies the grain blocks leave alone.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Shown {
    pub cmy: bool,
    pub sheet: bool,
}

thread_local! {
    static SHOWN: Cell<Shown> = const { Cell::new(Shown { cmy: false, sheet: false }) };
}

/// What the studio shows as it lays its frame, which the notes laid in it follow: a sheet edited or exported.
pub fn follow(studio: &crate::studio::Studio) {
    let sheet = studio.editing && studio.settings().sheet.is_some() || studio.export.sheet.open && studio.on_contact_sheet();
    SHOWN.set(Shown { cmy: studio.prefs.enlarger, sheet });
}

/// The "?" of the block titled `subject` on the manual's `page`, none for a block without a note.
pub fn mark(id: impl Into<gpui::SharedString>, subject: &'static str, page: Option<&'static str>) -> Option<gpui::Div> {
    // Crop's names the platform's own Option key.
    let option = oni_engine::platform::keys(oni_engine::platform::Platform::THIS).option;
    let note = note_in(subject, SHOWN.get())?.replacen("{}", option, 1).into();
    Some(crate::ds::help_mark(id, crate::help::card::Card { subject, note, page }))
}

/// The note of the block titled `title`, worded for what `shown` holds.
pub fn note_in(title: &str, shown: Shown) -> Option<&'static str> {
    let off_on_sheet = || tr("Off on a contact sheet, whose frames are small copies. Your settings stay for the photo.");
    Some(match title {
        "Sharpening" | "Chroma Denoise" if shown.sheet => off_on_sheet(),
        "Colour" if !shown.cmy => tr(
            "Auto White Balance turns the photo's light toward grey: Neutral all the way, Soft halfway, Warm and Cold to grey then a little warmer \
                or cooler. Temperature moves it between blue and yellow, Tint between green and magenta. Saturation makes every colour stronger or \
                greyer.",
        ),
        "Crop" => tr(
            "Drag the frame's corners or edges, or move it with the arrow keys ({} and an arrow moves its right or bottom edge, \
             Shift ten times as far). Return or DONE keeps the crop; Escape or Cancel undoes it.",
        ),
        "Export as" => tr(
            "Separate Photos writes a file each; Contact Sheet writes one sheet, five photos a row on black, numbered by their place on the roll.",
        ),
        "Presets" => tr("A preset fills every setting below at once; each stays yours to change. Save as Preset… keeps the settings under a name."),
        "Colour space" => tr(
            "The space the canvas shows and the export writes. Pick the one your lab or printer asks for; Custom converts into an installed ICC \
                profile.",
        ),
        "Size" if shown.sheet => tr("The whole sheet's pixels. Empty is full resolution; nothing is enlarged."),
        "Size" => tr(
            "The first photo's pixels; the edge you type caps the same edge, long or short, on every photo. Empty is full resolution; nothing is enlarged.",
        ),
        "HDR" => tr(
            "A gain map lets HDR screens show the lights up to two stops brighter; other screens see this picture. JPEG only; post it uncropped.",
        ),
        "Film Stock" => tr("Pick the film this roll was shot on. Exports name it; a digital roll's photos are shot on it."),
        "Shot Date" => tr("When the roll was shot, for your archive. A photo's own capture date never changes."),
        "Camera Body" => tr("The camera this roll was shot with. Left empty, exports name the camera that scanned the film."),
        "Lens" => tr("The lens this roll was shot with. Exports name it, unless a photo names its own."),
        "Film Stocks" => tr("The films of this project's photos, counted by photo."),
        "Film Base" => tr(
            "Press PICK FILM BASE, then click bare film: the border or a gap between frames. A click on the picture throws off the whole roll's \
                blacks and colours. No bare film in your scans? Press Skip.",
        ),
        "Colour" => tr(
            "Auto White Balance turns the photo's light toward grey: Neutral all the way, Soft halfway, Warm and Cold to grey then a little warmer \
                or cooler. C, M and Y each move one band of light, in stops: C cyan to red, M magenta to green, Y yellow to blue. Saturation makes \
                every colour stronger or greyer. Colour sauce lays the vivid colours flat on one level; Hue bands draws neighbouring hues together.",
        ),
        "More Colour Settings" => tr(
            "One channel's own white point, black point, mids and contrast, over Lighting's: they tint its highlights or its shadows. A dot marks a \
                channel moved.",
        ),
        "Lighting" => tr(
            "Exposure, Highlights and Shadows brighten to the right; Contrast steepens the print about its middle grey. Highlights takes the \
                photo's lights down, its white with them, or opens them; Shadows does the same of its darks. Hyper-Tone lifts the dark \
                places and holds the light ones by the light around them. White point and Black point set the photo's own ends, which \
                Exposure and Contrast hold.",
        ),
        "Tone" => tr(
            "ONI Flat is the bare inversion. ONI Default lifts the mids a stop and a half, ONI Shadows deepens the shadows, ONI Highlights brightens \
                the lights; a paper prints as that paper would. Colour compression calms the most vivid colours; Black lift raises the black, White \
                lift lowers the white. \
                Secret Sauce: right, the lights rise in a dome and the print lies lower; left, the mids darken.",
        ),
        "ICC Profile Correction" => tr(
            "Red, Green and Blue gains for the paper the picture is proofed on; in any other working space they do nothing. Auto ICC Correction sets \
                them from the paper's profile so a grey prints grey.",
        ),
        "Effects" => tr(
            "Vignette is Exposure on the corners alone: they lighten above zero and darken below. Its reach brings it in toward the centre, along an \
                oval that follows the frame or a true circle. Chrome greys the colour of the darks and the lights, keeping the mids'.",
        ),
        "Curves" => tr("Draw a curve point by point. A channel's own curve tints its highlights or its shadows."),
        "Colour Mixer" => tr(
            "Turn a point round the wheel to shift that colour's hue, out or in to make it stronger or greyer; the other colours stay. A point \
                clicked moves with the arrow keys.",
        ),
        "Saturation Curve" => tr(
            "Raise a point to strengthen colour in its tones, lower it toward grey; brightness never moves. Double-click a point to reset it.",
        ),
        "Aspect Ratio" => tr(
            "Holds the crop to a ratio as its corners are dragged. Free leaves it loose; Vertical stands it upright. The next photo opened takes the \
                same ratio.",
        ),
        "Straighten" => tr("Turns the photo a few degrees to level a horizon. The crop shrinks to stay inside."),
        "Rotate & Mirror" => tr("Turns the photo a quarter at each press, or flips it. A negative scanned from its back needs a flip."),
        "Measuring Window" => tr(
            "The part of the photo the balance keys and the histogram read; untouched, it follows the crop. Keep it off the border and the holder, \
                or they skew the reading.",
        ),
        "Automatic" => tr("DETECT rings the specks of dust it finds, REMOVE patches each one. More Sensitivity finds fainter specks."),
        "Dust & Scratches" => tr("Paint over a speck or a scratch: a matching patch of the same photo covers it."),
        "Sharpening" => tr("Sharpens edges without colour fringes. Halo suppression keeps a bright or dark rim from forming along them."),
        "Chroma Denoise" => tr("Smooths the scan's colour noise; the film grain stays."),
        "Texture" => tr("Contrast at the scale of hair and fabric; the grain and the overall tone stay."),
        "Film" => tr(
            "Shoots the photo on a film: its colours, grain, halation and bloom; Shooting exposure gives it more light or less. A tungsten film \
                turns daylight blue: the Source tab's Filtration takes the cast off. A tick marks each film's own level.",
        ),
        "Prepared Roll" => tr(
            "Settings here reach every photo of the roll, each keeping its own look. Include the photos left out, or move the roll into a folder of \
                its own.",
        ),
        "Film Type" => tr(
            "What the photo is: a colour negative, a slide, black and white or a digital photo. The wrong type converts it wrong; a digital photo is \
                shot on a virtual film, the Colour tab's Film.",
        ),
        "Flat-Field" => tr("Evens out the light panel's uneven light, whatever the crop. Without it, the corners come out darker or tinted."),
        "Scan Profile" => tr(
            "This file names no colour profile, so it is read as sRGB. If its colours look wrong, pick the encoding the scanning software wrote.",
        ),
        "Lens Corrections" => tr(
            "Distortion straightens bowed lines; Red and Blue fringe take coloured edges off the corners; Vignetting lightens the corners the lens \
                darkened. The photo always fills its frame.",
        ),
        "Filtration" => tr(
            "The roll's colour filters, as an enlarger's: they reach every photo of the roll. Temperature and Tint stay each photo's own.",
        ),
        "Highlight Detail" => tr("More detail in the brightest parts, the densest of the negative, at the cost of more noise there."),
        "Per-Channel Levels" => tr(
            "Each channel's black and white ends, which Prepare the Roll sets, its midpoint, shadows and highlights. Double-click a handle to bring \
                it back.",
        ),
        "Film type" => tr(
            "What the scans are: a colour negative, a positive (a slide), black and white, or digital photos. The wrong type converts every photo \
                wrong.",
        ),
        "Digitised with" => tr(
            "How the film was digitised: a film scanner, a camera over a light panel (DSLR Scan), or a camera shooting each frame through red, green \
                and blue, three files a photo (RGB Passes).",
        ),
        "Flat-field" => tr(
            "Select a shot of the empty light panel in the gallery, then Use This Frame as Flat-Field. Without it, uneven light darkens or tints \
                every frame's corners.",
        ),
        "Pass order" => {
            tr("The first frame's three files, each under the colour it is read as. A wrong order swaps the colours: drag a band to move it, for the whole roll.")
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Colour's note names the filters as Settings shows them, and the grain blocks say they are off on a contact sheet;
    /// the twin, the blocks the sheet leaves be, keep their own words there.
    #[test]
    fn a_note_follows_what_the_photo_and_settings_show() {
        let colour = |cmy| note_in("Colour", Shown { cmy, sheet: false }).unwrap();
        assert!(colour(false).contains("Temperature") && !colour(false).contains("C cyan"));
        assert!(colour(true).contains("C cyan") && !colour(true).contains("Temperature"));
        let note = |title| note_in(title, Shown::default());
        assert_eq!(note("Colour"), Some(colour(false)), "Settings at rest show Temperature and Tint");
        let on_sheet = Shown { cmy: false, sheet: true };
        for title in ["Sharpening", "Chroma Denoise"] {
            assert!(note_in(title, on_sheet).unwrap().starts_with("Off on a contact sheet"), "{title}");
            assert!(!note(title).unwrap().starts_with("Off on a contact sheet"), "{title} on a photo");
        }
        assert_eq!(note_in("Texture", on_sheet), note("Texture"), "twin: Texture keeps its words on a sheet");
        assert_eq!(note("The Lens DB"), None, "Settings' The Lens DB has no \"?\"");
    }
}
