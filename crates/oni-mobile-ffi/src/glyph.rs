//! The pictogram an effect's tile draws on the phone, chosen here from the parameter's id so the phone names none.

/// One pictogram per kind of parameter; `None` for a parameter not drawn yet, which the phone draws from its kind.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    None,
    Balance,
    Temperature,
    Tint,
    Cyan,
    Magenta,
    Yellow,
    Red,
    Green,
    Blue,
    Saturation,
    ColourSauce,
    HueBands,
    Exposure,
    Contrast,
    Highlights,
    Shadows,
    WhitePoint,
    BlackPoint,
    HyperTone,
    Shoulder,
    Paper,
    Compression,
    BlackLift,
    WhiteLift,
    Vignette,
    VignetteReach,
    VignetteShape,
    Chrome,
    Canister,
    Aperture,
    Grain,
    GrainSize,
    Halation,
    HalationSize,
    Bloom,
    FilmEdge,
    Light,
    Lens,
    Scan,
    Ceiling,
    Field,
}

/// The pictogram of parameter `id`'s tile.
#[uniffi::export]
pub fn glyph(id: String) -> Glyph {
    glyph_of(&id)
}

pub(crate) fn glyph_of(id: &str) -> Glyph {
    use Glyph::*;
    match id {
        "colour.auto-balance" => Balance,
        "colour.temperature" | "flat.temperature" | "filtration.temperature" => Temperature,
        "colour.tint" | "flat.tint" | "filtration.tint" => Tint,
        "colour.cyan" => Cyan,
        "colour.magenta" => Magenta,
        "colour.yellow" => Yellow,
        "filtration.red" | "proof.red" | "stretch.red" => Red,
        "filtration.green" | "proof.green" | "stretch.green" => Green,
        "filtration.blue" | "proof.blue" | "stretch.blue" => Blue,
        "colour.saturation" => Saturation,
        "colour.sauce" => ColourSauce,
        "colour.bands" => HueBands,
        "lighting.exposure" => Exposure,
        "lighting.contrast" => Contrast,
        "lighting.highlights" => Highlights,
        "lighting.shadows" => Shadows,
        "lighting.white" => WhitePoint,
        "lighting.black" => BlackPoint,
        "lighting.hyper-tone" => HyperTone,
        "lighting.shoulder" => Shoulder,
        "tone.paper" => Paper,
        "tone.compression" => Compression,
        "tone.black-lift" => BlackLift,
        "tone.white-lift" => WhiteLift,
        "effects.vignette" | "lens.vignetting" => Vignette,
        "effects.vignette-reach" => VignetteReach,
        "effects.vignette-shape" => VignetteShape,
        "effects.chrome" => Chrome,
        "film.stock" => Canister,
        "film.exposure" => Aperture,
        "film.grain" => Grain,
        "film.grain-size" => GrainSize,
        "film.halation" => Halation,
        "film.halation-size" => HalationSize,
        "film.bloom" => Bloom,
        "film.edge" => FilmEdge,
        "flat.amount" => Light,
        "lens.distortion" | "lens.red" | "lens.blue" => Lens,
        "scan.encoding" => Scan,
        "highlights.ceiling" => Ceiling,
        crate::panel::FIELD => Field,
        _ => None,
    }
}


/// One pictogram per block the phone lays as a category; `None` for a block not drawn yet, which the phone draws as
/// a set of sliders.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockGlyph {
    None,
    Film,
    Colour,
    Lighting,
    Tone,
    Proof,
    Effects,
    FlatField,
    Lens,
    Filtration,
    HighlightDetail,
    ScanProfile,
}

/// The pictogram of the category parameter `id` is laid in: the phone asks by a control's id, never by a block's name.
#[uniffi::export]
pub fn block_glyph(id: String) -> BlockGlyph {
    if id == crate::panel::FIELD {
        return BlockGlyph::Colour;
    }
    oni_params::get(&id).map_or(BlockGlyph::None, |p| block_glyph_of(p.block))
}

/// The registry's English block names (`oni_i18n::marked` is the identity), never shown.
pub(crate) fn block_glyph_of(block: &str) -> BlockGlyph {
    use BlockGlyph::*;
    match block {
        "Film" => Film,
        "Colour" => Colour,
        "Lighting" => Lighting,
        "Tone" => Tone,
        "ICC Profile Correction" => Proof,
        "Effects" => Effects,
        "Flat-Field" => FlatField,
        "Lens Corrections" => Lens,
        "Filtration" | "Stretch" => Filtration,
        "Highlight Detail" => HighlightDetail,
        "Scan Profile" => ScanProfile,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_params::{Control, Param, Stage, Tab};

    /// The parameters the phone lays as tiles; the laboratory is a tool of its own, one flask for the whole block.
    fn tiles() -> impl Iterator<Item = &'static Param> {
        let laid = |p: &&Param| matches!(p.tab, Tab::Roll | Tab::Colour) && !crate::panel::LEFT.contains(&p.block) && !matches!(p.control, Control::Drawn(_));
        oni_params::all().iter().filter(laid).filter(|p| p.stage != Stage::Rescue)
    }

    /// The tiles `of` draws no glyph for.
    fn undrawn(of: fn(&str) -> Glyph) -> Vec<&'static str> {
        tiles().map(|p| p.id).filter(|id| of(id) == Glyph::None).collect()
    }

    #[test]
    fn every_parameter_the_phone_lays_has_a_glyph() {
        let missing = undrawn(glyph_of);
        assert!(missing.is_empty(), "no glyph for {missing:?}");
        // Twin: a table drawing nothing leaves every laid parameter out.
        assert!(undrawn(|_| Glyph::None).len() > 20);
    }

    #[test]
    fn an_unknown_id_draws_none_and_the_stock_its_canister() {
        assert_eq!(glyph("no.such-parameter".into()), Glyph::None);
        assert_eq!(glyph("film.stock".into()), Glyph::Canister);
        // Twin: the stock is not drawn as any other kind.
        assert_ne!(glyph("film.stock".into()), Glyph::Grain);
        assert_eq!(glyph(crate::panel::FIELD.into()), Glyph::Field);
    }

    /// The parameters of one block that `of` draws alike, side by side in the phone's row.
    fn alike(of: fn(&str) -> Glyph) -> Vec<(&'static str, &'static str)> {
        let all = oni_params::all();
        let pairs = all.iter().enumerate().flat_map(|(i, a)| all[..i].iter().map(move |b| (b, a)));
        pairs.filter(|(a, b)| a.block == b.block && of(a.id) != Glyph::None && of(a.id) == of(b.id)).map(|(a, b)| (a.id, b.id)).collect()
    }

    #[test]
    fn no_block_draws_two_parameters_alike_but_the_lens() {
        let twins: Vec<_> = alike(glyph_of).into_iter().filter(|(a, _)| glyph_of(a) != Glyph::Lens).collect();
        assert!(twins.is_empty(), "drawn alike: {twins:?}");
        // Twin: a table drawing every parameter alike is caught.
        assert!(alike(|_| Glyph::Cyan).len() > 20);
    }

    #[test]
    fn every_block_the_phone_lays_has_a_block_glyph() {
        let missing: Vec<_> = tiles().filter(|p| block_glyph_of(p.block) == BlockGlyph::None).map(|p| p.block).collect();
        assert!(missing.is_empty(), "no block glyph for {missing:?}");
        // Twin: an unknown block draws none.
        assert_eq!(block_glyph_of("No Such Block"), BlockGlyph::None);
    }

    #[test]
    fn a_parameter_answers_its_block_and_an_unknown_id_none() {
        assert_eq!(block_glyph("colour.temperature".into()), BlockGlyph::Colour);
        assert_eq!(block_glyph("flat.temperature".into()), BlockGlyph::FlatField);
        // Twin: one effect glyph in two blocks, two categories.
        assert_ne!(block_glyph("colour.temperature".into()), block_glyph("flat.temperature".into()));
        assert_eq!(block_glyph("no.such-parameter".into()), BlockGlyph::None);
    }
}
