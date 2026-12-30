//! Import choices and confirmation for operations affecting external originals.

use super::*;
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};
use longhand_core::items::links;
use longhand_core::note::NotePath;

impl Workspace {
    pub(super) fn copy_link_into_project(&mut self, id: uuid::Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let workspace = workspace.clone();
            alert
                .confirm()
                .title("Copy into project?")
                .description("Keep the original and use a project copy for all attachments.")
                .ok_text("Copy")
                .on_ok(move |_, window, cx| {
                    window.close_dialog(cx);
                    workspace
                        .update_in(cx, |ws, window, cx| {
                            if let Err(error) = ws.before_rename(cx) {
                                return ws.report_error(error, cx);
                            }
                            let root = ws.root().to_owned();
                            let task = cx.background_spawn(async move { links::copy_into_project(&root, id) });
                            cx.spawn_in(window, async move |this, cx| {
                                let result = task.await;
                                this.update_in(cx, |ws, window, cx| {
                                    if let Err(error) = result {
                                        return ws.report_error(error, cx);
                                    }
                                    ws.project.refresh();
                                    ws.refresh_binder(cx);
                                    ws.commit(Some("Copied linked file into project".into()), cx);
                                    if let Some(BinderRef::Research(path)) = ws.pane.target().cloned() {
                                        ws.close_open(cx);
                                        ws.open_research(path, true, window, cx);
                                    }
                                })
                                .ok();
                            })
                            .detach();
                        })
                        .ok();
                    false
                })
        });
    }

    pub(in crate::workspace) fn file_destination(&self, cx: &App) -> String {
        match self.target(cx) {
            Some(BinderRef::NoteFolder(path)) => path.to_project(),
            Some(BinderRef::ResearchFolder(path)) => path,
            Some(BinderRef::Note(path)) => path
                .parent()
                .map_or_else(|| path.section().directory().to_owned(), |p| p.to_project()),
            Some(BinderRef::Research(path)) => path
                .rsplit_once('/')
                .map_or_else(|| "research".into(), |(dir, _)| dir.to_owned()),
            Some(item) if item == crate::binder::NOTES => "notes".into(),
            _ => "research".into(),
        }
    }

    pub(in crate::workspace) fn choose_files(
        &mut self,
        folder: String,
        page: Option<NotePath>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            directory: None,
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(format!("Add files to {folder}").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                this.update_in(cx, |this, window, cx| {
                    this.offer_import(folder, paths, page, window, cx)
                })
                .ok();
            }
        })
        .detach();
    }

    pub(in crate::workspace) fn offer_drop(
        &mut self,
        folder: String,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let large = cx.global::<Config>().files.ask_on_large_drops
            && paths.iter().any(|path| {
                path.metadata().is_ok_and(|meta| {
                    <f64 as longhand_core::num::LossyFrom<u64>>::lossy_from(meta.len())
                        > self.versioning().max_file_mb * 1_000_000.
                })
            });
        self.offer_choices(folder, paths, None, large, window, cx);
    }

    pub(in crate::workspace) fn offer_import(
        &mut self,
        folder: String,
        paths: Vec<PathBuf>,
        page: Option<NotePath>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.offer_choices(folder, paths, page, false, window, cx);
    }

    fn offer_choices(
        &mut self,
        folder: String,
        paths: Vec<PathBuf>,
        page: Option<NotePath>,
        large: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        let workspace = cx.entity().downgrade();
        if page.is_none() && paths.iter().any(|path| crate::import::ManuscriptKind::of(path).is_some()) {
            return self.preview_pages(folder, paths, large, window, cx);
        }
        let mut options = vec![
            PickerItem::new("Copy").detail("Keep the originals and add independent copies"),
            PickerItem::new("Link").detail("Keep the originals in place and open them from this computer"),
            PickerItem::new("Move").detail("Remove the originals after verifying the project copies"),
        ];
        let preferred = cx.global::<Config>().files.preferred == crate::config::ImportPreference::Link;
        if preferred {
            options.swap(0, 1);
        }
        Picker::open(
            format!("Add {} files to {folder}", paths.len()),
            options,
            move |ix, window, cx| {
                workspace
                    .update(cx, |ws, cx| {
                        let choice = if preferred && ix < 2 { 1 - ix } else { ix };
                        if large && choice == 0 {
                            ws.confirm_large_copy(folder, paths, window, cx);
                        } else {
                            ws.confirm_import(folder, paths, page, choice, window, cx);
                        }
                    })
                    .ok();
            },
            window,
            cx,
        );
    }

    fn confirm_large_copy(&self, folder: String, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (workspace, folder, paths) = (workspace.clone(), folder.clone(), paths.clone());
            alert
                .confirm()
                .title(format!("Copy {} files to {folder}?", paths.len()))
                .description(
                    "At least one file exceeds the project's single-file limit. The originals stay where they are.",
                )
                .ok_text("Copy")
                .on_ok(move |_, window, cx| {
                    window.close_dialog(cx);
                    workspace
                        .update(cx, |ws, cx| {
                            ws.confirm_import(folder.clone(), paths.clone(), None, 0, window, cx)
                        })
                        .ok();
                    false
                })
        });
    }

    pub(super) fn confirm_import(
        &mut self,
        folder: String,
        paths: Vec<PathBuf>,
        page: Option<NotePath>,
        choice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let upgrade = self.project.manifest.format < longhand_core::manifest::ITEM_LINKS_FORMAT;
        if !upgrade && choice != 2 {
            return self.import_items(folder, paths, page, choice, window, cx);
        }
        let workspace = cx.entity().downgrade();
        let title = if choice == 2 {
            format!("Move {} files to {folder}?", paths.len())
        } else {
            "Enable reference files?".to_owned()
        };
        let mut message = if choice == 2 {
            format!(
                "The originals will be removed after verification. Binder undo cannot return them to their original locations.\n{}",
                paths
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        } else {
            String::new()
        };
        if upgrade {
            message.push_str(&format!("\nUpgrade this project to track {} existing reference files by identity. Previous commits are preserved. Future snapshots and pushes omit reference bytes. Back up other checkouts before updating them.", self.project.reference_files().count()));
        }
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (workspace, folder, paths, page) = (workspace.clone(), folder.clone(), paths.clone(), page.clone());
            alert
                .confirm()
                .title(title.clone())
                .description(message.clone())
                .ok_text(if choice == 2 { "Move" } else { "Upgrade and add" })
                .on_ok(move |_, window, cx| {
                    window.close_dialog(cx);
                    workspace
                        .update(cx, |ws, cx| {
                            ws.import_items(folder.clone(), paths.clone(), page.clone(), choice, window, cx)
                        })
                        .ok();
                    false
                })
        });
    }

    fn import_items(
        &mut self,
        folder: String,
        paths: Vec<PathBuf>,
        page: Option<NotePath>,
        choice: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = self.before_rename(cx).and_then(|()| self.project.enable_item_links()) {
            return self.report_error(error, cx);
        }
        if choice == 0 {
            return self.copy_files(folder, paths, page, window, cx);
        }
        let Some(cancel) = self.begin_file_import(cx) else {
            return;
        };
        let root = self.project.root().to_owned();
        let task = cx.background_spawn(async move {
            let mut added = Vec::new();
            let mut errors = Vec::new();
            if matches!(folder.as_str(), "notes" | "research")
                && let Err(error) = std::fs::create_dir_all(root.join(&folder))
            {
                return (added, vec![error.to_string()]);
            }
            for path in paths {
                if cancel.load(std::sync::atomic::Ordering::Acquire) {
                    break;
                }
                let result = if choice == 1 {
                    links::link(&root, &folder, &path)
                } else {
                    links::move_external(&root, &folder, &path)
                };
                match result {
                    Ok(item) => added.push(item),
                    Err(error) => errors.push(format!("{}  {error}", path.display())),
                }
            }
            (added, errors)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (added, errors) = task.await;
            this.update_in(cx, |ws, window, cx| {
                ws.end_file_import(added.len(), cx);
                ws.project.refresh();
                ws.refresh_binder(cx);
                ws.commit(Some("Added reference files".into()), cx);
                if let Some(page) = page
                    && !added.is_empty()
                {
                    ws.attach_to_page(page, added, window, cx);
                }
                if !errors.is_empty() {
                    ws.report(errors.join("\n").into(), cx);
                }
            })
            .ok();
        })
        .detach();
    }
}
