//! Probing and converting images added to `research/`: decode and resize
//! with `image` (Lanczos3), encode lossy WebP with libwebp (`webp`), JPEG and
//! the other formats with `image`.
//!
//! Plain functions with no shared state, so the app can run them on a
//! background thread.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use image::codecs::gif::GifDecoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::webp::WebPDecoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{AnimationDecoder as _, DynamicImage, ImageDecoder as _, ImageFormat, ImageReader, RgbImage};

use crate::num::LossyFrom;
use crate::{Error, Result};

/// What [`probe`] finds out about an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageInfo {
    /// Width and height as shown, after the file's orientation (EXIF).
    pub width: u32,
    pub height: u32,
    /// The file's size.
    pub bytes: u64,
    /// Some pixel isn't fully opaque (an alpha channel alone doesn't count).
    pub has_alpha: bool,
    /// A GIF or WebP with more than one frame. These are never converted.
    pub animated: bool,
}

/// The format an image is converted to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// The original format (re-encoded only if it is scaled down).
    Keep,
    /// Lossy WebP, keeping transparency.
    Webp,
    /// JPEG; transparency is filled with white.
    Jpeg,
}

/// The two answers of the image dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub format: Format,
    /// The largest long edge in pixels, or `None` to keep the resolution.
    pub max_edge: Option<u32>,
}

/// An image as it will be written into the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    /// The file's contents: the original bytes when nothing had to change.
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// The file's extension, without the dot: `webp` or `jpg` for a new
    /// format, otherwise the original file's own (`JPEG` stays `JPEG`).
    pub extension: String,
}

/// Width, height, alpha and animation of the image at `path`, without
/// decoding its pixels unless it has an alpha channel to check.
pub fn probe(path: &Path) -> Result<ImageInfo> {
    let data = fs::read(path).map_err(|e| Error::io(path, e))?;
    let format = guess_format(path, &data)?;
    let animated = is_animated(path, &data, format)?;
    let Header { width, height, alpha_channel } = header(path, &data, format)?;
    let has_alpha = alpha_channel && {
        let image = decode(path, &data, format)?;
        has_transparency(&image)
    };
    let bytes = u64::try_from(data.len()).unwrap_or(u64::MAX);
    Ok(ImageInfo { width, height, bytes, has_alpha, animated })
}

/// The image at `path` converted as `choice` says, WebP and JPEG at
/// `quality` (1–100). It is never scaled up, and an animated image, or one
/// that keeps its format and size, comes back as its original bytes.
pub fn convert(path: &Path, choice: &Choice, quality: u8) -> Result<Converted> {
    let data = fs::read(path).map_err(|e| Error::io(path, e))?;
    let format = guess_format(path, &data)?;
    let original_extension =
        path.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| default_extension(format));
    if is_animated(path, &data, format)? {
        let Header { width, height, .. } = header(path, &data, format)?;
        return Ok(Converted { bytes: data, width, height, extension: original_extension });
    }
    let image = decode(path, &data, format)?;
    let (width, height) = (image.width(), image.height());
    let target = target_size(width, height, choice.max_edge);
    let target_format = match choice.format {
        Format::Keep => format,
        Format::Webp => ImageFormat::WebP,
        Format::Jpeg => ImageFormat::Jpeg,
    };
    if target.is_none() && target_format == format {
        return Ok(Converted { bytes: data, width, height, extension: original_extension });
    }
    let image = match target {
        Some((w, h)) => image.resize_exact(w, h, FilterType::Lanczos3),
        None => image,
    };
    let quality = quality.clamp(1, 100);
    // `ImageFormat` is non-exhaustive, so these are comparisons, not a match.
    let bytes = if target_format == ImageFormat::WebP {
        encode_webp(path, &image, quality)?
    } else if target_format == ImageFormat::Jpeg {
        encode_jpeg(path, &image, quality)?
    } else {
        encode_as(path, &image, target_format)?
    };
    let extension = if target_format == format { original_extension } else { default_extension(target_format) };
    Ok(Converted { bytes, width: image.width(), height: image.height(), extension })
}

/// The size an image `width`×`height` is scaled down to so its long edge is
/// at most `max_edge`, keeping its aspect ratio; `None` if it already fits.
fn target_size(width: u32, height: u32, max_edge: Option<u32>) -> Option<(u32, u32)> {
    let max_edge = max_edge?.max(1);
    let long = width.max(height);
    if long <= max_edge {
        return None;
    }
    let short = width.min(height);
    let (long_u, short_u, max_u) = (u64::from(long), u64::from(short), u64::from(max_edge));
    let scaled = u32::lossy_from((short_u * max_u + long_u / 2) / long_u).max(1);
    Some(if width >= height { (max_edge, scaled) } else { (scaled, max_edge) })
}

pub(super) fn guess_format(path: &Path, data: &[u8]) -> Result<ImageFormat> {
    let reader = ImageReader::new(Cursor::new(data)).with_guessed_format().map_err(|e| Error::io(path, e))?;
    reader.format().ok_or_else(|| Error::image(path, "not an image Longhand can read"))
}

fn reader<'a>(path: &Path, data: &'a [u8], format: ImageFormat) -> Result<ImageReader<Cursor<&'a [u8]>>> {
    if !format.reading_enabled() {
        return Err(Error::image(path, format!("can't read {} images", default_extension(format))));
    }
    Ok(ImageReader::with_format(Cursor::new(data), format))
}

/// What an image's header says, read without decoding its pixels.
pub(super) struct Header {
    /// Width and height as shown, after the orientation (EXIF).
    pub(super) width: u32,
    pub(super) height: u32,
    /// The pixels have an alpha channel (which may still be all opaque).
    alpha_channel: bool,
}

pub(super) fn header(path: &Path, data: &[u8], format: ImageFormat) -> Result<Header> {
    let mut decoder = reader(path, data, format)?.into_decoder().map_err(|e| unreadable(path, e))?;
    let (width, height) = oriented(decoder.dimensions(), orientation(&mut decoder));
    Ok(Header { width, height, alpha_channel: decoder.color_type().has_alpha() })
}

/// The image's pixels, turned as its orientation (EXIF) says.
pub(super) fn decode(path: &Path, data: &[u8], format: ImageFormat) -> Result<DynamicImage> {
    let mut decoder = reader(path, data, format)?.into_decoder().map_err(|e| unreadable(path, e))?;
    let orientation = orientation(&mut decoder);
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| unreadable(path, e))?;
    image.apply_orientation(orientation);
    Ok(image)
}

fn orientation(decoder: &mut impl image::ImageDecoder) -> Orientation {
    // A broken orientation tag isn't worth refusing the image for.
    decoder.orientation().unwrap_or(Orientation::NoTransforms)
}

/// `(width, height)` as shown after `orientation`.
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

fn is_animated(path: &Path, data: &[u8], format: ImageFormat) -> Result<bool> {
    if format == ImageFormat::Gif {
        let decoder = GifDecoder::new(Cursor::new(data)).map_err(|e| unreadable(path, e))?;
        Ok(decoder.into_frames().take(2).count() > 1)
    } else if format == ImageFormat::WebP {
        Ok(WebPDecoder::new(Cursor::new(data)).map_err(|e| unreadable(path, e))?.has_animation())
    } else {
        Ok(false)
    }
}

/// Whether some pixel of `image` isn't fully opaque.
fn has_transparency(image: &DynamicImage) -> bool {
    if !image.color().has_alpha() {
        return false;
    }
    if let Some(buffer) = image.as_rgba8() {
        return buffer.pixels().any(|p| p.0[3] < u8::MAX);
    }
    if let Some(buffer) = image.as_luma_alpha8() {
        return buffer.pixels().any(|p| p.0[1] < u8::MAX);
    }
    if let Some(buffer) = image.as_rgba16() {
        return buffer.pixels().any(|p| p.0[3] < u16::MAX);
    }
    image.to_rgba32f().pixels().any(|p| p.0[3] < 1.)
}

fn encode_webp(path: &Path, image: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let (width, height) = (image.width(), image.height());
    let memory = if has_transparency(image) {
        let rgba = image.to_rgba8();
        webp::Encoder::from_rgba(rgba.as_raw(), width, height).encode_simple(false, f32::from(quality))
    } else {
        let rgb = image.to_rgb8();
        webp::Encoder::from_rgb(rgb.as_raw(), width, height).encode_simple(false, f32::from(quality))
    };
    let memory = memory.map_err(|e| Error::image(path, format!("can't convert to WebP ({e:?})")))?;
    Ok(memory.to_vec())
}

fn encode_jpeg(path: &Path, image: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let rgb = if has_transparency(image) { on_white(image) } else { image.to_rgb8() };
    let mut out = Vec::new();
    rgb.write_with_encoder(JpegEncoder::new_with_quality(&mut out, quality))
        .map_err(|e| Error::image(path, format!("can't convert to JPEG ({e})")))?;
    Ok(out)
}

/// `image` over a white background.
fn on_white(image: &DynamicImage) -> RgbImage {
    let rgba = image.to_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let blend = |c: u8| {
            let (c, a) = (u32::from(c), u32::from(a));
            u8::lossy_from((c * a + 255 * (255 - a) + 127) / 255)
        };
        image::Rgb([blend(r), blend(g), blend(b)])
    })
}

/// `image` in `format` with `image`'s own encoder, its colors converted to
/// what the encoder takes.
fn encode_as(path: &Path, image: &DynamicImage, format: ImageFormat) -> Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    image
        .write_to(&mut out, format)
        .map_err(|e| Error::image(path, format!("can't write {} ({e})", default_extension(format))))?;
    Ok(out.into_inner())
}

fn default_extension(format: ImageFormat) -> String {
    format.extensions_str().first().copied().unwrap_or("img").to_owned()
}

pub(super) fn unreadable(path: &Path, error: image::ImageError) -> Error {
    Error::image(path, format!("can't read the image ({error})"))
}

/// An oriented, bounded PNG for the viewer. The original stays on disk
/// unchanged, even for the formats the window system cannot display.
pub fn preview(path: &Path) -> Result<(u32, u32, Vec<u8>)> {
    let data = fs::read(path).map_err(|e| Error::io(path, e))?;
    let image = decode(path, &data, guess_format(path, &data)?)?;
    let (width, height) = (image.width(), image.height());
    let small = if width.max(height) > 2048 { image.thumbnail(2048, 2048) } else { image };
    let mut png = Cursor::new(Vec::new());
    small.write_to(&mut png, ImageFormat::Png).map_err(|e| unreadable(path, e))?;
    Ok((width, height, png.into_inner()))
}
