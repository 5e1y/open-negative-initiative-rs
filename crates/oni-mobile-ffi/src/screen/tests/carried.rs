//! A view carried by an animation: its frames lay pictures already rendered, and each end shows its own render alone.

use super::*;

/// A painter of `core`'s own GPU and engine, on no surface: what it keeps and lays is read, nothing is shown.
pub(super) fn painter(core: &Core) -> Painter {
    let s = &core.screens;
    Painter {
        device: s.device.clone(),
        queue: s.queue.clone(),
        engine: core.engine.clone(),
        negatives: core.negatives.clone(),
        display: display::Gpu::new(&s.device),
        blit: None,
        targets: Default::default(),
        whole: Default::default(),
        building: Default::default(),
        canvas: Default::default(),
        look: Default::default(),
        asked: Default::default(),
        shown: Default::default(),
        timed_out: false,
        in_flight: None,
        encoded: None,
        fitted: None,
        landing: None,
        short: Default::default(),
        definition: Default::default(),
        rest: Default::default(),
    }
}

/// `layers` as the surface would show them, its RGBA pixels.
fn seen(p: &Painter, blit: &mut Blit, layers: &[Layer]) -> Vec<u8> {
    let target = display::Gpu::target(&p.device, 120, 200);
    blit.draw(&p.device, &p.queue, &target.create_view(&Default::default()), Laying { size: (120.0, 200.0), srgb: false, layers });
    display::read_back(&p.device, &p.queue, &target, 120, 200).expect("the target read back")
}

/// The last job asked, on the view as it stands.
pub(super) fn asked(core: &Core) -> Job {
    core.screens.last.lock().expect("the last job").clone().expect("a job")
}

#[test]
fn a_view_carried_to_100_percent_and_back_lays_pictures_and_lands_on_its_render() {
    let Some((root, core)) = crate::roll::tests::prepared("carried") else { return crate::skipped("SKIPPED the view carried: no device") };
    core.ask_photo(0);
    core.open_photo(0).expect("a prepared photo");
    core.screens.view(|look| look.stage_on((120.0, 200.0), Bands::default()));
    let (mut p, mut blit) = (painter(&core), Blit::new(&core.screens.device, wgpu::TextureFormat::Rgba8Unorm));
    let fit = core.view();
    let near = core.toggled(40.0, 90.0);
    assert!(fit.scale.is_none() && near.scale == Some(1.0));
    // The photo whole, as the fitted view's own frame leaves it standing.
    assert_eq!(core.glide(fit), 0, "no surface, no frame to wait for");
    p.ready(&asked(&core)).expect("the fitted picture");
    core.glide(near);
    assert!(p.glided(&asked(&core)).is_some_and(|l| l.len() == 1), "before it stands, the photo whole alone");
    p.ready(&asked(&core)).expect("the picture at 100 %");
    let at = |s: f64| {
        core.set_view(Some(s), near.cx, near.cy, true);
        p.glided(&asked(&core)).expect("pictures alone")
    };
    let (start, midway, landed) = (at(0.4), at(0.6), at(1.0));
    assert_eq!((start.len(), landed.len()), (1, 2));
    assert!(midway[1].share > 0.0 && midway[1].share < 1.0, "it comes in on the way, {}", midway[1].share);
    assert_eq!(landed[1].share, 1.0);
    // Landed, the frame is the picture rendered for 100 % alone, pixel for pixel.
    let own = p.landing.as_ref().map(|s| Layer { photo: s.texture.clone(), over: None, laid: s.encoded.laid, share: 1.0 }).expect("it stands");
    let shown = seen(&p, &mut blit, &landed);
    assert_eq!(shown, seen(&p, &mut blit, std::slice::from_ref(&own)));
    // Twin: the photo whole stretched to 100 % is not that picture.
    assert_ne!(shown, seen(&p, &mut blit, &landed[..1]));
    // The view set where it was carried is the very one rendered, so its sharp frame asks the engine nothing new.
    core.set_view(near.scale, near.cx, near.cy, false);
    assert_eq!(p.landing.as_ref().map(|s| s.encoded.job.viewport), Some(asked(&core).viewport));
    // An edit made meanwhile lays none of these pictures.
    let mut edited = asked(&core);
    Arc::make_mut(&mut edited.settings).gains.stops[0] += 0.1;
    assert!(p.glided(&edited).is_none());
    // Settled, no way is left to lay.
    core.settle();
    assert!(p.glided(&asked(&core)).is_none());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_zoomed_picture_is_gone_at_fit_and_whole_before_its_own_scale() {
    assert_eq!(share(400.0, 1600.0, 400.0), 0.0);
    assert_eq!(share(400.0, 1600.0, 1600.0), 1.0);
    let way: Vec<f64> = (0..=20).map(|i| share(400.0, 1600.0, 400.0 * 4f64.powf(f64::from(i) / 20.0))).collect();
    assert!(way.is_sorted() && way.iter().any(|s| *s > 0.0 && *s < 1.0), "{way:?}");
    // Twin: a picture no larger than the fitted one adds nothing to it.
    assert_eq!(share(400.0, 400.0, 400.0), 0.0);
}
