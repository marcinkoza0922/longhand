//! Off-thread loading and caching of manuscript images from `media/`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::*;
use longhand_core::media::{self, ImageMetrics, MediaKind, Target};

/// Cached image asset keyed by project-relative `media/...` path and mtime.
#[derive(Clone)]
pub(crate) enum CachedMedia {
    Loading,
    Ready { image: Arc<Image>, metrics: ImageMetrics },
    Missing,
}

pub(super) struct CacheEntry {
    pub(super) mtime: Option<SystemTime>,
    pub(super) state: CachedMedia,
}

/// Simple mtime-aware cache of decoded manuscript images for a project root.
#[derive(Default)]
pub(super) struct MediaCache {
    entries: BTreeMap<String, CacheEntry>,
}

impl MediaCache {
    pub(super) fn get(&self, path: &str) -> Option<&CachedMedia> {
        self.entries.get(path).map(|e| &e.state)
    }

    pub(super) fn entry(&self, path: &str) -> Option<&CacheEntry> {
        self.entries.get(path)
    }

    pub(super) fn insert(&mut self, path: String, mtime: Option<SystemTime>, state: CachedMedia) {
        self.entries.insert(path, CacheEntry { mtime, state });
    }

    pub(super) fn remove(&mut self, path: &str) {
        self.entries.remove(path);
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Load and decode a media file off the UI thread.
pub(super) fn load_media_file(
    root: &Path,
    path: &str,
) -> Result<(Option<SystemTime>, Arc<Image>, ImageMetrics), ()> {
    let file = media::file_path(root, path).map_err(|_| ())?;
    let mtime = fs::metadata(&file).ok().and_then(|m| m.modified().ok());
    let bytes = fs::read(&file).map_err(|_| ())?;
    let hint = MediaKind::from_path(&file);
    let metrics = media::probe_bytes(&file, &bytes, hint).map_err(|_| ())?;
    let (format, data) = match metrics.kind {
        MediaKind::Png => (ImageFormat::Png, bytes),
        MediaKind::Jpeg => (ImageFormat::Jpeg, bytes),
        MediaKind::Webp => (ImageFormat::Webp, bytes),
        MediaKind::Gif => (ImageFormat::Gif, bytes),
        MediaKind::Svg => (ImageFormat::Svg, bytes),
        MediaKind::Bmp | MediaKind::Tiff => {
            let transcoded =
                media::for_target(&file, &bytes, metrics.kind, Target::Typst, None).map_err(|_| ())?;
            (ImageFormat::Png, transcoded.bytes)
        }
    };
    Ok((mtime, Arc::new(Image::from_bytes(format, data)), metrics))
}
