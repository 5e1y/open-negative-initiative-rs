//! The proportions a measured roll reads again behind a base picked: when they land, and what an undo does of them.

use super::*;
use oni_settings::frame::Spreads;

struct Told(Arc<std::sync::atomic::AtomicU32>);
impl crate::Watcher for Told {
    fn landed(&self, _: u32) {}
    fn presented(&self, _: u32, _: u32) {}
    fn displayed(&self, _: crate::Displayed) {}
    fn shared(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
    fn refused(&self, _: String) {}
}

/// Each photo's proportions, the open one's as the screen has them and the others' as their sidecars do.
fn spreads(core: &Core) -> Vec<Option<Spreads>> {
    let open = core.lock().settings().roll_reference.as_ref().map(|r| r.spreads);
    (0..3).map(|i| open.filter(|_| i == 1).unwrap_or_else(|| kept(&core.path_of(i).unwrap()).roll_reference.unwrap().spreads)).collect()
}

/// A measured roll, photo 1 open, its base picked elsewhere since, and what it shared before.
fn picked(name: &str) -> Option<(PathBuf, Arc<Core>, Arc<std::sync::atomic::AtomicU32>, Option<Spreads>)> {
    let (root, core) = negatives(name)?;
    let told: Arc<std::sync::atomic::AtomicU32> = Arc::default();
    core.watch(Box::new(Told(told.clone())));
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    core.pick_base(0.05, 0.05).expect("a pick");
    core.measure_roll(Whites::Camps).expect("read together");
    core.behind.idle();
    let was = spreads(&core)[1];
    core.pick_base(0.9, 0.9).expect("another black");
    Some((root, core, told, was))
}

/// A pick answers on the proportions the roll had; its photos' own land on all of them once read, no step of their own, and
/// every step walked over since finds them.
#[test]
fn a_pick_waits_on_no_other_photo_and_what_they_say_lands_behind_it() {
    let Some((root, core, told, was)) = picked("shared-behind") else { return crate::skipped("SKIPPED the roll read behind a pick: no device") };
    assert_eq!(spreads(&core), [was; 3], "laid as it had them");
    assert!(core.reads_behind());
    let mut seen = std::collections::BTreeSet::new();
    while told.load(Ordering::Relaxed) == 0 {
        seen.extend(core.reading_behind());
    }
    core.behind.idle();
    // The tile told is one of the roll's, being read. Twin: once all are, none is.
    assert!(!seen.is_empty() && seen.iter().all(|i| *i < 3) && core.reading_behind().is_none() && !core.reads_behind(), "{seen:?}");
    assert_eq!(told.load(Ordering::Relaxed), 1);
    core.set_slider("lighting.exposure".into(), 0.6).expect("a slider");
    core.end_gesture();
    core.lay_shared();
    let now = spreads(&core);
    assert!(now[0] != was && now == [now[0]; 3], "{was:?} {now:?}");
    core.behind.idle();
    for i in [0, 2] {
        // Each Highlights is its lights' over the new proportions. Twin: over the old ones it reads elsewhere, on windows short
        // enough that these dark frames' lights ask for less than Highlights has.
        let path = core.path_of(i).unwrap();
        let on = windowed(&path, &kept(&path), &core.scanned());
        let read = |s: &PipelineSettings| oni_engine::measuring::white::read(&path, s, false).expect("a reading");
        let before = RollReference { spreads: was, ..on.roll_reference.clone().unwrap() };
        assert_eq!(on.auto_white_point, Some(read(&on)));
        let short = |s: &PipelineSettings| {
            let mut s = s.clone();
            for w in [&mut s.levels.red, &mut s.levels.green, &mut s.levels.blue] {
                w.white = w.black + 0.21 * (w.white - w.black);
            }
            read(&s)
        };
        assert_ne!(short(&on), short(&oni_core::balance::carried(&oni_settings::span::placed(before), &on)));
    }
    let exposure = core.lock().settings().print.exposure;
    core.undo();
    assert_ne!(core.lock().settings().print.exposure, exposure);
    assert_eq!(spreads(&core), now, "the step taken back held the old ones");
    // Twin: the pick taken back takes them with it.
    core.undo();
    assert_eq!(spreads(&core), [was; 3]);
    core.redo();
    core.redo();
    assert_eq!((spreads(&core), core.lock().settings().print.exposure), (now, exposure));
    let _ = std::fs::remove_dir_all(&root);
}

/// Asked before its photos are read, as an export does, the roll is read there and then.
#[test]
fn an_export_never_writes_the_old_proportions() {
    let Some((root, core, _, was)) = picked("shared-export") else { return crate::skipped("SKIPPED the export after a pick: no device") };
    let to = root.join("out");
    core.export(vec![0], true, Some(to.to_string_lossy().into_owned())).expect("written");
    let now = spreads(&core);
    assert!(now[0] != was && now == [now[0]; 3], "{was:?} {now:?}");
    let _ = std::fs::remove_dir_all(&root);
}
