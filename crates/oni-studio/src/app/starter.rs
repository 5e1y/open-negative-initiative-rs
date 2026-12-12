//! The starter: at a launch a person makes, the version's picture over the window with the logo, the version and the
//! photo's credit along its foot, a band under it saying the kernels compiling, the launch's time and its bar; it
//! gives way once the kernels are compiled and the picture held `HELD`.

use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use gpui::{AnyElement, Context, FontWeight, Image, ImageFormat, ObjectFit, div, img, prelude::*, svg};
use oni_engine::render::Kernels;
use oni_i18n::{marked, tr};
use std::cell::{Cell, RefCell};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};

/// The least the version's picture stays once shown, every launch a person makes (owner's call): longer only while the
/// kernels compile, as a first launch after an update takes.
pub const HELD: Duration = Duration::from_millis(3400);
/// How often the band reads the clock and the kernels' count.
const TICK: Duration = Duration::from_millis(100);
/// The pictures shipped, oldest first, each named after the version it opens, with its credit.
const PICTURES: [(&str, &[u8], &str); 3] = [
    ("1.0.0", include_bytes!("../../resources/splash/1.0.0.jpg"), include_str!("../../resources/splash/1.0.0.txt")),
    ("1.3.0", include_bytes!("../../resources/splash/1.3.0.jpg"), include_str!("../../resources/splash/1.3.0.txt")),
    ("1.5.0", include_bytes!("../../resources/splash/1.5.0.jpg"), include_str!("../../resources/splash/1.5.0.txt")),
];
const KERNELS: &str = marked("Compiling the image kernels");
const READY: &str = marked("Ready");

/// How far the launch's kernels have compiled, which the starter waits on, and how long they took once done.
static COMPILED: LazyLock<Kernels> = LazyLock::new(Kernels::default);
static TOOK: OnceLock<Duration> = OnceLock::new();

thread_local! {
    /// When the picture showed.
    static SHOWN: Cell<Option<Instant>> = const { Cell::new(None) };
    static PICTURE: RefCell<Option<Arc<Image>>> = const { RefCell::new(None) };
}

/// The launch's kernels compiled by `prewarm`, counted and timed for the starter.
pub fn compile(prewarm: impl FnOnce(&Kernels)) {
    let began = Instant::now();
    prewarm(&COMPILED);
    let _ = TOOK.set(began.elapsed());
}

/// Whether the starter gives way: the kernels compiled and the picture shown `held` at least.
pub fn opens(kernels_done: bool, shown_for: Duration, held: Duration) -> bool {
    kernels_done && shown_for >= held
}

/// The share of the launch done, the kernels as they compile, never ahead of the share of `held` the picture has been
/// shown, so the bar ends full as the starter gives way.
pub fn fraction(kernels_done: usize, kernels: usize, shown_for: Duration, held: Duration) -> f32 {
    let compiled = if kernels == 0 { 1.0 } else { kernels_done.min(kernels) as f32 / kernels as f32 };
    let held = if held.is_zero() { 1.0 } else { (shown_for.as_secs_f32() / held.as_secs_f32()).min(1.0) };
    compiled.min(held)
}

/// The version's own picture, else the newest.
pub fn picture(version: &str) -> usize {
    PICTURES.iter().position(|(v, ..)| *v == version).unwrap_or(PICTURES.len() - 1)
}

fn seconds(d: Duration) -> String {
    oni_i18n::tr!("{seconds} s", seconds = format!("{:.1}", d.as_secs_f64()))
}

/// Whether the starter stands: shown and not yet given way.
pub fn standing() -> bool {
    SHOWN.get().is_some_and(|at| !opens(COMPILED.finished(), at.elapsed(), HELD))
}

impl Studio {
    /// The starter shown from now, the window drawn again each tick until it gives way, `then` run as it does.
    pub fn show_starter(&mut self, then: impl FnOnce(&mut Studio, &mut Context<Studio>) + 'static, cx: &mut Context<Self>) {
        SHOWN.set(Some(Instant::now()));
        cx.spawn(async move |this, cx| {
            while standing() {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
            let _ = this.update(cx, |s, cx| {
                then(s, cx);
                cx.notify();
            });
        })
        .detach();
    }
}

/// The starter over the window while it stands, in the dark appearance's colours whatever the interface's.
pub fn view() -> Option<AnyElement> {
    let at = SHOWN.get().filter(|_| standing())?;
    Some(theme::on_black(|| laid(at)))
}

fn laid(at: Instant) -> AnyElement {
    let version = env!("CARGO_PKG_VERSION");
    let (_, bytes, credit) = PICTURES[picture(version)];
    let photo = PICTURE.with(|p| p.borrow_mut().get_or_insert_with(|| Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes.to_vec()))).clone());
    let line = |words: String| div().text_size(px(theme::SPLASH_LINE)).text_color(c(theme::SELECTED)).child(words);
    let logo = svg().path("icons/oni-logo.svg").w(px(theme::SPLASH_LOGO.0)).h(px(theme::SPLASH_LOGO.1)).text_color(c(theme::SELECTED));
    let version = line(oni_i18n::tr!("V{version} Loading", version = version)).pl(px(theme::SPACE_XS));
    let named = div().flex().flex_col().gap(px(theme::SPACE_SM + theme::SPACE_XS)).child(logo).child(version);
    let credited = div().flex().flex_col().items_end().gap(px(theme::SPACE_XXS)).child(line(tr("Photo").to_string())).child(line(credit.trim().to_string()));
    let caption = div().absolute().left(px(theme::SPACE_LG + theme::SPACE_XS)).right(px(theme::SPACE_LG + theme::SPACE_SM)).bottom(px(theme::SPACE_LG + theme::SPACE_XS));
    let caption = caption.flex().justify_between().items_end();
    let picture = div().relative().flex_1().overflow_hidden().bg(c(theme::CANVAS));
    let picture = picture.child(img(photo).absolute().inset_0().size_full().object_fit(ObjectFit::Cover)).child(caption.child(named).child(credited));
    let stage = match COMPILED.finished() {
        true => tr(READY).to_string(),
        false => {
            let count = oni_i18n::tr!("{done} of {total}", done = COMPILED.done(), total = Kernels::total());
            oni_i18n::tr!("{step} · {count}", step = tr(KERNELS), count = count)
        }
    };
    let done = TOOK.get().map(|took| oni_i18n::tr!("{step} {seconds}", step = tr(KERNELS), seconds = seconds(*took)));
    let head = div().flex().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE));
    let stage = div().flex_1().font_weight(FontWeight::MEDIUM).text_color(c(theme::TEXT)).child(stage);
    let head = head.child(stage).child(div().text_color(c(theme::TEXT_SECONDARY)).child(seconds(at.elapsed())));
    let fraction = fraction(COMPILED.done(), Kernels::total(), at.elapsed(), HELD);
    let band = div().h(px(theme::SPLASH_BAND)).flex_none().px(px(theme::SPACE_MD)).flex().flex_col().justify_center().gap(px(theme::SPACE_SM));
    let band = band.child(head).child(crate::ds::progress_of("starter", fraction));
    let band = band.child(div().h(px(theme::CAPTION_SIZE + theme::SPACE_XS)).text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).children(done));
    let starter = div().id("starter").absolute().inset_0().occlude().flex().flex_col().bg(c(theme::PANEL)).child(picture).child(band);
    starter.child(crate::ds::geom::probe("starter")).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_starter_gives_way_once_compiled_and_held() {
        assert!(opens(true, HELD, HELD));
        // Twins: compiled too soon, or held while the kernels still compile.
        assert!(!opens(true, HELD - Duration::from_millis(1), HELD));
        assert!(!opens(false, HELD * 3, HELD));
    }

    #[test]
    fn the_bar_follows_the_kernels_and_never_runs_ahead_of_the_picture() {
        assert_eq!(fraction(10, 10, HELD, HELD), 1.0);
        assert_eq!(fraction(5, 10, HELD, HELD), 0.5);
        assert!((fraction(10, 10, HELD / 4, HELD) - 0.25).abs() < 1e-6, "held a quarter, a quarter full");
        // Twin: no kernel to count is all done, held alone setting the bar.
        assert_eq!(fraction(0, 0, HELD, HELD), 1.0);
    }

    #[test]
    fn a_version_shows_its_own_picture_else_the_newest() {
        assert_eq!(picture("1.3.0"), 1);
        assert_eq!(picture("2.0.5"), PICTURES.len() - 1);
        // Twin: the oldest is no fallback.
        assert_ne!(picture("9.9.9"), 0);
        assert!(PICTURES.iter().all(|(_, jpeg, credit)| jpeg.starts_with(&[0xff, 0xd8]) && !credit.trim().is_empty()));
    }
}
