//! Extract one bounded cover from the audio stream inside the decoder sandbox.
use gst::prelude::*;
use image::{ImageReader, RgbaImage};
use std::io::Cursor;

pub fn read(audio: &gstreamer_app::AppSink) -> Option<RgbaImage> {
    let pad = audio.static_pad("sink")?;
    for index in 0..16 {
        let event = pad.sticky_event::<gst::event::Tag>(index)?;
        let tags = event.tag();
        let sample = tags
            .get::<gst::tags::Image>()
            .or_else(|| tags.get::<gst::tags::PreviewImage>());
        if let Some(sample) = sample
            && let Some(buffer) = sample.get().buffer()
            && buffer.size() <= 8 * 1024 * 1024
            && let Ok(data) = buffer.map_readable()
            && let Some(cover) = decode(&data)
        {
            return Some(cover);
        }
    }
    None
}

fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let mut pixels = image.thumbnail(512, 512).into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(pixels)
}
