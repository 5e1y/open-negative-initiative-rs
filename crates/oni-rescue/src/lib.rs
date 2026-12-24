//! The laboratory: a picture drawn out of a negative too ruined for the conversion, by a recipe the eye picks among several. Each reads
//! the photo alone, and hands a map small enough to keep, which the render lays on the scan at any size.

mod math;
mod recipes;
mod tones;

pub use math::Plane;
pub use oni_settings::rescue::Recipe;
pub use tones::{light, LIGHT};

/// The long side a picture is read at: what the recipes' reaches, in pixels, are written for.
pub const SIDE: usize = 900;

/// A picture's densities over its bare film.
pub type Densities = Plane<[f32; 3]>;

/// The shares, 0 its black and 1 its white, `recipe` shows `d` at.
pub fn shares(recipe: Recipe, d: &Densities) -> Plane<[f32; 3]> {
    let balanced = match recipe {
        Recipe::Votes => recipes::votes(d),
        Recipe::Ends => recipes::extremes(d),
        Recipe::Ranks => recipes::ranks(d),
        Recipe::Middles => recipes::middles(d),
        Recipe::Greys => recipes::greys(d),
        Recipe::Places => recipes::places(d),
        Recipe::Pair => recipes::pair(d),
        Recipe::Silver => recipes::quiet(&recipes::silver(d)),
    };
    recipes::finished(&balanced)
}

/// `shares` as a map a larger picture reads its own detail through: a layer's share is `[r, g, b] + a · light(density)`,
/// `a` how much of the detail there the recipe keeps, none where it calmed the grain.
pub fn map(recipe: Recipe, d: &Densities) -> Plane<[f32; 4]> {
    let shares = shares(recipe, d);
    let plain = d.map(light);
    let one = |x, u| {
        let y = light(u);
        [x, y, x * y, x * x]
    };
    let moves = math::boxed(&plain.with(&shares, one), 2);
    let slopes = moves.map(|[x, y, xy, xx]| ((xy - x * y) / ((xx - x * x).max(0.0) + 1e-7)).clamp(0.0, STEEPEST));
    let foot = plain.with(&slopes, |x, slope| (slope * x, slope));
    shares.with(&foot, |[r, g, b], (x, slope)| [r - x, g - x, b - x, slope])
}

/// The most a density's detail is raised by: a film with 0.05 of density left is spread over the whole of its shares.
const STEEPEST: f32 = 20.0;

#[cfg(test)]
mod tests;
