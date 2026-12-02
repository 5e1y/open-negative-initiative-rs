//! How the hand exports: format, space, compression, quality, resize, HDR, greyscale, kept as one preference.

use oni_colour::Space;
use serde::{Deserialize, Serialize};

use crate::resize::Resize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Tiff16,
    Jpeg,
}

impl Format {
    pub const ALL: [Format; 2] = [Format::Tiff16, Format::Jpeg];

    /// The name the interface shows, also the format's identity.
    pub fn raw_value(self) -> &'static str {
        match self {
            Format::Tiff16 => "TIFF 16-bit",
            Format::Jpeg => "JPEG",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Format::Tiff16 => "tiff16",
            Format::Jpeg => "jpeg",
        }
    }

    pub fn file_extension(self) -> &'static str {
        match self {
            Format::Tiff16 => "tiff",
            Format::Jpeg => "jpg",
        }
    }

    pub fn bits(self) -> u32 {
        match self {
            Format::Tiff16 => 16,
            Format::Jpeg => 8,
        }
    }
}

/// Format and space are reached through setters, which keep ProPhoto on a TIFF either way round.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    format: Format,
    /// Also the working space the canvas is proofed in: Display P3, what Apple panels render.
    space: Space,
    /// Lossless ZIP compression of the TIFF. LZW is not offered: it inflates grainy 16-bit
    /// scans instead of shrinking them.
    pub compress_tiff: bool,
    pub jpeg_quality: f64,
    pub resize: Resize,
    /// Writes the JPEG with a flat gain map so HDR screens lift the picture; the pixels do not
    /// change. Honoured by the writer alone, and only on JPEG.
    pub hdr: bool,
    /// One grey channel, the colour file's luminance, for a batch of black and white photos alone: the
    /// export decides where it applies (`Settings::greyed`), the hand only whether it wants it.
    pub greyscale: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            format: Format::Jpeg,
            space: Space::DisplayP3,
            compress_tiff: true,
            jpeg_quality: 0.85,
            resize: Resize::Full,
            hdr: false,
            greyscale: false,
        }
    }
}

impl Settings {
    pub fn format(&self) -> Format {
        self.format
    }

    pub fn space(&self) -> &Space {
        &self.space
    }

    /// A JPEG leaves ProPhoto for Adobe RGB, the widest space eight bits carry without banding.
    pub fn set_format(&mut self, format: Format) {
        self.format = format;
        if format == Format::Jpeg && self.space.needs_sixteen_bits() {
            self.space = Space::AdobeRgb;
        }
    }

    /// ProPhoto takes the TIFF along.
    pub fn set_space(&mut self, space: Space) {
        self.space = space;
        if self.space.needs_sixteen_bits() {
            self.format = Format::Tiff16;
        }
    }

    pub fn writes_gain_map(&self) -> bool {
        self.hdr && self.format == Format::Jpeg
    }

    /// The settings a file is written with: greyscale only where `offered`, whatever the hand's choice.
    pub fn greyed(&self, offered: bool) -> Settings {
        Settings { greyscale: self.greyscale && offered, ..self.clone() }
    }

    /// Samples a pixel in the file: RGBA, or one grey.
    pub fn channels(&self) -> usize {
        if self.greyscale { 1 } else { 4 }
    }
}

// MARK: - The settings as one preference

pub const PREFERENCE_KEY: &str = "exportSettings";

/// Every field optional, so a document written before a field existed still reads.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Wire {
    #[serde(rename = "compressTIFF", skip_serializing_if = "Option::is_none")]
    compress_tiff: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    greyscale: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hdr: Option<bool>,
    #[serde(rename = "jpegQuality", skip_serializing_if = "Option::is_none")]
    jpeg_quality: Option<f64>,
    #[serde(rename = "resizeEdge", skip_serializing_if = "Option::is_none")]
    resize_edge: Option<String>,
    #[serde(rename = "resizePixels", skip_serializing_if = "Option::is_none")]
    resize_pixels: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    space: Option<String>,
}

impl Settings {
    /// The preference's text, compact JSON, every field written.
    pub fn raw_value(&self) -> String {
        let (edge, pixels) = match self.resize {
            Resize::Full => ("full", None),
            Resize::LongestEdge(n) => ("long", Some(n)),
            Resize::ShortestEdge(n) => ("short", Some(n)),
        };
        let wire = Wire {
            compress_tiff: Some(self.compress_tiff),
            format: Some(self.format.key().to_owned()),
            greyscale: Some(self.greyscale),
            hdr: Some(self.hdr),
            jpeg_quality: Some(self.jpeg_quality),
            resize_edge: Some(edge.to_owned()),
            resize_pixels: pixels,
            space: Some(self.space.key()),
        };
        serde_json::to_string(&wire).unwrap_or_default()
    }

    /// Decoded tolerantly: an absent or unknown key reads its default; text that is not the
    /// document at all reads as absent.
    pub fn from_raw_value(raw: &str) -> Option<Settings> {
        let wire: Wire = serde_json::from_str(raw).ok()?;
        let mut out = Settings::default();
        if let Some(value) = wire.format.as_deref().and_then(|k| Format::ALL.into_iter().find(|f| f.key() == k)) {
            out.format = value;
        }
        if let Some(value) = wire.space.as_deref().and_then(Space::from_key) {
            out.space = value;
        }
        if out.space.needs_sixteen_bits() {
            out.format = Format::Tiff16;
        }
        if let Some(value) = wire.compress_tiff {
            out.compress_tiff = value;
        }
        if let Some(value) = wire.jpeg_quality {
            out.jpeg_quality = value;
        }
        if let Some(value) = wire.hdr {
            out.hdr = value;
        }
        if let Some(value) = wire.greyscale {
            out.greyscale = value;
        }
        match (wire.resize_edge.as_deref(), wire.resize_pixels) {
            (Some("long"), Some(n)) if n > 0 => out.resize = Resize::LongestEdge(n),
            (Some("short"), Some(n)) if n > 0 => out.resize = Resize::ShortestEdge(n),
            _ => {}
        }
        Some(out)
    }
}
