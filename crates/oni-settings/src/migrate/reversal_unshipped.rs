//! Format 94 took the reversal films' virtual films out of the build (`stocks/reversal/`): a digital photo shot on one
//! keeps its film's key, read where no file defines it on the default film's window, which its file's return lays again.

use super::chain::REVERSAL_UNSHIPPED_VERSION;
use crate::PipelineSettings;
use crate::virtual_film::VirtualStock;

/// The virtual films format 93 shipped and format 94 left out.
const LEFT: [&str; 4] = ["fujifilm-velvia-50", "fujifilm-velvia-100", "fujifilm-provia-100f", "kodak-ektachrome-e100"];

/// `settings` of `version` in this format: shot on a reversal film no file defines, its window, stored on a slide's axis,
/// and its gains laid on the default film's, which renders it; its film's key and every other value kept.
pub fn caught_up(version: i64, settings: PipelineSettings) -> PipelineSettings {
    let left = settings.film().filter(|f| version < REVERSAL_UNSHIPPED_VERSION && LEFT.contains(&f.stock.key()) && !f.stock.is_known());
    let Some(film) = left else { return settings };
    PipelineSettings { virtual_film: Some(film), ..settings.on_stock(VirtualStock::default()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConversionMode;
    use crate::virtual_film::VirtualFilm;

    #[test]
    fn a_photo_on_a_reversal_film_left_out_reads_the_default_films_window_its_key_kept() {
        let older = REVERSAL_UNSHIPPED_VERSION - 1;
        let velvia = VirtualStock::of("fujifilm-velvia-100");
        assert!(!velvia.is_known(), "no shipped file defines it");
        // As format 93 stored it: its window on the slide's axis, its own film's grain.
        let mut stored = PipelineSettings::rest(ConversionMode::Digital, true);
        stored.virtual_film = Some(VirtualFilm { stock: velvia, exposure: 0.4 });
        stored.levels = PipelineSettings::rest(ConversionMode::Positive, true).levels;
        (stored.gains.stops, stored.print_paper, stored.print.exposure, stored.grain.amount) = ([0.1, 0.0, -0.2], None, 0.7, 0.11);
        let read = caught_up(older, stored.clone());
        let default = PipelineSettings { print_paper: None, ..stored.on_stock(VirtualStock::default()) };
        assert_eq!(read.virtual_film, Some(VirtualFilm { stock: velvia, exposure: 0.4 }), "its key and exposure kept");
        assert_eq!((read.levels, read.gains), (default.levels, default.gains), "the default film's window and gains");
        assert_eq!((read.print_paper, read.print.exposure, read.grain.amount), (None, 0.7, 0.11), "every other value kept");
        // Twins: a photo of this format, one on a shipped film and a scanned slide stay as stored.
        assert_eq!(caught_up(REVERSAL_UNSHIPPED_VERSION, stored.clone()), stored);
        let portra = PipelineSettings::rest(ConversionMode::Digital, true).picking(VirtualStock::of("kodak-portra-800"));
        assert_eq!(caught_up(older, portra.clone()), portra);
        let slide = PipelineSettings::rest(ConversionMode::Positive, true);
        assert_eq!(caught_up(older, slide.clone()), slide);
    }
}
