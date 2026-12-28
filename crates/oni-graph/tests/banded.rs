//! A render made a band or a piece at a time: the whole's pixels to the bit, at a share of its memory.

mod common;

use common::noise;
use oni_graph::stages::{BoxBlur3, Gain};
use oni_graph::{Graph, Image, Rect, Source};

const W: u32 = 512;
const H: u32 = 768;
/// A band an eighth of the frame.
const BAND: u64 = (W as u64 * H as u64) / 8;

fn graph(check: &str) -> Option<Graph> {
    Graph::new().map_err(|e| println!("SKIPPED {check}: {e}")).ok()
}

fn chain(s: &Source) -> Image {
    Image::new(s).then(Gain([2.0; 4])).then(BoxBlur3).then(BoxBlur3).then(Gain([0.5; 4]))
}

/// The pixels `make` gives of the chain on a graph of its own, and the most bytes its textures held past the source.
fn made(check: &str, make: impl Fn(&mut Graph, &Image) -> Vec<[f32; 4]>) -> Option<(Vec<[f32; 4]>, i64)> {
    let mut g = graph(check)?;
    let s = g.upload(W, H, &noise(W, H, 7)).expect("upload");
    let source = g.stats().live_bytes;
    let out = make(&mut g, &chain(&s));
    Some((out, g.stats().peak_bytes - source))
}

fn read(g: &mut Graph, s: &Source) -> Vec<[f32; 4]> {
    g.read_back(&[s]).expect("read").remove(0)
}

#[test]
fn a_render_kept_by_bands_is_the_whole_s_at_a_share_of_its_memory() {
    let banded = |most: u64| {
        move |g: &mut Graph, i: &Image| {
            let s = g.materialise_banded(i, most).expect("bands");
            read(g, &s)
        }
    };
    let check = "a_render_kept_by_bands";
    let Some((whole, all)) = made(check, |g, i| {
        let s = g.materialise(i).expect("whole");
        read(g, &s)
    }) else { return };
    let (bands, some) = made(check, banded(BAND)).expect("a graph");
    assert!(bands == whole, "a band's pixels are the whole's");
    let kept = i64::from(W * H) * 16;
    assert!((some - kept) * 3 < all - kept, "{some} bytes by bands, {all} whole, {kept} of them the render kept");
    // Twin: a band of the whole frame saves nothing.
    let (_, one) = made(check, banded(u64::MAX)).expect("a graph");
    assert!((one - kept) * 3 >= all - kept, "{one} bytes in one band, {all} whole");
}

#[test]
fn a_band_read_in_pieces_is_the_band_at_a_share_of_its_memory() {
    let bands = [Rect::new(0, 0, W, H / 2), Rect::new(0, (H / 2) as i32, W, H / 2)];
    let by = |most: u64| {
        move |g: &mut Graph, i: &Image| {
            let mut out = Vec::new();
            g.render_bands(i, &bands, most, |_, rows| {
                out.extend(rows.as_chunks::<4>().0.iter().copied());
                true
            })
            .expect("bands");
            out
        }
    };
    let check = "a_band_read_in_pieces";
    let Some((whole, all)) = made(check, by(u64::MAX)) else { return };
    let (pieces, some) = made(check, by(BAND)).expect("a graph");
    assert!(pieces == whole, "a piece's pixels are its band's");
    assert!(some * 2 < all, "{some} bytes in pieces, {all} by whole bands");
    // Twin: pieces the size of a band are the band.
    let (_, same) = made(check, by(u64::from(W * H / 2))).expect("a graph");
    assert_eq!(same, all);
}
