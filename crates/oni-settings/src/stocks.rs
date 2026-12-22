//! The film stocks and papers ONI knows, each one file (`file`): the shipped ones built from this crate's `stocks` folder,
//! the person's own adding or standing in by key; their catalogue (`catalogue`) is swapped whole while the app runs.

pub mod file;
mod catalogue;
mod entries;
mod order;
#[cfg(test)]
mod tests;

pub use catalogue::*;
pub use entries::*;

use crate::film::{FilmStockKind, FilmType};
pub use oni_packed::hash;
use oni_packed::Packed;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

mod shipped {
    include!(concat!(env!("OUT_DIR"), "/shipped_stocks.rs"));
}

/// The files built into the binary, by name and compressed: every stock's and paper's JSON and every canister's SVG.
pub fn shipped_files() -> &'static [Packed] {
    &shipped::SHIPPED
}

/// The shipped file `name` as its folder holds it.
pub fn shipped_file(name: &str) -> Option<Vec<u8>> {
    shipped_files().iter().find(|p| p.name == name).map(Packed::unpacked)
}

/// Where a file was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Shipped,
    /// The person's own file, in the support folder's `Stocks`.
    Own(PathBuf),
}

/// A file read and taken: its name, where it lies, what it holds and its bytes' hash, which a bake is keyed on.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub name: String,
    pub origin: Origin,
    pub file: file::File,
    pub hash: u64,
}

/// A file left out, with why.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Refusal {
    pub name: String,
    pub reason: String,
}

/// Two hashes as one.
pub(crate) fn mixed(a: u64, b: u64) -> u64 {
    (a ^ b.rotate_left(29)).wrapping_mul(0x0100_0000_01b3)
}

/// `text` kept for the app's life, one copy whatever reads it: a key or a name a file or a sidecar holds.
pub fn intern(text: &str) -> &'static str {
    static HELD: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut held = HELD.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = held.get(text) {
        return t;
    }
    let kept: &'static str = Box::leak(text.to_owned().into_boxed_str());
    held.insert(kept);
    kept
}

/// The shipped files read and their canisters, each canister left compressed until it is drawn; a shipped file that does
/// not read is left out, which its check catches.
pub fn shipped() -> (Vec<Loaded>, Vec<(String, Origin, Canister)>) {
    let (svgs, stocks): (Vec<&Packed>, Vec<&Packed>) = shipped_files().iter().partition(|p| p.name.ends_with(".svg"));
    let read = |p: &&'static Packed| Some(Loaded { name: p.name.to_string(), origin: Origin::Shipped, file: file::read(&p.unpacked()).ok()?, hash: p.hash });
    let canisters = svgs.into_iter().map(|p| (p.name.to_string(), Origin::Shipped, Canister::shipped(p))).collect();
    // Five megabytes of JSON that every launch waits on: a share of the files on each core.
    let share = stocks.len().div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get())).max(1);
    let files = std::thread::scope(|scope| {
        let parts: Vec<_> = stocks.chunks(share).map(|of| scope.spawn(move || of.iter().filter_map(read).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().expect("a shipped file reads or is left out")).collect()
    });
    (files, canisters)
}

/// The catalogue in use, none until one is asked or installed: the shipped files' takes megabytes of JSON to read.
static CURRENT: RwLock<Option<Arc<Catalogue>>> = RwLock::new(None);

/// The catalogue in use: the shipped files' until the app reads the person's.
pub fn current() -> Arc<Catalogue> {
    if let Some(catalogue) = CURRENT.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return catalogue.clone();
    }
    let mut current = CURRENT.write().unwrap_or_else(|e| e.into_inner());
    // A shipped file refused is left out, which the shipped catalogue's check catches.
    let read = || {
        let (files, canisters) = shipped();
        Arc::new(Catalogue::build(files, canisters).0)
    };
    current.get_or_insert_with(read).clone()
}

/// The SVG of `stock`'s canister: its own, its line's, else its type's generic; for a key no file defines (or none),
/// the generic of `film`, else the colour negative's.
pub fn canister_svg(stock: Option<&str>, film: Option<FilmType>) -> Option<Arc<[u8]>> {
    let catalogue = current();
    let svg = |kind: &FilmStockKind| kind.canister.and_then(|name| catalogue.canister(name)).map(Canister::svg);
    let generic = |kind: FilmType| catalogue.film(kind.generic()).and_then(svg);
    match stock.and_then(|key| catalogue.film(key)) {
        Some(kind) => svg(kind).or_else(|| generic(kind.kind)),
        None => generic(film.unwrap_or(FilmType::ColourNegative)),
    }
}

/// `catalogue` in use from now on, for every stock and paper read.
pub fn install(catalogue: Catalogue) -> Arc<Catalogue> {
    let catalogue = Arc::new(catalogue);
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(catalogue.clone());
    catalogue
}

/// A key type a sidecar stores: the key as written, read through the catalogue so a retired key reads as its entry's,
/// copied freely and compared by its text. `$default`, where given, is the key a sidecar storing none reads.
macro_rules! keyed {
    ($(#[$doc:meta])* $name:ident, $space:ident, $default:literal) => {
        $crate::stocks::keyed!($(#[$doc])* $name, $space);

        impl Default for $name {
            fn default() -> Self {
                Self($default)
            }
        }
    };
    ($(#[$doc:meta])* $name:ident, $space:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(&'static str);

        impl $name {
            pub const fn of(key: &'static str) -> Self {
                Self(key)
            }

            pub fn key(self) -> &'static str {
                self.0
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.0)
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.0)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let key = <String as serde::Deserialize>::deserialize(d)?;
                Ok(Self($crate::stocks::current().canonical($crate::stocks::Space::$space, &key)))
            }
        }
    };
}
pub(crate) use keyed;
