//! Compiles the app's interface in Slint's interpreter and fails on any error, without building the app.
use std::path::Path;

fn main() {
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../oni-ui/ui");
    let mut failed = false;
    for file in ["app.slint", "help.slint"] {
        let result = oni_lab::compile(&ui.join(file));
        failed |= result.has_errors();
    }
    std::process::exit(i32::from(failed));
}
