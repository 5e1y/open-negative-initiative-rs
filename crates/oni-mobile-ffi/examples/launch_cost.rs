//! `launch_cost <folder>`: what a launch of the phone's engine waits on, step by step, `folder` keeping its support and
//! caches files, so a second run measures a launch that finds what the first one kept.

use std::time::Instant;

fn main() {
    let folder = std::env::args().nth(1).expect("a folder of its own");
    let step = |name: &str, at: Instant| println!("{name:<34} {:>7.1} ms", at.elapsed().as_secs_f64() * 1e3);
    let at = Instant::now();
    let films = oni_settings::stocks::current().films().len();
    step(&format!("the {films} stocks read"), at);
    let at = Instant::now();
    let _ = oni_mobile_ffi::canister(Some("kodak-portra800".into()), None, 192);
    step("a canister drawn", at);
    let at = Instant::now();
    let _ = oni_pipeline::film::stock(oni_settings::VirtualStock::default());
    step("a colour film baked", at);
    let at = Instant::now();
    let core = oni_mobile_ffi::Core::new(format!("{folder}/support"), format!("{folder}/caches"), "en".into()).expect("an engine");
    step("the engine open", at);
    core.warmed();
    step("every kernel ready", at);
}
