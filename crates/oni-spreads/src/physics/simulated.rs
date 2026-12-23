//! What the simulation knows of films, surfaces and lights, read once.

use super::{BINS, placed};
use crate::Ratios;
use crate::math::{Complex, Fourier};
use std::sync::OnceLock;

/// The simulation's figures as steps of 1 / 4096: 313 surfaces' chroma under white, then how vivid each is, 35 lights
/// from 80 to 420 mired, then 1200 films' slopes and what unmixes their dyes.
const SIMULATED: &[u8] = include_bytes!("../../models/films.bin");
const SURFACES: usize = 313;
const LIGHTS: usize = 35;
const FILMS: usize = 1200;
pub struct Simulated {
    /// Each palette's log density of a surface's chroma, from grey to vivid, transformed to be slid over a picture's.
    pub palettes: Vec<Vec<f32>>,
    /// The log density of the scene's light in the same chroma, daylight to tungsten and a broad tail for tinted ones.
    pub light: Vec<f64>,
    /// How far a real surface's chroma reaches in each of sixteen directions.
    pub reach: [f64; 16],
    pub slopes: Vec<Ratios>,
    pub unmix: Vec<[[f64; 3]; 3]>,
    pub waves: Fourier,
}

pub fn direction(k: usize) -> (f64, f64) {
    let a = k as f64 * std::f64::consts::PI / 8.0;
    (a.cos(), a.sin())
}

pub fn simulated() -> &'static Simulated {
    static READ: OnceLock<Simulated> = OnceLock::new();
    READ.get_or_init(|| {
        let v: Vec<f64> = SIMULATED.chunks_exact(2).map(|b| f64::from(i16::from_le_bytes([b[0], b[1]])) / 4096.0).collect();
        let pairs = |from: usize, n: usize| -> Vec<Ratios> { (0..n).map(|i| [v[from + 2 * i], v[from + 2 * i + 1]]).collect() };
        let surfaces = pairs(0, SURFACES);
        let mut plain: Vec<f64> = v[2 * SURFACES..3 * SURFACES].iter().map(|c| (-c).exp()).collect();
        let all: f64 = plain.iter().sum();
        plain.iter_mut().for_each(|w| *w /= all);
        let lights = pairs(3 * SURFACES, LIGHTS);
        let films = 3 * SURFACES + 2 * LIGHTS;
        let slopes = pairs(films, FILMS);
        let unmix = v[films + 2 * FILMS..].chunks_exact(9).map(|m| std::array::from_fn(|r| std::array::from_fn(|c| m[3 * r + c]))).collect();
        let waves = Fourier::new(BINS);
        let tau = std::f64::consts::TAU;
        let bins = |f: &dyn Fn(f64, f64) -> f64| -> Vec<f64> { (0..BINS * BINS).map(|i| f(placed(i / BINS), placed(i % BINS))).collect() };
        let palettes = [0.35, 0.7, 1.1]
            .map(|vivid: f64| {
                let wide = (0.02 + 0.05 * vivid).powi(2);
                let density = bins(&|a, b| {
                    let p: f64 = surfaces.iter().zip(&plain).map(|(s, w)| w * (-((a - vivid * s[0]).powi(2) + (b - vivid * s[1]).powi(2)) / 2.0 / wide).exp()).sum();
                    (0.97 * p / (tau * wide) + 0.03 * (-(a * a + b * b) / 2.0 / 0.09).exp() / (tau * 0.09)).ln()
                });
                // The transform of a real picture slid under another's: its own turned back, one plane for each part.
                let mut t: Vec<Complex> = density.iter().map(|v| Complex(*v as f32, 0.0)).collect();
                waves.square(&mut t, false);
                t.iter().flat_map(|c| [c.0, -c.1]).collect()
            })
            .to_vec();
        let mut common: Vec<f64> = (0..LIGHTS).map(|i| (-((80.0 + 10.0 * i as f64) - 200.0).powi(2) / 2.0 / 6400.0).exp()).collect();
        let all: f64 = common.iter().sum();
        common.iter_mut().for_each(|w| *w /= all);
        let light = bins(&|a, b| {
            let p: f64 = lights.iter().zip(&common).map(|(l, w)| w * (-((a - l[0]).powi(2) + (b - l[1]).powi(2)) / 2.0 / 0.0009).exp()).sum();
            (0.8 * p / (tau * 0.0009) + 0.2 * (-(a * a + b * b) / 2.0 / 0.04).exp() / (tau * 0.04)).ln()
        });
        let reach = std::array::from_fn(|k| {
            let (x, y) = direction(k);
            surfaces.iter().map(|s| s[0] * x + s[1] * y).fold(f64::NEG_INFINITY, f64::max) + 0.03
        });
        Simulated { palettes, light, reach, slopes, unmix, waves }
    })
}
