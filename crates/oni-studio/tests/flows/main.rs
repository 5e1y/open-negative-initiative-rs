//! The studio's flows driven as a hand drives them, through its script: each check launches the studio on a roll of
//! its own, in support and caches folders of its own, then asserts on the states it wrote and the files it left.
//! The studio's window needs a screen and a GPU: the checks run on the Mac, where the studio is built and judged.
#![cfg(target_os = "macos")]

mod chrome;
mod colour;
mod common;
mod context;
mod copying;
mod digital;
mod editing;
mod exporting;
mod files;
mod gallery;
mod help;
mod history;
mod keys;
mod kit;
mod library;
mod notices;
mod organising;
mod overlays;
mod preparing;
mod projects;
mod quitting;
mod selection;
mod sliders;
mod telling;
mod tools;
mod wrapped;
