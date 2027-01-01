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
use longhand_core::num::LossyFrom;

use super::{Workspace, format_count};
use crate::config::{self, Config, ConfigDir};
use crate::export::{self, ArchiveDialog, DialogInit, Export, ExportArchive, ExportDialog, Proof};

mod write;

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
        self.open_export_with_collation(None, window, cx);
    }

    pub(super) fn open_export_with_collation(
        &mut self,
        collation: Option<longhand_core::collation::CollationOverrides>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ready_to_export(cx) {
            return;
        }
        let init = match self.export_dialog_init(collation, cx) {
            Ok(init) => init,
            Err(e) => return self.report_error(e, cx),
        };
        let dialog = cx.new(|cx| ExportDialog::new(init, window, cx));
        cx.subscribe_in(&dialog, window, |this, dialog, event: &export::ExportEvent, window, cx| match event {
            #[cfg(feature = "pdf")]
            export::ExportEvent::SaveEdition => {
                if dialog.update(cx, |d, cx| d.save_edition(&mut this.project, cx)) {
                    this.schedule_commit(cx);
                }
            }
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
            export::ExportEvent::SavePreset => {
                dialog.read(cx).remember(&mut this.export_state, cx);
                this.persist_ui_state(cx);
                dialog.update(cx, |d, cx| {
                    d.message = Some("Preset saved for this project on this device.".into());
                    cx.notify();
                });
            }
        }).detach();
        self.show_export(dialog, window, cx);
    }

    fn show_export(&mut self, dialog: Entity<ExportDialog>, window: &mut Window, cx: &mut Context<Self>) {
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
                .w(px(1100.).min(window.viewport_size().width - px(28.)))
                .child(dialog.clone())
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("export-ok").primary().label("Export…"))),
                )
                .on_ok(move |_, window, cx| {
                    let Some(proof) = content.update(cx, |d, cx| d.confirmed(cx)) else { return false; };
                    // Close now, giving the focus back to where it was: the
                    // dialog's own close on OK does that only after its exit
                    // animation, and not at all with reduced motion.
                    window.close_dialog(cx);
                    this.update(cx, |this, cx| this.export_from(content.clone(), proof, window, cx)).ok();
                    false
                })
        });
    }

    /// What the Export dialog starts from: the writer's config, the
    /// project's `[export]`, the choices remembered, and every document.
    fn export_dialog_init(
        &self,
        collation: Option<longhand_core::collation::CollationOverrides>,
        cx: &Context<Self>,
    ) -> longhand_core::Result<DialogInit> {
        self.project.check_book_boundaries()?;
        let preview = |id: Option<&longhand_core::Slug>| -> longhand_core::Result<export::Preview> {
            let cover = self.project.book_cover(id).map(|c| (c.to_owned(), self.project.root().join(c)));
            let title = self.project.book_section(id)?.map_or(self.project.title(), |s| &s.title);
            Ok(export::Preview { id: id.cloned(), title: title.to_owned(), cover })
        };
        let scope_root = collation.as_ref().and_then(|c| c.root.clone());
        let previews = if let Some(root) = scope_root.as_ref() {
            vec![preview(Some(root))?]
        } else if self.project.manuscripts().next().is_some() {
            self.project.manuscripts().map(|s| preview(Some(&s.id))).collect::<longhand_core::Result<_>>()?
        } else {
            vec![preview(None)?]
        };
        Ok(DialogInit {
            workspace: cx.entity().downgrade(),
            root: self.project.root().to_owned(),
            config: cx.global::<Config>().export.clone(),
            state: self.export_state.clone(),
            include: self.project.manifest.export.include,
            previews,
            active: scope_root.or_else(|| self.active_book(cx)),
            collation,
            level: self.project.levels().chapter_level().clone(),
        })
    }

    /// Export as the dialog says: keep its settings, then ask for the file.
    fn export_from(&mut self, dialog: Entity<ExportDialog>, proof: Proof, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings_changed(&dialog, cx) {
            return self.refresh_export(dialog, window, cx);
        }
        dialog.read(cx).remember(&mut self.export_state, cx);
        let changes = dialog.read(cx).config_changes(cx);
        self.export_dialog = None;
        if !changes.is_empty() {
            let settings = dialog.read(cx).config(cx);
            dialog.update(cx, |d, _| d.saved_config(settings.clone()));
            cx.global_mut::<Config>().export = settings;
            if let Some(dir) = cx.global::<ConfigDir>().0.clone()
                && let Err(e) = config::save_settings(&dir, "export", changes)
            {
                self.report(format!("Your contact details weren't saved: {e}").into(), cx);
            }
        }
        let extension = proof.request.format.extension();
        let title = &proof.sample.book.title;
        let name = match &proof.request.edition {
            Ok(Some(e)) => export::file_name(&format!("{title} - {}", e.name), extension),
            Ok(None) | Err(_) => export::file_name(title, extension),
        };
        self.ask_for_file(name, extension, window, cx, move |this, path, window, cx| {
            this.export_to(dialog, proof, path, window, cx)
        });
    }

    fn settings_changed(&self, dialog: &Entity<ExportDialog>, cx: &App) -> bool {
        #[cfg(feature = "pdf")]
        if dialog.read(cx).edition_changed(&self.project, cx) {
            return true;
        }
        dialog.read(cx).settings_changed(&cx.global::<Config>().export, self.project.manifest.export.include)
    }

    fn refresh_export(&mut self, dialog: Entity<ExportDialog>, window: &mut Window, cx: &mut Context<Self>) {
        let collation = dialog.read(cx).request(cx).collation;
        match self.export_dialog_init(collation, cx) {
            Ok(init) => {
                #[cfg(feature = "pdf")]
                dialog.update(cx, |d, cx| d.refresh_edition(&self.project, window, cx));
                dialog.update(cx, |d, cx| d.reload(init, window, cx));
                self.show_export(dialog, window, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// The system's save dialog in the folder exported to last (the
    /// project's `exports/` at first), then `then` with the file chosen,
    /// `.extension` added if it was left out. The system's dialog asks
    /// before replacing a file, but only knows the name as it was typed, so
    /// ask here if adding the extension made it the name of another file.
    pub(super) fn ask_for_file(
        &mut self,
        name: String,
        extension: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Window, &mut Context<Self>) + 'static,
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
                if ask { this.confirm_replacing(full, window, cx, then) } else { then(this, full, window, cx) }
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
        then: impl FnOnce(&mut Self, PathBuf, &mut Window, &mut Context<Self>) + 'static,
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
                move |_, window, cx| {
                    if let Some((then, path)) = then.take() {
                        this.update(cx, |this, cx| then(this, path, window, cx)).ok();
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

    /// Remember the folder of `path` for next time; returns what must run
    /// before the file is written: if it's the project's `exports/`, adding
    /// `exports/` to `.gitignore`, so the export is never committed.
    pub(super) fn before_writing_to(&mut self, path: &Path, cx: &mut Context<Self>) -> impl FnOnce() + Send + use<> {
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
        let root = self.project.root();
        let links = longhand_core::items::records::Index::read(root).map_or_else(|_| Vec::new(), |index| {
            index.iter().filter(|(_, record)| record.storage == Some(longhand_core::items::records::Storage::Linked) && !record.missing)
                .map(|(id, record)| longhand_core::items::links::resolve(root, id).map_or_else(
                    |_| format!("{} · unavailable", record.path.project_path()),
                    |path| format!("{} · {} bytes", path.display(), path.metadata().map_or(0, |meta| meta.len()))))
                .collect()
        });
        let dialog = cx.new(|cx| {
            let mut dialog = ArchiveDialog::new(include_history, cx);
            dialog.links = links;
            dialog
        });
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
                    let include_linked = content.read(cx).include_linked;
                    window.close_dialog(cx);
                    this.update(cx, |this, cx| this.archive_from(include_history, include_linked, window, cx)).ok();
                    false
                })
        });
    }

    fn archive_from(&mut self, include_history: bool, include_linked: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.archive_dialog = None;
        self.export_state.archive_history = include_history;
        let name = export::file_name(self.project.title(), archive::EXTENSION);
        self.ask_for_file(name, archive::EXTENSION, window, cx, move |this, path, _, cx| {
            this.archive_to(path, include_history, include_linked, cx)
        });
    }

    /// Zip the project into `path` on a background thread.
    pub(super) fn archive_to(&mut self, path: PathBuf, include_history: bool, include_linked: bool, cx: &mut Context<Self>) {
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
            let result = archive::write(&root, &path, ArchiveOptions { include_history, include_linked });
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
