//! The pictogram an effect's tile draws on the phone, chosen here from the parameter's id so the phone names none.

/// One pictogram per kind of parameter; `None` for a parameter not drawn yet, which the phone draws from its kind.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    None,
    Balance,
    Temperature,
    Tint,
    Filter,
    Saturation,
    Exposure,
    Contrast,
    Highlights,
    Shadows,
    WhitePoint,
    BlackPoint,
    Shoulder,
    Paper,
    Compression,
    Lift,
    Vignette,
    Chrome,
    Canister,
    Aperture,
    Grain,
    Halation,
    Bloom,
    Light,
    Lens,
    Matrix,
    Scan,
    Ceiling,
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
        "colour.cyan" | "colour.magenta" | "colour.yellow" | "filtration.red" | "filtration.green" | "filtration.blue" | "proof.red"
        | "proof.green" | "proof.blue" => Filter,
        "colour.saturation" => Saturation,
        "lighting.exposure" => Exposure,
        "lighting.contrast" => Contrast,
        "lighting.highlights" => Highlights,
        "lighting.shadows" => Shadows,
        "lighting.white" => WhitePoint,
        "lighting.black" => BlackPoint,
        "lighting.shoulder" => Shoulder,
        "tone.paper" => Paper,
        "tone.compression" => Compression,
        "tone.black-lift" | "tone.white-lift" => Lift,
        "effects.vignette" | "lens.vignetting" => Vignette,
        "effects.chrome" => Chrome,
        "film.stock" => Canister,
        "film.exposure" => Aperture,
        "film.grain" | "film.grain-size" => Grain,
        "film.halation" | "film.halation-size" => Halation,
        "film.bloom" => Bloom,
        "flat.amount" => Light,
        "lens.distortion" | "lens.red" | "lens.blue" => Lens,
        "camera.matrix" => Matrix,
        "scan.encoding" => Scan,
        "highlights.ceiling" => Ceiling,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_params::{Control, Tab};

    /// The parameters the phone lays that `of` draws no glyph for.
    fn undrawn(of: fn(&str) -> Glyph) -> Vec<&'static str> {
        let laid = oni_params::all()
            .iter()
            .filter(|p| matches!(p.tab, Tab::Roll | Tab::Colour) && !crate::panel::LEFT.contains(&p.block) && !matches!(p.control, Control::Drawn(_)));
        laid.map(|p| p.id).filter(|id| of(id) == Glyph::None).collect()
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
    }
}
