//! Manuscript image caching, inline token rendering, spacing heights, and
//! overlay card coordination for the prose editor.

mod cache;
mod cards;
mod token;

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui_kit::*;
use longhand_core::markdown::images::{ImageSpan, ImageSpanKind, find_images, insert_image_edit};
use longhand_core::media::{self, ImageMetrics};
use longhand_core::num::LossyFrom;

use super::ProseEditor;

pub(crate) use cache::CachedMedia;
use cache::{CacheEntry, MediaCache};
pub(crate) use cards::render_image_cards;
pub(crate) use token::render_token_with_images;

/// Editor state for manuscript images in the current document.
#[derive(Default)]
pub(crate) struct ImageLayer {
    pub(super) root: Option<PathBuf>,
    pub(super) spans: Vec<ImageSpan>,
    cache: MediaCache,
    /// Line index of a `::: spread` block temporarily revealed for text editing.
    pub(super) revealed_spread: Option<usize>,
    /// Currently open image popover, if any.
    pub(super) popover: Option<super::image_popover::ImagePopover>,
}

impl ImageLayer {
    pub(super) fn cached(&self, path: &str) -> Option<&CachedMedia> {
        self.cache.get(path)
    }

    pub(super) fn metrics(&self, path: &str) -> Option<&ImageMetrics> {
        match self.cached(path) {
            Some(CachedMedia::Ready { metrics, .. }) => Some(metrics),
            Some(CachedMedia::Loading | CachedMedia::Missing) | None => None,
        }
    }

    pub(super) fn refresh_spans(&mut self, text: &str) {
        self.spans = find_images(text);
        // Drop revealed spread state if the block is gone.
        if let Some(line) = self.revealed_spread
            && !self.spans.iter().any(|s| s.kind.is_block() && s.lines.start == line)
        {
            self.revealed_spread = None;
        }
    }

    pub(super) fn invalidate(&mut self, path: &str) {
        self.cache.remove(path);
    }

    /// Collect all media paths referenced by `self.spans`.
    fn referenced_paths(&self) -> Vec<String> {
        let mut paths = Vec::new();
        for span in &self.spans {
            match &span.kind {
                ImageSpanKind::Inline(img) => paths.push(img.path.clone()),
                ImageSpanKind::Figure(longhand_core::manuscript::Figure::Block { path, .. }) => {
                    paths.push(path.clone());
                }
                ImageSpanKind::Figure(
                    longhand_core::manuscript::Figure::Plate { image, .. }
                    | longhand_core::manuscript::Figure::PanoramicSpread { image, .. },
                ) => {
                    paths.push(image.path.clone());
                }
                ImageSpanKind::Figure(longhand_core::manuscript::Figure::PairedSpread {
                    verso, recto, ..
                }) => {
                    for side in [verso, recto] {
                        if let longhand_core::manuscript::SpreadSide::Image(img) = side {
                            paths.push(img.path.clone());
                        }
                    }
                }
            }
        }
        paths.sort();
        paths.dedup();
        paths
    }

    /// Return `(start_line, end_line, total_rows)` for every concealed block image.
    pub(super) fn block_heights(&self, column_px: f32, row_px: f32) -> Vec<(usize, usize, f32)> {
        if row_px <= 0. {
            return Vec::new();
        }
        let content_w = (column_px - 2. * super::TEXT_PADDING).max(160.);
        let mut out = Vec::new();
        for span in &self.spans {
            if !span.kind.is_block() {
                continue;
            }
            if self.revealed_spread == Some(span.lines.start) {
                continue;
            }
            let target_px = card_height_px(&span.kind, content_w, self);
            out.push((span.lines.start, span.lines.end, (target_px / row_px).max(1.)));
        }
        out
    }

    /// Range concealed by block images (split per line so tokens never cross `\n`).
    pub(super) fn concealed_block_ranges(&self, text: &str) -> Vec<Range<usize>> {
        let mut out = Vec::new();
        for span in &self.spans {
            if !span.kind.is_block() || self.revealed_spread == Some(span.lines.start) {
                continue;
            }
            let start = text.floor_char_boundary(span.range.start.min(text.len()));
            let end = text.floor_char_boundary(span.range.end.min(text.len()));
            let Some(chunk) = text.get(start..end) else { continue };
            let mut offset = start;
            for line in chunk.split_inclusive('\n') {
                let trimmed = line.trim_end_matches(['\n', '\r']);
                if !trimmed.is_empty() {
                    out.push(offset..offset + trimmed.len());
                }
                offset += line.len();
            }
        }
        out
    }
}

/// Desired display height in pixels for a block image card.
pub(super) fn card_height_px(kind: &ImageSpanKind, content_w: f32, layer: &ImageLayer) -> f32 {
    use longhand_core::manuscript::Figure;
    let aspect = |path: &str, default: f32| -> f32 {
        layer
            .metrics(path)
            .filter(|m| m.width > 0 && m.height > 0)
            .map_or(default, |m| f32::lossy_from(m.height) / f32::lossy_from(m.width))
    };
    match kind {
        ImageSpanKind::Inline(_) => 0.,
        ImageSpanKind::Figure(Figure::Block { path, caption, width_pct, .. }) => {
            let draw_w = content_w * (f32::from(*width_pct) / 100.);
            let img_h = (draw_w * aspect(path, 0.6)).clamp(120., 250.);
            let extra = if caption.as_deref().is_some_and(|c| !c.is_empty()) { 30. } else { 12. };
            (img_h + extra).clamp(140., 280.)
        }
        ImageSpanKind::Figure(Figure::Plate { .. }) => 240.,
        ImageSpanKind::Figure(Figure::PanoramicSpread { image, .. }) => {
            (content_w * aspect(&image.path, 0.42)).clamp(180., 260.)
        }
        ImageSpanKind::Figure(Figure::PairedSpread { .. }) => 220.,
    }
}

/// Check if an image file has a supported manuscript media extension.
pub(crate) fn is_media_path(path: &Path) -> bool {
    media::is_media(path)
}

/// Derive a clean human alt/stem string from a file path.
pub(crate) fn file_stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("image")
        .replace(['-', '_'], " ")
}

impl ProseEditor {
    /// Set the project root used to resolve and load `media/` image previews.
    pub fn set_project_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.images.root == root {
            return;
        }
        self.images.root = root;
        self.images.cache.clear();
        self.ensure_images_loaded(cx);
        if !self.defer_sync {
            self.sync_spacing(cx);
            cx.notify();
        }
    }

    /// Re-scan `self.text` for manuscript images and kick off background loads.
    pub(super) fn refresh_images(&mut self, cx: &mut Context<Self>) {
        self.images.refresh_spans(&self.text);
        self.ensure_images_loaded(cx);
    }

    /// Spawn background loads for any referenced `media/` paths not yet cached.
    pub(super) fn ensure_images_loaded(&mut self, cx: &mut Context<Self>) {
        if self.block_suggesting(cx) { return; }
        let Some(root) = self.images.root.clone() else { return };
        for path in self.images.referenced_paths() {
            let needs_load = match self.images.cache.entry(&path) {
                None => true,
                Some(CacheEntry { state: CachedMedia::Loading, .. }) => false,
                Some(CacheEntry { mtime, .. }) => {
                    let disk_mtime = media::file_path(&root, &path)
                        .ok()
                        .and_then(|p| fs::metadata(p).ok())
                        .and_then(|m| m.modified().ok());
                    disk_mtime != *mtime
                }
            };
            if !needs_load {
                continue;
            }
            self.images.cache.insert(path.clone(), None, CachedMedia::Loading);
            let root_bg = root.clone();
            let path_bg = path.clone();
            let task = cx.background_spawn(async move { cache::load_media_file(&root_bg, &path_bg) });
            cx.spawn(async move |this, cx| {
                let result = task.await;
                this.update(cx, |editor, cx| {
                    match result {
                        Ok((mtime, image, metrics)) => {
                            editor.images.cache.insert(
                                path.clone(),
                                mtime,
                                CachedMedia::Ready { image, metrics },
                            );
                        }
                        Err(()) => {
                            editor.images.cache.insert(path.clone(), None, CachedMedia::Missing);
                        }
                    }
                    editor.sync_spacing(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }

    /// Import an external (or `research/`) file into `media/` and insert it at the cursor.
    pub(crate) fn import_and_insert_image(
        &mut self,
        source: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.images.root.clone() else { return };
        let stem = file_stem(&source);
        let task = cx.background_spawn(async move { media::add_file(&root, &source) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            cx.update(|window, cx| {
                this.update(cx, |editor, cx| {
                    let Ok(rel_path) = result else { return };
                    editor.insert_media_path(&rel_path, &stem, window, cx);
                })
                .ok();
            })
            .ok();
        })
        .detach();
    }

    /// Insert an already-imported `media/...` path at the cursor and open its popover.
    pub(crate) fn insert_media_path(
        &mut self,
        rel_path: &str,
        stem: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.block_suggesting(cx) { return; }
        let cursor = self.state.read(cx).selected_range().end;
        let edit = insert_image_edit(&self.text, cursor, rel_path, stem);
        let inserted_start = edit.selection.start;
        self.apply(edit, window, cx);
        self.images.invalidate(rel_path);
        self.ensure_images_loaded(cx);
        if let Some(idx) = self
            .images
            .spans
            .iter()
            .position(|s| s.range.start <= inserted_start && inserted_start <= s.range.end)
        {
            self.open_image_popover(idx, window, cx);
        }
    }

    /// Open the image popover for the image span at `index`.
    pub(crate) fn open_image_popover(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(span) = self.images.spans.get(index).cloned() else { return };
        let popover = super::image_popover::ImagePopover::new(span, self.images.root.clone(), window, cx);
        self.images.popover = Some(popover);
        cx.notify();
    }

    /// Remove the image reference at `range` without deleting the file in `media/`.
    pub(crate) fn remove_image_at(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = self.text.floor_char_boundary(range.start.min(self.text.len()));
        let end = self.text.floor_char_boundary(range.end.min(self.text.len()));
        self.images.popover = None;
        self.apply(
            longhand_core::format::Edit {
                range: start..end,
                text: String::new(),
                selection: start..start,
            },
            window,
            cx,
        );
    }

    /// Temporarily reveal raw `::: spread` Markdown lines for direct editing.
    pub(crate) fn reveal_spread_text(
        &mut self,
        start_line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.images.revealed_spread = Some(start_line);
        self.sync_tokens(cx);
        self.sync_spacing(cx);
        if let Some(span) = self.images.spans.iter().find(|s| s.lines.start == start_line) {
            self.focus_at(span.range.start, window, cx);
        }
        cx.notify();
    }

    /// Re-conceal any temporarily revealed `::: spread` block.
    pub(crate) fn reconceal_spread_text(&mut self, cx: &mut Context<Self>) {
        if self.images.revealed_spread.take().is_some() {
            self.sync_tokens(cx);
            self.sync_spacing(cx);
            cx.notify();
        }
    }

    /// If the caret sits on a concealed block image line, open its popover.
    pub(super) fn on_enter_on_image(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let cursor = self.cursor(cx);
        let idx = self
            .images
            .spans
            .iter()
            .position(|s| s.kind.is_block() && s.range.start <= cursor && cursor <= s.range.end);
        if let Some(idx) = idx {
            self.open_image_popover(idx, window, cx);
            return true;
        }
        false
    }

    /// Drop handler for external image files dropped onto the prose editor.
    pub(super) fn on_drop_images(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let images: Vec<PathBuf> = paths
            .paths()
            .iter()
            .filter(|p| is_media_path(p))
            .cloned()
            .collect();
        if images.is_empty() {
            return;
        }
        cx.stop_propagation();
        for path in images {
            self.import_and_insert_image(path, window, cx);
        }
    }

    /// Open a file picker to choose an image, copy it into `media/`, and insert it.
    pub(super) fn on_insert_image(
        &mut self,
        _: &super::InsertImage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.block_suggesting(cx) || self.read_only || self.images.root.is_none() {
            return;
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            directory: None,
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Insert image".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(src) = paths.into_iter().next() else { return };
            if !is_media_path(&src) {
                return;
            }
            cx.update(|window, cx| {
                this.update(cx, |editor, cx| {
                    editor.import_and_insert_image(src, window, cx);
                })
                .ok();
            })
            .ok();
        })
        .detach();
    }
}
