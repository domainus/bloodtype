//! Still images as engines pass them around (a camera still, an image for the clipboard).

use crate::{OsError, OsResult};

/// A still image: straight-alpha RGBA, rows top first.
#[derive(Clone)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Rgba {
    /// The image as a PNG file. PNG rather than JPEG so a copy lands on the clipboard as an
    /// image every app pastes (Tinycast's choice too).
    pub fn png(&self) -> OsResult<Vec<u8>> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(|e| OsError::Failed(e.to_string()))?;
        writer.write_image_data(&self.pixels).map_err(|e| OsError::Failed(e.to_string()))?;
        writer.finish().map_err(|e| OsError::Failed(e.to_string()))?;
        Ok(out)
    }
}
