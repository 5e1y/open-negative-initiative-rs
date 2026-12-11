//! The host's eyes an automation reads a photo through: the app's own reader, a graph of its own on its own device.

use oni_core::balance::Outcome;
use oni_params::Eyes;
use oni_settings::PipelineSettings;

pub struct Reader;

impl Eyes for Reader {
    fn balance(&self, path: &str, s: &PipelineSettings) -> Option<Outcome> {
        oni_engine::measuring::measured(path, s)
    }

    fn kept_balance(&self, path: &str, s: &PipelineSettings) -> Option<Outcome> {
        oni_engine::measuring::kept(path, s)
    }

    fn white_point(&self, path: &str, s: &PipelineSettings) -> Option<f32> {
        oni_engine::measuring::white::read(path, s, true)
    }

    fn kept_white(&self, path: &str, s: &PipelineSettings) -> Option<f32> {
        oni_engine::measuring::white::kept(path, s)
    }

    fn base(&self, path: &str, start: &PipelineSettings, unit: oni_settings::cg::Point, radius: f64) -> Option<[f32; 3]> {
        oni_engine::measuring::measurer()?.base(path, start, unit, radius)
    }
}

/// Eyes that see only what this session keeps for the photo as it reads now, read nothing: what a press lays at once.
pub struct Held;

impl Eyes for Held {
    fn balance(&self, path: &str, s: &PipelineSettings) -> Option<Outcome> {
        oni_engine::measuring::held(path, s)
    }

    fn kept_balance(&self, path: &str, s: &PipelineSettings) -> Option<Outcome> {
        oni_engine::measuring::held(path, s)
    }

    fn white_point(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        None
    }

    fn kept_white(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        None
    }

    fn base(&self, _: &str, _: &PipelineSettings, _: oni_settings::cg::Point, _: f64) -> Option<[f32; 3]> {
        None
    }
}

/// `text` with the home folder and every name the log must not carry masked.
pub fn said(text: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    oni_engine::anonymity::scrubbed(text, &home)
}
