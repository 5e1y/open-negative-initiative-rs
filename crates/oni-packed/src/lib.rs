//! The files built into the binary, compressed by the build scripts and read back to the byte: the phone carries every
//! stock and spectrum at a quarter of its size.

pub mod table;

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use std::io::{Read, Write};

/// A file built in compressed, its whole length and its whole bytes' hash known without reading it.
#[derive(Debug, Clone, Copy)]
pub struct Packed {
    pub name: &'static str,
    pub bytes: &'static [u8],
    pub len: usize,
    pub hash: u64,
}

impl Packed {
    /// The file as it was built in.
    pub fn unpacked(&self) -> Vec<u8> {
        inflated(self.bytes, self.len)
    }
}

/// `bytes` compressed as small as the format allows: only a build script waits on it.
pub fn deflated(bytes: &[u8]) -> Vec<u8> {
    let mut out = ZlibEncoder::new(Vec::new(), Compression::best());
    out.write_all(bytes).expect("a write to memory holds");
    out.finish().expect("a write to memory holds")
}

/// What `deflated` was given, `len` bytes long. The bytes come with the binary, so damaged ones are a broken build.
pub fn inflated(bytes: &[u8], len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    ZlibDecoder::new(bytes).read_to_end(&mut out).expect("a file built in inflates");
    assert_eq!(out.len(), len, "a file built in comes back whole");
    out
}

/// FNV-1a over `bytes`: a file's identity across reads, never a secret.
pub fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// For a build script: each file of `folder` that `keep` takes, compressed into `out`, and the Rust source of
/// `pub static NAME: [Packed; N]` listing them by name. A failure names the file.
pub fn pack_folder(folder: &std::path::Path, out: &std::path::Path, table: &str, keep: impl Fn(&str) -> bool) -> std::io::Result<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)?.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| keep(n)).collect();
    names.sort();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let share = names.len().div_ceil(threads).max(1);
    let row = |name: &String| Ok(format!("    {},\n", pack(&std::fs::read(folder.join(name))?, out, name)?));
    let rows: Vec<std::io::Result<String>> = std::thread::scope(|s| {
        let work: Vec<_> = names.chunks(share).map(|part| s.spawn(move || part.iter().map(row).collect())).collect();
        work.into_iter().map(|w| w.join().expect("a file compresses")).collect()
    });
    let rows: String = rows.into_iter().collect::<std::io::Result<Vec<_>>>()?.concat();
    Ok(format!("pub static {table}: [oni_packed::Packed; {}] = [\n{rows}];\n", names.len()))
}

/// For a build script: `bytes` compressed into `out` as `name`, and the Rust source of its `Packed`.
pub fn pack(bytes: &[u8], out: &std::path::Path, name: &str) -> std::io::Result<String> {
    std::fs::write(out.join(format!("{name}.z")), deflated(bytes))?;
    let (len, hash) = (bytes.len(), hash(bytes));
    Ok(format!("oni_packed::Packed {{ name: {name:?}, bytes: include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{name}.z\")), len: {len}, hash: {hash:#x} }}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_comes_back_to_the_byte() {
        let text: Vec<u8> = (0..50_000u32).flat_map(|i| (i / 7).to_string().into_bytes()).collect();
        let small = deflated(&text);
        assert!(small.len() * 3 < text.len(), "{} of {}", small.len(), text.len());
        assert_eq!(inflated(&small, text.len()), text);
        // Twin: a file cut short is a broken build, never a file read by half.
        assert!(std::panic::catch_unwind(|| inflated(&small[..small.len() / 2], text.len())).is_err());
    }

    #[test]
    fn a_folder_s_table_names_each_file_kept() {
        let at = std::env::temp_dir().join(format!("oni-packed-{}", std::process::id()));
        std::fs::create_dir_all(&at).unwrap();
        for name in ["b.json", "a.json", "note.txt"] {
            std::fs::write(at.join(name), name.repeat(40)).unwrap();
        }
        let table = pack_folder(&at, &at, "FILES", |n| n.ends_with(".json")).unwrap();
        assert!(table.starts_with("pub static FILES: [oni_packed::Packed; 2]") && table.find("a.json") < table.find("b.json"), "{table}");
        assert!(table.contains(&format!("{:#x}", hash("a.json".repeat(40).as_bytes()))));
        assert_eq!(inflated(&std::fs::read(at.join("a.json.z")).unwrap(), 240), "a.json".repeat(40).as_bytes());
        // Twin: a file not kept is not in it.
        assert!(!table.contains("note.txt"));
        let _ = std::fs::remove_dir_all(&at);
    }
}
