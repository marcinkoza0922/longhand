//! Import Scrivener project… (`docs/design/import-export/import.md`,
//! "Scrivener"): ask for the `.scriv` folder, read it into a plan off the UI
//! thread, preview it ([`crate::import::ScrivenerPreview`]), ask where to
//! create the project, create it as one commit with the import's message,
//! and open it. Also `LONGHAND_IMPORT`, which starts an import without
//! the file dialog, for `cargo xtask shot`.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::{Disableable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Error;
use longhand_core::import::{self, ImportPlan, ImportSummary, scrivener};
use longhand_core::vcs::Vcs;

use super::{ImportScrivener, LonghandApp, Screen};

#[cfg(test)]
mod tests;

/// Set by `cargo xtask shot --import`: start the import of this file (a
/// manuscript, into the open project) or folder (a `.scriv`, as a new
/// project) without asking for it, since nothing can click in the window.
const IMPORT_ENV: &str = "LONGHAND_IMPORT";

impl LonghandApp {
    /// With [`IMPORT_ENV`] set, import what it names.
    pub(super) fn import_from_env(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = std::env::var_os(IMPORT_ENV).filter(|p| !p.is_empty()).map(PathBuf::from) else { return };
        if is_scrivener(&path) {
            self.plan_scrivener(path, window, cx);
        } else if let Screen::Workspace(workspace) = &self.screen {
            workspace.update(cx, |ws, cx| ws.import_manuscript_from(path, window, cx));
        } else {
            self.show_error("Open a project to import a manuscript into it.".into(), cx);
        }
    }

    // ---- Importing a Scrivener project ---------------------------------------

    pub(super) fn on_import_scrivener(&mut self, _: &ImportScrivener, window: &mut Window, cx: &mut Context<Self>) {
        // A `.scriv` is a folder (a package on macOS): the folder picker.
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Import Scrivener project".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let path = match paths.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Err(e)) => {
                    let message = format!("Couldn't ask for the Scrivener project: {e}");
                    this.update(cx, |this, cx| this.show_error(message, cx)).ok();
                    return;
                }
                _ => None,
            };
            let Some(path) = path else { return };
            this.update_in(cx, |this, window, cx| this.plan_scrivener(path, window, cx)).ok();
        })
        .detach();
    }

    /// Read the Scrivener project at `scriv` on a background thread, then
    /// show what it would become.
    fn plan_scrivener(&mut self, scriv: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = crate::import::file_name(&scriv);
        self.show_info(format!("Reading {name}…"), cx);
        let task = cx.background_spawn({
            let scriv = scriv.clone();
            async move { scrivener::plan(&scriv) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| {
                this.show_info(String::new(), cx);
                match result {
                    Ok(plan) => this.preview_scrivener(scriv, plan, window, cx),
                    Err(e) => {
                        // The folder's name, not its whole path, as in the rest of the message.
                        let e = e.to_string().replace(&scriv.display().to_string(), &name);
                        this.show_error(format!("Couldn't import {name}: {e}"), cx)
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// The preview dialog; Import asks where to create the project.
    fn preview_scrivener(&mut self, scriv: PathBuf, plan: ImportPlan, window: &mut Window, cx: &mut Context<Self>) {
        let source = crate::import::file_name(&scriv);
        let title = scrivener::title(&scriv);
        let in_project = matches!(self.screen, Screen::Workspace(_));
        let preview = cx.new(|cx| crate::import::ScrivenerPreview::new(source, title, plan, in_project, cx));
        self.scrivener_preview = Some(preview.downgrade());
        let this = cx.entity().downgrade();
        let first = Cell::new(true);
        window.open_dialog(cx, move |d, window, cx| {
            if first.replace(false) {
                window.focus(&preview.focus_handle(cx), cx);
            }
            let (this, content, scriv) = (this.clone(), preview.clone(), scriv.clone());
            let empty = preview.read(cx).plan.chapters.is_empty();
            d.title("Import Scrivener project")
                .w(px(640.))
                .child(preview.clone())
                .footer(DialogFooter::new().child(DialogClose::new().trigger(|button| button.label("Cancel"))).child(
                    DialogAction::new().child(
                        Button::new("scrivener-ok")
                            .primary()
                            .label("Import…")
                            .disabled(empty)
                            .when(empty, |button| button.tooltip("The project has no chapters to import")),
                    ),
                ))
                .on_ok(move |_, window, cx| {
                    let (title, plan, source) = {
                        let preview = content.read(cx);
                        (preview.title.clone(), preview.plan.clone(), preview.source.clone())
                    };
                    window.close_dialog(cx);
                    if !plan.chapters.is_empty() {
                        this.update(cx, |this, cx| {
                            this.ask_where_to_import(scriv.clone(), title, plan, source, window, cx)
                        })
                        .ok();
                    }
                    false
                })
        });
    }

    /// Ask for the new project's folder: by default beside the `.scriv`,
    /// named after it.
    fn ask_where_to_import(
        &mut self,
        scriv: PathBuf,
        title: String,
        plan: ImportPlan,
        source: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.scrivener_preview = None;
        let folder = scriv.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let dest = cx.prompt_for_new_path(&folder, Some(crate::export::file_name(&title, "x").trim_end_matches(".x")));
        cx.spawn_in(window, async move |this, cx| {
            let dest = match dest.await {
                Ok(Ok(Some(dest))) => dest,
                Ok(Err(e)) => {
                    let message = format!("Couldn't ask where to create the project: {e}");
                    this.update(cx, |this, cx| this.show_error(message, cx)).ok();
                    return;
                }
                _ => return,
            };
            this.update_in(cx, |this, window, cx| this.import_scrivener_to(dest, title, plan, source, window, cx)).ok();
        })
        .detach();
    }

    /// Create the project in `dest` on a background thread, commit it as one
    /// commit, and open it.
    fn import_scrivener_to(
        &mut self,
        dest: PathBuf,
        title: String,
        plan: ImportPlan,
        source: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !is_free(&dest) {
            let name = crate::import::file_name(&dest);
            return self.show_error(
                format!("{name} already has files in it. Choose a new folder, or an empty one, for the project."),
                cx,
            );
        }
        self.show_info(format!("Importing {source}…"), cx);
        let task = cx.background_spawn({
            let source = source.clone();
            async move { create_from_plan(&dest, &title, &plan, &source) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| {
                this.show_info(String::new(), cx);
                match result {
                    Ok((root, summary, commit_error)) => {
                        this.open_path(&root, window, cx);
                        if let Screen::Workspace(workspace) = &this.screen {
                            workspace.update(cx, |ws, cx| match commit_error {
                                None => {
                                    ws.report_info(summary.message.into(), Some(root.display().to_string().into()), cx)
                                }
                                Some(e) => {
                                    ws.report(format!("{}, but it wasn't committed: {e}", summary.message).into(), cx)
                                }
                            });
                        }
                    }
                    Err(e) => this.show_error(format!("Couldn't import {source}: {e}"), cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// A report that isn't an error: in the open project's status bar, or
    /// on the welcome screen. Empty clears it.
    fn show_info(&mut self, message: String, cx: &mut Context<Self>) {
        match &self.screen {
            Screen::Workspace(workspace) if !message.is_empty() => {
                workspace.update(cx, |ws, cx| ws.report_info(message.into(), None, cx))
            }
            Screen::Workspace(_) => {}
            Screen::Welcome => {
                self.info = (!message.is_empty()).then(|| message.into());
                if self.info.is_some() {
                    self.error = None;
                }
                cx.notify();
            }
        }
    }
}

/// A Scrivener project: a `.scriv` folder, or the `.scrivx` in it.
fn is_scrivener(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("scriv") || e.eq_ignore_ascii_case("scrivx"))
}

/// Whether a project can be created at `dest`: nothing there, or an empty
/// folder.
fn is_free(dest: &Path) -> bool {
    match std::fs::symlink_metadata(dest) {
        Err(_) => true,
        Ok(meta) => meta.is_dir() && std::fs::read_dir(dest).is_ok_and(|mut entries| entries.next().is_none()),
    }
}

/// Create a project in `dest` holding `plan` and commit it as one commit
/// with the import's message. Off the UI thread. Returns the project's
/// folder, the summary, and why the commit failed, if it did (the project
/// is there all the same). If the project can't be made, what was made of
/// it is removed.
fn create_from_plan(
    dest: &Path,
    title: &str,
    plan: &ImportPlan,
    source: &str,
) -> Result<(PathBuf, ImportSummary, Option<Error>), Error> {
    let existed = dest.exists();
    let (project, summary) = match import::new_project(dest, title, plan, source) {
        Ok(made) => made,
        Err(e) => {
            // Best-effort cleanup: the import's own error is what the writer
            // needs to see, not a failure to tidy up after it.
            if existed {
                if let Ok(entries) = std::fs::read_dir(dest) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) }.ok();
                    }
                }
            } else {
                std::fs::remove_dir_all(dest).ok();
            }
            return Err(e);
        }
    };
    let root = project.root().to_path_buf();
    let committed = Vcs::open_or_init(&root).and_then(|mut vcs| {
        let author = vcs.author(&project.manifest.author);
        vcs.commit_all(Some(&summary.message), &author, &project.manifest.versioning)
    });
    Ok((root, summary, committed.err()))
}
