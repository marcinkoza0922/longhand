//! Format transcoding for export targets (Typst PDF, EPUB 3, DOCX/ODT).

use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat, ImageReader};

use super::probe::MediaKind;
use crate::num::LossyFrom;
use crate::{Error, Result};

/// Export target that determines which image formats pass through unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Typst PDF: PNG, JPEG, GIF, SVG, WebP unchanged; BMP/TIFF -> PNG.
    Typst,
    /// EPUB 3: PNG, JPEG, GIF, SVG unchanged; WebP/BMP/TIFF -> PNG (alpha) or JPEG q90.
    Epub,
    /// DOCX & ODT: PNG, JPEG unchanged; WebP/GIF/BMP/TIFF -> PNG; SVG -> 300 DPI PNG.
    DocxOdt,
}

/// Image bytes ready for an export target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcoded {
    pub bytes: Vec<u8>,
    pub kind: MediaKind,
}

/// Maximum long-edge resolution when rasterizing SVGs for DOCX/ODT.
const MAX_SVG_RASTER_PX: u32 = 4096;
/// Print DPI used when rasterizing SVGs for DOCX/ODT.
const SVG_RASTER_DPI: f32 = 300.0;

/// Prepare `bytes` of format `kind` for `target`.
///
/// `target_width_in` is used when rasterizing SVGs for [`Target::DocxOdt`];
/// pass `None` to default to the SVG's intrinsic size capped at 4096 px.
pub fn for_target(
    path: &Path,
    bytes: &[u8],
    kind: MediaKind,
    target: Target,
    target_width_in: Option<f32>,
) -> Result<Transcoded> {
    match (target, kind) {
        (Target::Typst, MediaKind::Png | MediaKind::Jpeg | MediaKind::Gif | MediaKind::Svg | MediaKind::Webp)
        | (Target::Epub, MediaKind::Png | MediaKind::Jpeg | MediaKind::Gif | MediaKind::Svg)
        | (Target::DocxOdt, MediaKind::Png | MediaKind::Jpeg) => {
            Ok(Transcoded { bytes: bytes.to_vec(), kind })
        }
        (Target::Typst, MediaKind::Bmp | MediaKind::Tiff)
        | (Target::DocxOdt, MediaKind::Webp | MediaKind::Gif | MediaKind::Bmp | MediaKind::Tiff) => {
            let image = decode_raster(path, bytes, kind)?;
            Ok(Transcoded { bytes: encode_png(path, &image)?, kind: MediaKind::Png })
        }
        (Target::Epub, MediaKind::Webp | MediaKind::Bmp | MediaKind::Tiff) => {
            let image = decode_raster(path, bytes, kind)?;
            if has_transparency(&image) {
                Ok(Transcoded { bytes: encode_png(path, &image)?, kind: MediaKind::Png })
            } else {
                Ok(Transcoded { bytes: encode_jpeg(path, &image, 90)?, kind: MediaKind::Jpeg })
            }
        }
        (Target::DocxOdt, MediaKind::Svg) => {
            let png = rasterize_svg(path, bytes, target_width_in)?;
            Ok(Transcoded { bytes: png, kind: MediaKind::Png })
        }
    }
}

fn decode_raster(path: &Path, bytes: &[u8], kind: MediaKind) -> Result<DynamicImage> {
    let format = match kind {
        MediaKind::Png => ImageFormat::Png,
        MediaKind::Jpeg => ImageFormat::Jpeg,
        MediaKind::Webp => ImageFormat::WebP,
        MediaKind::Gif => ImageFormat::Gif,
        MediaKind::Bmp => ImageFormat::Bmp,
        MediaKind::Tiff => ImageFormat::Tiff,
        MediaKind::Svg => return Err(Error::image(path, "expected raster image")),
    };
    ImageReader::with_format(Cursor::new(bytes), format)
        .decode()
        .map_err(|e| Error::image(path, format!("can't decode image ({e})")))
}

fn encode_png(path: &Path, image: &DynamicImage) -> Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    image
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|e| Error::image(path, format!("can't encode PNG ({e})")))?;
    Ok(out.into_inner())
}

fn encode_jpeg(path: &Path, image: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let rgb = image.to_rgb8();
    let mut out = Vec::new();
    rgb.write_with_encoder(JpegEncoder::new_with_quality(&mut out, quality))
        .map_err(|e| Error::image(path, format!("can't encode JPEG ({e})")))?;
    Ok(out)
}

fn has_transparency(image: &DynamicImage) -> bool {
    if !image.color().has_alpha() {
        return false;
    }
    if let Some(buf) = image.as_rgba8() {
        return buf.pixels().any(|p| {
            let [_, _, _, a] = p.0;
            a < u8::MAX
        });
    }
    if let Some(buf) = image.as_luma_alpha8() {
        return buf.pixels().any(|p| {
            let [_, a] = p.0;
            a < u8::MAX
        });
    }
    if let Some(buf) = image.as_rgba16() {
        return buf.pixels().any(|p| {
            let [_, _, _, a] = p.0;
            a < u16::MAX
        });
    }
    image.to_rgba32f().pixels().any(|p| {
        let [_, _, _, a] = p.0;
        a < 1.0
    })
}

fn rasterize_svg(path: &Path, data: &[u8], target_width_in: Option<f32>) -> Result<Vec<u8>> {
    let opts = resvg::usvg::Options { resources_dir: None, ..resvg::usvg::Options::default() };
    let resolvers = resvg::usvg::Resolvers::default();
    let tree = resvg::usvg::Tree::from_data(data, &opts, &resolvers)
        .map_err(|e| Error::image(path, format!("invalid SVG ({e})")))?;
    let size = tree.size();
    let (src_w, src_h) = (size.width().max(1.0), size.height().max(1.0));
    let raw_scale = match target_width_in {
        Some(w_in) if w_in > 0.0 => (w_in * SVG_RASTER_DPI) / src_w,
        Some(_) | None => 1.0,
    };
    let max_edge = (src_w * raw_scale).max(src_h * raw_scale);
    let scale = if max_edge > f32::lossy_from(MAX_SVG_RASTER_PX) {
        raw_scale * (f32::lossy_from(MAX_SVG_RASTER_PX) / max_edge)
    } else {
        raw_scale
    };
    let px_w = u32::lossy_from((src_w * scale).ceil().max(1.0)).clamp(1, MAX_SVG_RASTER_PX);
    let px_h = u32::lossy_from((src_h * scale).ceil().max(1.0)).clamp(1, MAX_SVG_RASTER_PX);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px_w, px_h)
        .ok_or_else(|| Error::image(path, "SVG rasterization dimensions out of range"))?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|e| Error::image(path, format!("can't encode rasterized SVG ({e})")))
}
