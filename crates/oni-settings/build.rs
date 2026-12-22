// Every file of the stocks' folder built into the binary, compressed: a stock or a paper ships by dropping its file there.
fn main() {
    const FOLDER: &str = "stocks";
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={FOLDER}");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let kept = |n: &str| (n.ends_with(".json") || n.ends_with(".svg")) && !n.starts_with('.');
    let table = oni_packed::pack_folder(FOLDER.as_ref(), &out, "SHIPPED", kept).expect("the stocks' folder compresses");
    std::fs::write(out.join("shipped_stocks.rs"), table).expect("the stocks' table writes");
}
