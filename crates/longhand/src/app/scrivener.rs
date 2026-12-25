//! Import Scrivener project… (`docs/design/import-export/import.md`,
//! "Scrivener"): ask for the `.scriv` folder, read it into a plan off the UI
//! thread, preview it ([`crate::import::ScrivenerPreview`]), ask where to
//! create the project, then hand it to `import_project`.
//! Also `LONGHAND_IMPORT`, which starts an import without
//! the file dialog, for `cargo xtask shot`.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::{Disableable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::import::{ImportPlan, scrivener};

use super::{ImportScrivener, LonghandApp, Screen};

#[cfg(test)]
mod tests;

/// Set by `cargo xtask shot --import`: start the import of this file (a
/// manuscript, into the open project or a new one) or folder (a `.scriv`, as a new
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
            self.preview_manuscript_from(path, window, cx);
        }
    }

    // ---- Importing a Scrivener project ---------------------------------------

    pub(super) fn on_import_scrivener(&mut self, _: &ImportScrivener, window: &mut Window, cx: &mut Context<Self>) {
        // A `.scriv` is a folder (a package on macOS): the folder picker.
        let paths = cx.prompt_for_paths(PathPromptOptions {
            directory: None,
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
                    let (title, plan) = {
                        let preview = content.read(cx);
                        (preview.title.clone(), preview.plan.clone())
                    };
                    window.close_dialog(cx);
                    if !plan.chapters.is_empty() {
                        this.update(cx, |this, cx| {
                            this.scrivener_preview = None;
                            this.ask_where_to_import(&scriv, title, plan, window, cx);
                        })
                        .ok();
                    }
                    false
                })
        });
    }
}

/// A Scrivener project: a `.scriv` folder, or the `.scrivx` in it.
fn is_scrivener(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("scriv") || e.eq_ignore_ascii_case("scrivx"))
}
