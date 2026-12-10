//! What a parameter applies: a term of one of the render's kernels, whose CPU reference stands beside it in
//! `oni-render`, the tables and textures it lays, or a step of the decode before any kernel.

/// The math a parameter moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formula {
    /// A term of `kernel` (`oni_render::kernel::<kernel>`), written as it applies.
    Kernel { kernel: &'static str, equation: &'static str },
    /// The tables or textures it lays, read by `kernel`.
    Textures { kernel: &'static str, textures: &'static str },
    /// A step of the decode on the processor (`oni_colour::source`), before any kernel reads the photo.
    Decode { reads: &'static str },
}

impl Formula {
    /// The kernel that applies it, `decode` for the decode's own step.
    pub fn kernel(self) -> &'static str {
        match self {
            Formula::Kernel { kernel, .. } | Formula::Textures { kernel, .. } => kernel,
            Formula::Decode { .. } => "decode",
        }
    }

    /// The equation, or the tables, in words.
    pub fn text(self) -> &'static str {
        match self {
            Formula::Kernel { equation, .. } => equation,
            Formula::Textures { textures, .. } => textures,
            Formula::Decode { reads } => reads,
        }
    }
}
