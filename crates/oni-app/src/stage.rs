//! The welcome's stage as the direction writes it: `Frame` is one picture's whole description, which the takes' maker
//! draws on the GPU (`examples/welcome_stage`) and the welcome reads for a gift's place. Nothing here is the GPU's.

use bytemuck::{Pod, Zeroable};

pub mod direction;
mod ease;
pub use ease::glide;
pub mod unwrap;

#[cfg(test)]
mod tests;

/// One gift as the shader reads it; the fields' meaning is `scene.wgsl`'s.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Gift {
    pub place: [f32; 4],
    pub pose: [f32; 4],
    pub lid: [f32; 4],
    pub tie: [f32; 4],
    pub bow: [f32; 4],
    pub shape: [f32; 4],
}

/// One picture of the stage; the fields' meaning is `scene.wgsl`'s.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Frame {
    pub view: [f32; 4],
    pub eye: [f32; 4],
    pub aim: [f32; 4],
    pub light: [f32; 4],
    pub lens: [f32; 4],
    pub show: [f32; 4],
    pub gifts: [Gift; 4],
}
