//! Export from the workspace (`docs/design/import-export/export.md`):
//! the Export dialog, the project archive, and their reports in the status
//! bar. The dialogs themselves are in `crate::export`.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::*;
use longhand_core::export::archive::{self, ArchiveOptions};
use longhand_core::manuscript::Book;
use longhand_core::num::LossyFrom;

use super::{Workspace, format_count};
use crate::config::{self, Config, ConfigDir};
use crate::export::{self, ArchiveDialog, DialogInit, Export, ExportArchive, ExportDialog, Request};

/// The project's folder for exports, listed in its `.gitignore`.
pub(crate) const EXPORTS_DIR: &str = "exports";

impl Workspace {
    /// Both the preview and the final file use the saved project. Check
    /// again after the file chooser, which can stay open during edits.
    fn ready_to_export(&mut self, cx: &mut Context<Self>) -> bool {
        if let Err(reason) = self.save_both(cx) {
            self.report(format!("Export stopped. {reason}").into(), cx);
            return false;
        }
        true
    }

    pub(super) fn on_export(&mut self, _: &Export, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ready_to_export(cx) {
            return;
        }
        let init = match self.export_dialog_init(cx) {
            Ok(init) => init,
            Err(e) => return self.report_error(e, cx),
        };
        let dialog = cx.new(|cx| ExportDialog::new(init, window, cx));
        cx.subscribe_in(&dialog, window, |this, dialog, event: &export::ExportEvent, window, cx| match event {
            export::ExportEvent::Cover(value) => {
                let id = dialog.read(cx).book_id(cx);
                let key = id.as_ref().map_or_else(|| "export.cover".into(), |id| format!("manuscript.books.{id}.cover"));
                // An explicit empty cover suppresses an inherited picture.
                let setting = value.clone().or_else(|| id.as_ref().map(|_| String::new())).map(toml::Value::String);
                let written = this.project.book_section(id.as_ref()).map(|_| ()).map_err(|e| e.to_string())
                    .and_then(|()| this.write_novel_setting(&key, setting.as_ref(), cx));
                dialog.update(cx, |d, cx| d.cover_changed(written.map(|()| value.clone()), cx));
            }
            export::ExportEvent::ContactSettings => {
                window.close_dialog(cx);
                this.open_settings(Some("export.contact"), true, window, cx);
            }
        }).detach();
        self.export_dialog = Some(dialog.downgrade());
        let this = cx.entity().downgrade();
        let first = Cell::new(true);
        window.open_dialog(cx, move |d, window, cx| {
            if first.replace(false) {
                let focus = dialog.read(cx).focus_handle().clone();
                focus.focus(window, cx);
            }
            let (this, content) = (this.clone(), dialog.clone());
            d.title("Export")
                .w(px(840.))
                .child(dialog.clone())
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("export-ok").primary().label("Export…"))),
                )
                .on_ok(move |_, window, cx| {
                    // Close now, giving the focus back to where it was: the
                    // dialog's own close on OK does that only after its exit
                    // animation, and not at all with reduced motion.
                    window.close_dialog(cx);
                    this.update(cx, |this, cx| this.export_from(&content, window, cx)).ok();
                    false
                })
        });
    }

    /// What the Export dialog starts from: the writer's config, the
    /// project's `[export]`, the choices remembered, and every scene.
    fn export_dialog_init(&self, cx: &App) -> longhand_core::Result<DialogInit> {
        self.project.check_book_boundaries()?;
        let preview = |id: Option<&longhand_core::Slug>| -> longhand_core::Result<export::Preview> {
            let cover = self.project.book_cover(id).map(|c| (c.to_owned(), self.project.root().join(c)));
            let book = Book::from_project(&self.project, id, &export::book_options(None))?;
            Ok(export::Preview::new(&self.project, id.cloned(), book, cover))
        };
        let previews = if self.project.levels().manuscript().is_some() {
            self.project.manuscripts().map(|s| preview(Some(&s.id))).collect::<longhand_core::Result<_>>()?
        } else {
            vec![preview(None)?]
        };
        Ok(DialogInit {
            root: self.project.root().to_owned(),
            config: cx.global::<Config>().export.clone(),
            state: self.export_state.clone(),
            include: self.project.manifest.export.include,
            previews,
            active: self.active_book(cx),
            level: self.project.levels().lowest().clone(),
        })
    }

    /// Export as the dialog says: keep its settings, then ask for the file.
    fn export_from(&mut self, dialog: &Entity<ExportDialog>, window: &mut Window, cx: &mut Context<Self>) {
        let (request, changes, settings) = {
            let dialog = dialog.read(cx);
            dialog.remember(&mut self.export_state);
            (dialog.request(cx), dialog.config_changes(cx), dialog.config(cx))
        };
        self.export_dialog = None;
        if !changes.is_empty() {
            cx.global_mut::<Config>().export = settings;
            if let Some(dir) = cx.global::<ConfigDir>().0.clone()
                && let Err(e) = config::save_settings(&dir, "export", changes)
            {
                self.report(format!("Your contact details weren't saved: {e}").into(), cx);
            }
        }
        let title = match self.project.book_section(request.book_id.as_ref()) {
            Ok(Some(book)) => book.title.as_str(),
            Ok(None) => self.project.title(),
            Err(e) => return self.report_error(e, cx),
        };
        let name = export::file_name(title, request.format.extension());
        let extension = request.format.extension();
        self.ask_for_file(name, extension, window, cx, move |this, path, cx| this.export_to(request, path, cx));
    }

    /// The system's save dialog in the folder exported to last (the
    /// project's `exports/` at first), then `then` with the file chosen,
    /// `.extension` added if it was left out. The system's dialog asks
    /// before replacing a file, but only knows the name as it was typed, so
    /// ask here if adding the extension made it the name of another file.
    fn ask_for_file(
        &mut self,
        name: String,
        extension: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        let folder = self.export_folder();
        let path = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let path = match path.await {
                Ok(Ok(Some(path))) => path,
                Ok(Err(e)) => {
                    let message = format!("Couldn't ask where to export: {e}");
                    this.update(cx, |this, cx| this.report(message.into(), cx)).ok();
                    return;
                }
                _ => return,
            };
            let full = export::with_extension(path.clone(), extension);
            let ask = full != path && full.exists();
            this.update_in(cx, |this, window, cx| {
                if ask { this.confirm_replacing(full, window, cx, then) } else { then(this, full, cx) }
            })
            .ok();
        })
        .detach();
    }

    /// Ask before replacing the file at `path`, then `then`.
    fn confirm_replacing(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        let title = format!("Replace “{}”?", file_name(&path));
        let folder = path.parent().map(|f| f.display().to_string()).unwrap_or_default();
        let description = format!("There is already a file with that name in {folder}. Replacing it overwrites it.");
        let this = cx.entity().downgrade();
        // The dialog is built again for every frame, but answered once.
        let then = Rc::new(Cell::new(Some((then, path))));
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, then) = (this.clone(), then.clone());
            alert.confirm().title(title.clone()).description(description.clone()).ok_text("Replace").on_ok(
                move |_, _, cx| {
                    if let Some((then, path)) = then.take() {
                        this.update(cx, |this, cx| then(this, path, cx)).ok();
                    }
                    true
                },
            )
        });
    }

    /// The folder exported to last if it's still there, else the project's
    /// `exports/`, created for the save dialog to open in.
    fn export_folder(&self) -> PathBuf {
        if let Some(folder) = self.export_state.folder.as_ref().filter(|f| f.is_dir()) {
            return folder.clone();
        }
        let exports = self.project.root().join(EXPORTS_DIR);
        if let Err(e) = std::fs::create_dir_all(&exports) {
            eprintln!("longhand: {}: {e}", exports.display());
        }
        exports
    }

    /// Build the book now, from the saved project, and write it to `path`
    /// on a background thread.
    pub(super) fn export_to(&mut self, request: Request, path: PathBuf, cx: &mut Context<Self>) {
        if !self.ready_to_export(cx) {
            return;
        }
        let snapshot = match request.snapshot.as_ref().map(|name| self.prepare_snapshot(name, cx)).transpose() {
            Ok(draft) => draft,
            Err(e) => return self.report(format!("Export stopped. Couldn't snapshot the draft. {e}").into(), cx),
        };
        let book = match Book::for_reader(&self.project, request.book_id.as_ref(), &request.book_options(), request.highlights) {
            Ok(book) => book,
            Err(e) => return self.report_error(e, cx),
        };
        let words = book.word_count();
        let name = file_name(&path);
        let ignore = self.before_writing_to(&path, cx);
        self.report_info(format!("Exporting {name}…").into(), None, cx);
        let task = cx.background_spawn(async move {
            ignore();
            export::export(&request, &book, &path).map(|()| (path, snapshot.map(|s| s.record()).transpose()))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| match result {
                Ok((path, snapshot)) => {
                    let mut message = format!("Exported {} words to {name}", format_count(words));
                    match snapshot {
                        Ok(Some((draft, outcome))) => {
                            message.push_str(". ");
                            message.push_str(&this.snapshot_saved(&draft, outcome, cx));
                        }
                        Ok(None) => {}
                        Err(e) => return this.report(format!("{message}. Couldn't save the snapshot. {e}").into(), cx),
                    }
                    this.report_info(message.into(), Some(path.display().to_string().into()), cx);
                }
                Err(e) => this.report(format!("Couldn't export {name}: {e}").into(), cx),
            })
            .ok();
        })
        .detach();
    }

    /// Remember the folder of `path` for next time; returns what must run
    /// before the file is written: if it's the project's `exports/`, adding
    /// `exports/` to `.gitignore`, so the export is never committed.
    fn before_writing_to(&mut self, path: &Path, cx: &mut Context<Self>) -> impl FnOnce() + Send + use<> {
        let folder = path.parent().map(Path::to_path_buf);
        let root = self.project.root().to_path_buf();
        let in_exports = folder.as_deref().is_some_and(|f| same_dir(f, &root.join(EXPORTS_DIR)));
        if folder.is_some() {
            self.export_state.folder = folder;
            self.persist_ui_state(cx);
        }
        move || {
            if in_exports && let Err(e) = longhand_core::vcs::ensure_ignored(&root, &format!("{EXPORTS_DIR}/")) {
                eprintln!("longhand: .gitignore: {e}");
            }
        }
    }

    pub(super) fn on_export_archive(&mut self, _: &ExportArchive, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ready_to_export(cx) {
            self.backups.archive_stopped();
            return;
        }
        let include_history = self.export_state.archive_history;
        let dialog = cx.new(|cx| ArchiveDialog::new(include_history, cx));
        self.archive_dialog = Some(dialog.downgrade());
        let this = cx.entity().downgrade();
        let first = Cell::new(true);
        window.open_dialog(cx, move |d, window, cx| {
            if first.replace(false) {
                window.focus(&dialog.focus_handle(cx), cx);
            }
            let (this, content) = (this.clone(), dialog.clone());
            d.title("Export project archive")
                .w(px(460.))
                .child(dialog.clone())
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("archive-ok").primary().label("Export…"))),
                )
                .on_ok(move |_, window, cx| {
                    let include_history = content.read(cx).include_history;
                    window.close_dialog(cx);
                    this.update(cx, |this, cx| this.archive_from(include_history, window, cx)).ok();
                    false
                })
        });
    }

    fn archive_from(&mut self, include_history: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.archive_dialog = None;
        self.export_state.archive_history = include_history;
        let name = export::file_name(self.project.title(), archive::EXTENSION);
        self.ask_for_file(name, archive::EXTENSION, window, cx, move |this, path, cx| {
            this.archive_to(path, include_history, cx)
        });
    }

    /// Zip the project into `path` on a background thread.
    pub(super) fn archive_to(&mut self, path: PathBuf, include_history: bool, cx: &mut Context<Self>) {
        if !self.ready_to_export(cx) {
            self.backups.archive(&path, include_history, Err("Some edits couldn't be saved.".into()));
            return;
        }
        let backups = self.backups.clone();
        let root = self.project.root().to_path_buf();
        let name = file_name(&path);
        let ignore = self.before_writing_to(&path, cx);
        self.report_info(format!("Exporting {name}…").into(), None, cx);
        let task = cx.background_spawn(async move {
            ignore();
            let result = archive::write(&root, &path, ArchiveOptions { include_history });
            backups.archive(&path, include_history, result.as_ref().map_err(ToString::to_string));
            result.map(|summary| (summary, path))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| match result {
                Ok((summary, path)) => {
                    let files = if summary.files == 1 {
                        "1 file".to_owned()
                    } else {
                        format!("{} files", format_count(summary.files))
                    };
                    let mut message = format!("Exported the project to {name} ({files}, {})", format_size(summary.bytes));
                    if !summary.skipped.is_empty() {
                        message.push_str(". Some files were skipped. See Snapshots and backups.");
                    }
                    this.report_info(message.into(), Some(path.display().to_string().into()), cx);
                }
                Err(e) => this.report(format!("Couldn't export {name}: {e}").into(), cx),
            })
            .ok();
        })
        .detach();
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// Whether two paths are the same folder, links resolved.
fn same_dir(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// `2_400_000` → `2.4 MB`.
fn format_size(bytes: u64) -> String {
    const KB: f64 = 1000.;
    let b = f64::lossy_from(bytes);
    if b < KB {
        format!("{bytes} bytes")
    } else if b < KB * KB {
        format!("{:.0} KB", b / KB)
    } else if b < KB * KB * KB {
        format!("{:.1} MB", b / (KB * KB))
    } else {
        format!("{:.1} GB", b / (KB * KB * KB))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sizes_read_naturally() {
        assert_eq!(super::format_size(512), "512 bytes");
        assert_eq!(super::format_size(84_000), "84 KB");
        assert_eq!(super::format_size(2_400_000), "2.4 MB");
    }
}
