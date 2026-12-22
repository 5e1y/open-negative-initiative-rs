// Builds the vendored LibRaw: one pinned version on every platform, since a decoder change moves every render.
const SOURCES: &[&str] = &[
    "src/decoders/canon_600.cpp",
    "src/decoders/crx.cpp",
    "src/decoders/decoders_dcraw.cpp",
    "src/decoders/decoders_libraw.cpp",
    "src/decoders/decoders_libraw_dcrdefs.cpp",
    "src/decoders/dng.cpp",
    "src/decoders/fp_dng.cpp",
    "src/decoders/fuji_compressed.cpp",
    "src/decoders/generic.cpp",
    "src/decoders/kodak_decoders.cpp",
    "src/decoders/load_mfbacks.cpp",
    "src/decoders/nikonhe.cpp",
    "src/decoders/olympus14.cpp",
    "src/decoders/pana8.cpp",
    "src/decoders/smal.cpp",
    "src/decoders/sony_arw6.cpp",
    "src/decoders/sonycc.cpp",
    "src/decoders/unpack.cpp",
    "src/decoders/unpack_thumb.cpp",
    "src/decompressors/losslessjpeg.cpp",
    "src/demosaic/aahd_demosaic.cpp",
    "src/demosaic/ahd_demosaic.cpp",
    "src/demosaic/dcb_demosaic.cpp",
    "src/demosaic/dht_demosaic.cpp",
    "src/demosaic/misc_demosaic.cpp",
    "src/demosaic/xtrans_demosaic.cpp",
    "src/integration/dngsdk_glue.cpp",
    "src/integration/rawspeed_glue.cpp",
    "src/libraw_c_api.cpp",
    "src/libraw_datastream.cpp",
    "src/metadata/adobepano.cpp",
    "src/metadata/canon.cpp",
    "src/metadata/ciff.cpp",
    "src/metadata/cr3_parser.cpp",
    "src/metadata/epson.cpp",
    "src/metadata/exif_gps.cpp",
    "src/metadata/fuji.cpp",
    "src/metadata/hasselblad_model.cpp",
    "src/metadata/identify.cpp",
    "src/metadata/identify_tools.cpp",
    "src/metadata/kodak.cpp",
    "src/metadata/leica.cpp",
    "src/metadata/makernotes.cpp",
    "src/metadata/mediumformat.cpp",
    "src/metadata/minolta.cpp",
    "src/metadata/misc_parsers.cpp",
    "src/metadata/nikon.cpp",
    "src/metadata/normalize_model.cpp",
    "src/metadata/olympus.cpp",
    "src/metadata/p1.cpp",
    "src/metadata/pentax.cpp",
    "src/metadata/samsung.cpp",
    "src/metadata/sony.cpp",
    "src/metadata/tiff.cpp",
    "src/postprocessing/aspect_ratio.cpp",
    "src/postprocessing/dcraw_process.cpp",
    "src/postprocessing/mem_image.cpp",
    "src/postprocessing/postprocessing_aux.cpp",
    "src/postprocessing/postprocessing_utils.cpp",
    "src/postprocessing/postprocessing_utils_dcrdefs.cpp",
    "src/preprocessing/ext_preprocess.cpp",
    "src/preprocessing/raw2image.cpp",
    "src/preprocessing/subtract_black.cpp",
    "src/tables/cameralist.cpp",
    "src/tables/colorconst.cpp",
    "src/tables/colordata.cpp",
    "src/tables/wblists.cpp",
    "src/utils/curves.cpp",
    "src/utils/decoder_info.cpp",
    "src/utils/init_close_utils.cpp",
    "src/utils/open.cpp",
    "src/utils/phaseone_processing.cpp",
    "src/utils/read_utils.cpp",
    "src/utils/thumb_utils.cpp",
    "src/utils/utils_dcraw.cpp",
    "src/utils/utils_libraw.cpp",
    "src/write/apply_profile.cpp",
    "src/write/file_write.cpp",
    "src/write/tiff_writer.cpp",
    "src/x3f/x3f_parse_process.cpp",
    "src/x3f/x3f_utils_patched.cpp",
];

fn main() {
    let root = std::path::Path::new("libraw");
    let mut lib = cc::Build::new();
    lib.cpp(true).include(root).warnings(false).define("LIBRAW_NODLL", None);
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        lib.define("_CRT_SECURE_NO_WARNINGS", None).flag("/EHsc");
    }
    // LibRaw's demosaic and its passes over the frame run on every core where the toolchain carries OpenMP; their
    // tiles and rows are each written once, so the pixels are the same as on one core.
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let mut runtime = Vec::new();
    if os == "android" || os == "linux" {
        lib.flag("-fopenmp");
        if os == "android" {
            // The NDK's libomp and C++ runtime, linked in: a phone ships neither, and LibRaw alone calls them.
            let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
            let host = ndk_host();
            println!("cargo:rustc-link-search=native={}", ndk_omp(&host, &arch).display());
            println!("cargo:rustc-link-lib=static=omp");
            runtime.extend(["c++_static", "c++abi"]);
            // Copied apart: their own folder also holds a static libc, which the linker would take over the phone's.
            let (from, out) = (host.join(format!("sysroot/usr/lib/{arch}-linux-android")), std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()));
            for lib in &runtime {
                let name = format!("lib{lib}.a");
                std::fs::copy(from.join(&name), out.join(&name)).unwrap_or_else(|e| panic!("the NDK's {name}: {e}"));
            }
            println!("cargo:rustc-link-search=native={}", out.display());
            lib.cpp_link_stdlib(None);
        } else {
            println!("cargo:rustc-link-lib=gomp");
        }
    }
    for s in SOURCES {
        lib.file(root.join(s));
    }
    lib.file("csrc/stream.cpp").file("csrc/matrix.cpp").file("csrc/openmp.cpp");
    lib.compile("raw");
    // After LibRaw, whose calls the linker finds in what follows it.
    runtime.iter().for_each(|l| println!("cargo:rustc-link-lib=static={l}"));
    cc::Build::new().file("csrc/pinned.c").include(root).define("LIBRAW_NODLL", None).compile("oni_pinned");
    println!("cargo:rerun-if-changed=csrc/pinned.c");
    println!("cargo:rerun-if-changed=csrc/stream.cpp");
    println!("cargo:rerun-if-changed=csrc/matrix.cpp");
    println!("cargo:rerun-if-changed=csrc/openmp.cpp");
    println!("cargo:rerun-if-changed=LIBRAW_VERSION");
}

/// The NDK's toolchain for this machine, the compiler the build was handed in it.
fn ndk_host() -> std::path::PathBuf {
    let ndk = std::env::var("ANDROID_NDK_HOME").or_else(|_| std::env::var("ANDROID_NDK_ROOT")).expect("an Android build names its NDK");
    let prebuilt = std::path::Path::new(&ndk).join("toolchains/llvm/prebuilt");
    std::fs::read_dir(&prebuilt).expect("the NDK's toolchain").flatten().next().expect("a host toolchain").path()
}

/// The folder of the NDK's `libomp.a` for `arch`.
fn ndk_omp(host: &std::path::Path, arch: &str) -> std::path::PathBuf {
    let clang = std::fs::read_dir(host.join("lib/clang")).expect("the NDK's clang").flatten().next().expect("a clang version").path();
    clang.join("lib/linux").join(arch)
}
