//! Probing raster and SVG manuscript images for format and dimensions.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use image::metadata::Orientation;
use image::{ImageDecoder as _, ImageFormat, ImageReader};

use crate::num::LossyFrom;
use crate::{Error, Result};

/// Supported manuscript image formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Png,
    Jpeg,
    Webp,
    Gif,
    Bmp,
    Tiff,
    Svg,
}

impl MediaKind {
    /// Detect format from a file extension (case-insensitive).
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "webp" => Some(Self::Webp),
            "gif" => Some(Self::Gif),
            "bmp" => Some(Self::Bmp),
            "tif" | "tiff" => Some(Self::Tiff),
            "svg" => Some(Self::Svg),
            _ => None,
        }
    }

    /// Detect format from a path's extension.
    pub fn from_path(path: &Path) -> Option<Self> {
        path.extension().and_then(|e| e.to_str()).and_then(Self::from_extension)
    }

    /// Canonical lowercase file extension without the leading dot.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Gif => "gif",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
            Self::Svg => "svg",
        }
    }

    /// MIME media type for this format.
    pub const fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
            Self::Gif => "image/gif",
            Self::Bmp => "image/bmp",
            Self::Tiff => "image/tiff",
            Self::Svg => "image/svg+xml",
        }
    }

    pub(super) fn from_image_format(format: ImageFormat) -> Option<Self> {
        if format == ImageFormat::Png {
            Some(Self::Png)
        } else if format == ImageFormat::Jpeg {
            Some(Self::Jpeg)
        } else if format == ImageFormat::WebP {
            Some(Self::Webp)
        } else if format == ImageFormat::Gif {
            Some(Self::Gif)
        } else if format == ImageFormat::Bmp {
            Some(Self::Bmp)
        } else if format == ImageFormat::Tiff {
            Some(Self::Tiff)
        } else {
            None
        }
    }
}

/// Format and intrinsic dimensions of a manuscript image.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageMetrics {
    pub kind: MediaKind,
    /// Intrinsic pixel width (for SVG: viewBox width in CSS px, rounded up, >= 1).
    pub width: u32,
    /// Intrinsic pixel height (for SVG: viewBox height in CSS px, rounded up, >= 1).
    pub height: u32,
    pub bytes: u64,
}

/// Probe an image file on disk without decoding full raster pixels.
pub fn probe(path: &Path) -> Result<ImageMetrics> {
    let data = fs::read(path).map_err(|e| Error::io(path, e))?;
    let hint = MediaKind::from_path(path);
    probe_bytes(path, &data, hint)
}

/// Probe an image already loaded into memory.
pub fn probe_bytes(path: &Path, data: &[u8], kind_hint: Option<MediaKind>) -> Result<ImageMetrics> {
    let bytes = u64::try_from(data.len()).unwrap_or(u64::MAX);
    if kind_hint == Some(MediaKind::Svg) || looks_like_svg(data) {
        let (width, height) = probe_svg(path, data)?;
        return Ok(ImageMetrics { kind: MediaKind::Svg, width, height, bytes });
    }
    let reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(|e| Error::io(path, e))?;
    let format = reader
        .format()
        .ok_or_else(|| Error::image(path, "not an image Longhand can read"))?;
    let kind = MediaKind::from_image_format(format)
        .ok_or_else(|| Error::image(path, "unsupported manuscript image format"))?;
    let mut decoder = ImageReader::with_format(Cursor::new(data), format)
        .into_decoder()
        .map_err(|e| Error::image(path, format!("can't read image header ({e})")))?;
    let orient = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let (width, height) = oriented(decoder.dimensions(), orient);
    Ok(ImageMetrics { kind, width: width.max(1), height: height.max(1), bytes })
}

/// Cheap heuristic so SVG bytes without a hint are detected cleanly.
fn looks_like_svg(data: &[u8]) -> bool {
    let head = data.get(..data.len().min(512)).unwrap_or(data);
    let Ok(text) = std::str::from_utf8(head) else { return false };
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    trimmed.starts_with("<svg") || (trimmed.starts_with("<?xml") && text.contains("<svg"))
}

fn probe_svg(path: &Path, data: &[u8]) -> Result<(u32, u32)> {
    // Options::default() leaves image_href / resource loading disabled so
    // untrusted SVGs never read disk or network.
    let opts = resvg::usvg::Options { resources_dir: None, ..resvg::usvg::Options::default() };
    let resolvers = resvg::usvg::Resolvers::default();
    let tree = resvg::usvg::Tree::from_data(data, &opts, &resolvers)
        .map_err(|e| Error::image(path, format!("invalid SVG ({e})")))?;
    let size = tree.size();
    let width = u32::lossy_from(size.width().ceil().max(1.0));
    let height = u32::lossy_from(size.height().ceil().max(1.0));
    Ok((width.max(1), height.max(1)))
}

fn oriented((width, height): (u32, u32), orientation: Orientation) -> (u32, u32) {
    match orientation {
        Orientation::NoTransforms
        | Orientation::Rotate180
        | Orientation::FlipHorizontal
        | Orientation::FlipVertical => (width, height),
        Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH => {
            (height, width)
        }
    }
}
