//! Adding research and dealing with large files in the workspace
//! (`docs/design/version-control/milestone-9.md#adding-images`, `#large-files`):
//! Add research… and files dropped on the window, the image dialog's
//! answers, and the Large files dialog's actions.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::*;
use longhand_core::manifest::Versioning;
use longhand_core::research::{self, Choice, Convert, Converted, Downscale, Format, ImageSettings};
use longhand_core::vcs::HeldBack;

use super::Workspace;
use crate::config::{Config, ConfigDir};
use crate::large_files::{LargeFileAction, LargeFilesDialog};
use crate::research_dialog::{ImageChoice, ResearchDialog};

mod view;
mod gallery;
mod import;
mod documents;
mod deleting;
pub(super) use view::ResearchView;

actions!(
    workspace,
    [
        /// Copy files into the project's research folder, converting images if you like.
        AddResearch,
        /// Go to the next match in the open reference.
        NextReferenceMatch,
        /// Go to the previous match in the open reference.
        PreviousReferenceMatch,
        /// Add files beside the current item in Notes or Research.
        AddFiles,
        BrowseImages,
        /// Files held back from commits for their size, and what to do with them.
        LargeFiles,
    ]
);

impl Workspace {
    pub(crate) fn held_back(&self) -> &[HeldBack] {
        &self.held_back
    }

    pub(crate) fn versioning(&self) -> &Versioning {
        &self.project.manifest.versioning
    }

    /// The `[images]` settings in effect: the writer's, with the project's
    /// overrides.
    fn image_settings(&self, cx: &App) -> ImageSettings {
        cx.global::<Config>().images.with_overrides(&self.project.manifest.images)
    }

    pub(super) fn on_add_research(&mut self, _: &AddResearch, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_files(research::RESEARCH_DIR.to_owned(), None, window, cx);
    }

    pub(super) fn on_add_files(&mut self, _: &AddFiles, window: &mut Window, cx: &mut Context<Self>) {
        use super::import::{Destination, Scope};
        self.focused_location(Scope::Files, window, cx, |ws, target, window, cx| {
            if let Destination::Files(folder) = target {
                ws.choose_files(folder, None, window, cx);
            }
        });
    }

    /// Copy `paths` into `research/`: other files as they are, images as
    /// the image dialog (or the settings, if they answer both questions)
    /// says. Files dropped on the window come here too.
    #[cfg(test)]
    pub(crate) fn add_research(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.project.enable_item_links().unwrap();
        self.copy_files(research::RESEARCH_DIR.to_owned(), paths, None, window, cx);
    }

    fn copy_files(&mut self, folder: String, paths: Vec<PathBuf>, page: Option<longhand_core::note::NotePath>, window: &mut Window, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return self.report("Only files can be added to research, not folders.".into(), cx);
        }
        let (images, others): (Vec<PathBuf>, Vec<PathBuf>) = paths.into_iter().partition(|p| research::is_image(p));
        let settings = self.image_settings(cx);
        if images.is_empty() || !settings.asks() {
            let choice = Choice {
                format: settings.convert.answer().unwrap_or(Format::Keep),
                max_edge: settings.downscale.answer().flatten(),
            };
            let images = images.into_iter().map(|p| (p, None)).collect();
            return self.copy_research(folder, others, ImageChoice { choice, quality: settings.quality, images, remember_format: false, remember_size: false }, page, window, cx);
        }
        self.open_image_dialog(images, &settings, None, window, cx, move |this, answer, window, cx| {
            this.copy_research(folder.clone(), others.clone(), answer, page.clone(), window, cx);
        });
    }

    /// The image dialog for `images`; `shrink` is the held-back file being
    /// shrunk, if that's what it is for.
    fn open_image_dialog(
        &mut self,
        images: Vec<PathBuf>,
        settings: &ImageSettings,
        shrink: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        done: impl Fn(&mut Self, ImageChoice, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let count = images.len();
        let dialog = cx.new(|cx| ResearchDialog::new(images, settings, shrink.is_some(), cx));
        let this = cx.entity().downgrade();
        let first = Cell::new(true);
        let done = std::rc::Rc::new(done);
        let (title, ok) = match (&shrink, count) {
            (Some(path), _) => (format!("Shrink {path}"), "Shrink"),
            (None, 1) => ("Add an image to research".to_owned(), "Add"),
            (None, n) => (format!("Add {n} images to research"), "Add"),
        };
        window.open_dialog(cx, move |d, window, cx| {
            if first.replace(false) {
                window.focus(&dialog.focus_handle(cx), cx);
            }
            let (this, content, done) = (this.clone(), dialog.clone(), done.clone());
            d.title(title.clone())
                .w(px(620.))
                .child(dialog.clone())
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("image-ok").primary().label(ok))),
                )
                .on_ok(move |_, window, cx| {
                    let answer = content.read(cx).result();
                    this.update(cx, |this, cx| {
                        this.remember_image_answers(&answer, cx);
                        done(this, answer, window, cx);
                    })
                    .ok();
                    true
                })
        });
    }

    /// "Don't ask again": save the answers in `config.toml`'s `[images]`.
    fn remember_image_answers(&mut self, answer: &ImageChoice, cx: &mut Context<Self>) {
        let mut values = Vec::new();
        let mut images = cx.global::<Config>().images;
        if answer.remember_format {
            images.convert = match answer.choice.format {
                Format::Keep => Convert::Keep,
                Format::Webp => Convert::Webp,
                Format::Jpeg => Convert::Jpeg,
            };
            let word = match images.convert {
                Convert::Ask => "ask",
                Convert::Keep => "keep",
                Convert::Webp => "webp",
                Convert::Jpeg => "jpeg",
            };
            values.push(("convert", toml_edit::value(word)));
        }
        if answer.remember_size {
            let (downscale, item) = match answer.choice.max_edge {
                None => (Downscale::Keep, toml_edit::value("keep")),
                Some(px) => (Downscale::Max(px), toml_edit::value(i64::from(px))),
            };
            images.downscale = downscale;
            values.push(("downscale", item));
        }
        if values.is_empty() {
            return;
        }
        cx.global_mut::<Config>().images = images;
        if let Some(dir) = cx.global::<ConfigDir>().0.clone()
            && let Err(e) = crate::config::save_settings(&dir, "images", values)
        {
            self.report(format!("Your answer couldn't be saved: {e}").into(), cx);
        }
    }

    fn begin_file_import(&mut self, cx: &mut Context<Self>) -> Option<Arc<std::sync::atomic::AtomicBool>> {
        if self.file_import.is_some() {
            self.report("Wait for the current import or cancel it first.".into(),cx);
            return None;
        }
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.file_import = Some(cancel.clone());
        cx.notify();
        Some(cancel)
    }

    fn end_file_import(&mut self, added: usize, cx: &mut Context<Self>) -> bool {
        let cancelled = self.file_import.take().is_some_and(|cancel| cancel.load(std::sync::atomic::Ordering::Acquire));
        if cancelled {
            self.report_info(format!("Import stopped. Kept {}.",files(added)).into(),None,cx);
        }
        cx.notify();
        cancelled
    }

    /// Copy files and images into `research/` in the background, then report
    /// and commit.
    fn copy_research(&mut self, folder: String, others: Vec<PathBuf>, answer: ImageChoice, page: Option<longhand_core::note::NotePath>, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.project.root().to_path_buf();
        let Some(cancel) = self.begin_file_import(cx) else { return };
        let destination = folder.clone();
        let task = cx.background_spawn(async move {
            let mut added = Vec::new();
            let mut failed = Vec::new();
            for path in &others {
                if cancel.load(std::sync::atomic::Ordering::Acquire) {break;}
                match research::copy_reference(&root, &folder, path, None) {
                    Ok(rel) => added.push(rel),
                    Err(e) => failed.push(format!("{}  {e}", path.display())),
                }
            }
            for (path, converted) in &answer.images {
                if cancel.load(std::sync::atomic::Ordering::Acquire) {break;}
                let result = converted_for(path, converted.as_ref(), &answer.choice, answer.quality)
                    .and_then(|converted| research::copy_reference(&root, &folder, path, converted.as_deref()));
                match result {
                    Ok(rel) => added.push(rel),
                    Err(e) => failed.push(format!("{}  {e}", path.display())),
                }
            }
            (added, failed)
        });
        self.report_info("Adding to research…".into(), None, cx);
        cx.spawn_in(window, async move |this, cx| {
            let (added, failed) = task.await;
            this.update_in(cx, |this, window, cx| {
                let cancelled = this.end_file_import(added.len(),cx);
                if !failed.is_empty() {
                    this.report(failed.join("\n").into(), cx);
                } else if !cancelled {
                    let detail = added.join("\n");
                    this.report_info(format!("Added {} to {destination}.", files(added.len())).into(), Some(detail.into()), cx);
                }
                if !added.is_empty() {
                    this.project.refresh();
                    this.refresh_binder(cx);
                    let names: Vec<&str> = added.iter().map(|p| p.rsplit('/').next().unwrap_or(p)).collect();
                    let message = match names.as_slice() {
                        [one] => format!("Added {one} to research"),
                        [a, b] => format!("Added {a} and {b} to research"),
                        many => format!("Added {} files to research", many.len()),
                    };
                    this.commit(Some(message), cx);
                    if let Some(page) = page {
                        let files = added.iter().filter_map(|path| longhand_core::items::ItemPath::parse(path)).collect();
                        this.attach_to_page(page, files, window, cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn on_large_files(&mut self, _: &LargeFiles, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.entity();
        let dialog = cx.new(|cx| LargeFilesDialog::new(workspace, cx));
        let first = Cell::new(true);
        window.open_dialog(cx, move |d, window, cx| {
            if first.replace(false) {
                window.focus(&dialog.focus_handle(cx), cx);
            }
            d.title("Large files")
                .w(px(640.))
                .child(dialog.clone())
                .footer(DialogFooter::new().child(DialogClose::new().trigger(|button| button.label("Close"))))
        });
    }

    /// Act on a held-back file from the Large files dialog.
    pub(crate) fn large_file_action(&mut self, path: &str, action: LargeFileAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            LargeFileAction::Shrink => {
                window.close_dialog(cx);
                let settings = self.image_settings(cx);
                let source = self.project.root().join(path);
                let rel = path.to_owned();
                self.open_image_dialog(vec![source], &settings, Some(rel.clone()), window, cx, move |this, answer, _, cx| {
                    this.shrink(&rel, answer, cx);
                });
            }
            LargeFileAction::CommitAnyway => {
                let mut versioning = self.project.manifest.versioning.clone();
                if !versioning.allow_large.iter().any(|p| p == path) {
                    versioning.allow_large.push(path.to_owned());
                }
                if let Err(e) = self.project.set_versioning(versioning) {
                    return self.report_error(e, cx);
                }
                self.commit_blocking(None, cx);
            }
            LargeFileAction::LeaveOut => {
                if let Err(e) = longhand_core::vcs::ignore_file(self.project.root(), path) {
                    return self.report_error(e, cx);
                }
                self.commit_blocking(None, cx);
            }
        }
    }

    /// Replace a held-back image with the converted one, then commit. If it
    /// is the cover and its extension changed, the cover setting follows.
    fn shrink(&mut self, path: &str, answer: ImageChoice, cx: &mut Context<Self>) {
        let root = self.project.root().to_path_buf();
        let rel = path.to_owned();
        let old = root.join(path);
        let from = rel.clone();
        let task = cx.background_spawn(async move {
            let Some((source, converted)) = answer.images.first().cloned() else { return Ok(rel) };
            match converted_for(&source, converted.as_ref(), &answer.choice, answer.quality)? {
                Some(converted) => research::replace_in_place(&root, &rel, &converted),
                None => Ok(rel),
            }
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| match result {
                Ok(new) => {
                    this.report_info(format!("Shrank it to {new}.").into(), None, cx);
                    if let Err(e) = this.cover_moved(&old, &new, cx) {
                        this.report(format!("The cover is now {new}, but the cover setting wasn't changed: {e}").into(), cx);
                    }
                    let message = (from != new).then(|| {
                        longhand_core::vcs::history::move_message(&format!("Shrank {from}"), &from, &new)
                    });
                    this.commit(message, cx);
                }
                Err(e) => this.report_error(e, cx),
            })
            .ok();
        })
        .detach();
    }

    /// Point `[export] cover` in `longhand.toml` at `new` if it named the
    /// picture that was at `old`.
    fn cover_moved(&mut self, old: &Path, new: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let root = self.project.root();
        if root.join(new) == old {
            return Ok(());
        }
        let matches = |cover: Option<&str>| cover.is_some_and(|path| root.join(path.trim()) == old);
        let mut keys = Vec::new();
        if matches(self.project.manifest.export.cover.as_deref()) {
            keys.push("export.cover".to_owned());
        }
        for (id, book) in &self.project.manifest.manuscript.books {
            if matches(book.cover.as_deref()) {
                keys.push(format!("manuscript.books.{id}.cover"));
            }
        }
        for key in keys {
            self.write_novel_setting(&key, Some(&toml::Value::String(new.to_owned())), cx)?;
        }
        Ok(())
    }
}

/// The conversion to write for an image: `None` to copy it as it is
/// (nothing asked to change), else the one the dialog made, or a new one.
fn converted_for(
    path: &Path,
    made: Option<&Arc<Converted>>,
    choice: &Choice,
    quality: u8,
) -> longhand_core::Result<Option<Arc<Converted>>> {
    if choice.format == Format::Keep && choice.max_edge.is_none() {
        return Ok(None);
    }
    match made {
        Some(converted) => Ok(Some(converted.clone())),
        None => research::convert(path, choice, quality).map(|c| Some(Arc::new(c))),
    }
}

fn files(n: usize) -> String {
    if n == 1 { "1 file".to_owned() } else { format!("{n} files") }
}

pub(super) fn file_icon(path: &str) -> LucideIcon {
    if research::is_image(Path::new(path)) {
        return LucideIcon::Image;
    }
    let ext = path.rsplit_once('.').map_or("", |(_, ext)| ext);
    match ext.to_ascii_lowercase().as_str() {
        "pdf" => LucideIcon::FileScan,
        "epub" => LucideIcon::BookOpen,
        "mp3" | "m4a" | "ogg" | "wav" | "flac" | "aac" => LucideIcon::Music,
        "mp4" | "webm" | "mov" | "mkv" | "avi" => LucideIcon::Film,
        "zip" | "gz" | "rar" | "7z" | "tar" => LucideIcon::FileArchive,
        "csv" | "xlsx" | "ods" => LucideIcon::FileSpreadsheet,
        "txt" | "md" | "docx" | "doc" | "odt" | "rtf" => LucideIcon::FileText,
        _ => LucideIcon::File,
    }
}
