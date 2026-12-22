//! The phone's library links only once every name it calls is found: Android's linker lets a missing one through, and
//! the phone then refuses to load the engine.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg-cdylib=-Wl,-z,defs");
    }
}
