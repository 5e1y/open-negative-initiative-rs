//! The screen gamut's stripes, as the app's: the colours this screen cannot show striped on the canvas by the display
//! kernel, their phase walking at the kernel's pace while they show.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gpui::Context;
use oni_engine::display::{Params, Zebra};

use crate::studio::Studio;

/// Whether the canvas stripes what the screen cannot show; the render thread reads it.
pub static ON: AtomicBool = AtomicBool::new(false);
/// Whether a loop already offers the stripes' next phase, so a quick off and on never runs two.
static WALKING: AtomicBool = AtomicBool::new(false);
static CLOCK: OnceLock<Instant> = OnceLock::new();

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The display kernel's block striped where the texture lies, `placed` its corner and width in drawable pixels, so the
/// stripes keep one size on screen whatever the zoom.
pub fn laid(k: Params, placed: Option<(f64, f64, f64)>, texels: u32, height: u32) -> Params {
    if !on() {
        return k;
    }
    let started = *CLOCK.get_or_init(Instant::now);
    let (origin, stretch) = placed.map_or(((0.0, 0.0), 1.0), |(x, y, w)| ((x as f32, y as f32), (w / f64::from(texels.max(1))) as f32));
    let phase = oni_colour::gamut::phase(started.elapsed().as_secs_f64());
    k.striped(Zebra { origin, stretch, canvas_height: height.max(1) as f32, phase })
}

impl Studio {
    pub fn toggle_stripes(&mut self, cx: &mut Context<Self>) {
        let on = !on();
        ON.store(on, Ordering::Relaxed);
        self.offer();
        cx.notify();
        if !on || WALKING.swap(true, Ordering::Relaxed) {
            return;
        }
        let pace = Duration::from_secs_f64(1.0 / f64::from(oni_colour::gamut::FRAMES_PER_SECOND));
        cx.spawn(async move |this, cx| {
            while self::on() {
                cx.background_executor().timer(pace).await;
                if this.update(cx, |s, _| s.offer()).is_err() {
                    break;
                }
            }
            WALKING.store(false, Ordering::Relaxed);
        })
        .detach();
    }

    pub fn flip_stripes(&mut self, _: usize, cx: &mut Context<Self>) {
        self.toggle_stripes(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_engine::display::{self, Screen};
    use oni_engine::render::Device;

    #[test]
    fn the_stripes_lie_on_what_the_screen_cannot_show_alone() {
        let d = Device::open().expect("a GPU");
        let (w, h) = (32u32, 32u32);
        // A grey the screen shows on the left half, a white past its range on the right.
        let pixels: Vec<[f32; 4]> = (0..w * h).map(|i| if i % w < w / 2 { [0.5, 0.5, 0.5, 1.0] } else { [1.5, 1.5, 1.5, 1.0] }).collect();
        let source = crate::canvas_tests::upload(&d.device, &d.queue, &pixels, w, h).create_view(&Default::default());
        let kernel = display::Gpu::new(&d.device);
        let shown = |k: &Params| {
            let target = display::Gpu::target(&d.device, w, h);
            kernel.run(&d.device, &d.queue, &source, k, &target);
            display::read_back(&d.device, &d.queue, &target, w, h).expect("read back")
        };
        let half = |bytes: &[u8], right: bool| -> Vec<u8> {
            bytes.chunks_exact(4).enumerate().filter(|(i, _)| (*i as u32 % w >= w / 2) == right).flat_map(|(_, p)| p.to_vec()).collect()
        };
        let k = Params::new(Screen::DisplayP3, w, h, 11);
        let plain = shown(&k);
        ON.store(true, Ordering::Relaxed);
        let striped = shown(&laid(k, Some((0.0, 0.0, f64::from(w))), w, h));
        ON.store(false, Ordering::Relaxed);
        assert_eq!(half(&striped, false), half(&plain, false), "a colour the screen shows keeps its bytes");
        assert_ne!(half(&striped, true), half(&plain, true), "a white past the screen's range is striped");
        // Twin: off, the block is the plain one and the canvas holds no stripe.
        assert_eq!(shown(&laid(k, Some((0.0, 0.0, f64::from(w))), w, h)), plain);
    }
}
