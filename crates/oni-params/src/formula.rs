//! What a parameter applies: a term of one of the render's kernels, whose CPU reference stands beside it in
//! `oni-render`, or the tables and textures it lays.

/// The math a parameter moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formula {
    /// A term of `kernel` (`oni_render::kernel::<kernel>`), written as it applies.
    Kernel { kernel: &'static str, equation: &'static str },
    /// The tables or textures it lays, read by `kernel`.
    Textures { kernel: &'static str, textures: &'static str },
}

impl Formula {
    /// The kernel that applies it.
    pub fn kernel(self) -> &'static str {
        match self {
            Formula::Kernel { kernel, .. } | Formula::Textures { kernel, .. } => kernel,
        }
    }

    /// The equation, or the tables, in words.
    pub fn text(self) -> &'static str {
        match self {
            Formula::Kernel { equation, .. } => equation,
            Formula::Textures { textures, .. } => textures,
        }
    }
}
