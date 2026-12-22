// The virtual films' spectra built into the binary, laid as differences then compressed: 12 MB carried as 2.5.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let work = [("NEGATIVE_SPECTRA", "irradiance_xy_otsu2018.npy"), ("SHEET_SPECTRA", "irradiance_xy_tc.npy")].map(|(table, name)| {
        println!("cargo:rerun-if-changed=resources/film/{name}");
        let out = out.clone();
        std::thread::spawn(move || {
            let npy = std::fs::read(format!("resources/film/{name}")).expect("the spectra read");
            let laid = oni_packed::table::woven(&npy).expect("a table of half floats");
            format!("pub static {table}: oni_packed::Packed = {};\n", oni_packed::pack(&laid, &out, name).expect("the spectra write"))
        })
    });
    let source: String = work.into_iter().map(|w| w.join().expect("the spectra compress")).collect();
    std::fs::write(out.join("spectra.rs"), source).expect("the spectra's source writes");
}
