//! Create a project from an approved manuscript or Scrivener preview.
//! Both imports share the destination prompt, history and opening the result.

use std::path::{Path, PathBuf};

use gpui_kit::*;
use longhand_core::Error;
use longhand_core::filename::{project_folder, safe_name};
use longhand_core::import::{self, ImportPlan, ImportSummary};
use longhand_core::vcs::Vcs;

use super::{LonghandApp, Screen};

impl LonghandApp {
    /// Suggest a folder beside the source, named after the project.
    pub(super) fn ask_where_to_import(
        &mut self,
        path: &Path,
        title: String,
        plan: ImportPlan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = crate::import::file_name(path);
        let folder = path.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let name = project_folder(safe_name(&title).into());
        let dest = cx.prompt_for_new_path(&folder, name.to_str());
        cx.spawn_in(window, async move |this, cx| {
            let dest = match dest.await {
                Ok(Ok(Some(dest))) => project_folder(dest),
                Ok(Err(e)) => {
                    let message = format!("Couldn't ask where to create the project: {e}");
                    this.update(cx, |this, cx| this.show_error(message, cx)).ok();
                    return;
                }
                _ => return,
            };
            this.update_in(cx, |this, window, cx| this.import_project_to(dest, title, plan, source, window, cx)).ok();
        })
        .detach();
    }

    /// Create the project and commit the import off the UI thread, then open it.
    fn import_project_to(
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
        self.manuscript = None;
        self.forward.clear();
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
                        if let Screen::Workspace(workspace) = &this.screen
                            && workspace.read(cx).root() == root
                        {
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
    pub(super) fn show_info(&mut self, message: String, cx: &mut Context<Self>) {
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

/// Whether a project can be created at `dest`: nothing there, or an empty
/// folder.
fn is_free(dest: &Path) -> bool {
    match std::fs::symlink_metadata(dest) {
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        Ok(meta) => meta.is_dir() && std::fs::read_dir(dest).is_ok_and(|mut entries| entries.next().is_none()),
    }
}

/// Build beside the destination. If the import fails or another file
/// arrives in the meantime, cleanup touches only our temporary directory.
/// A failed history commit still leaves the writer with the project.
fn create_from_plan(
    dest: &Path,
    title: &str,
    plan: &ImportPlan,
    source: &str,
) -> Result<(PathBuf, ImportSummary, Option<Error>), Error> {
    let parent = dest.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let io = |source| Error::Io { path: dest.to_owned(), source };
    std::fs::create_dir_all(parent).map_err(io)?;
    let staging = tempfile::tempdir_in(parent).map_err(io)?;
    let (project, summary) = import::new_project(staging.path(), title, plan, source)?;
    let committed = Vcs::open_or_init(project.root()).and_then(|mut vcs| {
        let author = vcs.author(&project.manifest.author);
        vcs.commit_all(Some(&summary.message), &author, &project.manifest.versioning)
    });
    std::fs::rename(staging.path(), dest).map_err(io)?;
    Ok((dest.to_owned(), summary, committed.err()))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use longhand_core::import::{ImportPlan, PlannedFile};

    use super::create_from_plan;

    #[test]
    fn a_failed_import_leaves_the_destination_alone() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("Novel");
        fs::create_dir(&dest).unwrap();
        let missing = PlannedFile { source: dir.path().join("missing.txt"), dest: "note.txt".into() };
        let plan = ImportPlan { research: vec![missing], ..ImportPlan::default() };
        assert!(create_from_plan(&dest, "Novel", &plan, "Draft.scriv").is_err());
        assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
        // The destination filled up after the prompt.
        let mine = dest.join("my draft.txt");
        fs::write(&mine, "keep me").unwrap();
        assert!(create_from_plan(&dest, "Novel", &ImportPlan::default(), "Draft.md").is_err());
        assert_eq!(fs::read_to_string(mine).unwrap(), "keep me");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
