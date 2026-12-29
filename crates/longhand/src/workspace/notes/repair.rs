//! Preview a folder of replacements before reconnecting any links.

use super::*;
use gpui_kit::component::WindowExt as _;
use longhand_core::items::links::repair;

impl Workspace {
    pub(in crate::workspace) fn locate_folder(&mut self, id: uuid::Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            directory: None,
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Locate folder".into()),
        });
        let root = self.root().to_owned();
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let Some(folder) = paths.first().cloned() else { return };
            let plan = cx
                .background_spawn(async move { repair::preview(&root, id, &folder) })
                .await;
            this.update_in(cx, |ws, window, cx| match plan {
                Ok(plan) => ws.preview_repair(plan, window, cx),
                Err(error) => ws.report_error(error, cx),
            })
            .ok();
        })
        .detach();
    }

    fn preview_repair(&mut self, plan: repair::Preview, window: &mut Window, cx: &mut Context<Self>) {
        if plan.matches.is_empty() {
            return self.report("No missing links match this folder.".into(), cx);
        }
        let mut lines: Vec<_> = plan
            .matches
            .iter()
            .map(|item| {
                format!(
                    "{} → {} · {} attached pages",
                    item.binder,
                    item.source.display(),
                    item.uses
                )
            })
            .collect();
        lines.extend(plan.unresolved.iter().map(|path| format!("Unavailable · {path}")));
        let count = plan.matches.len();
        let plan = std::sync::Arc::new(plan);
        let workspace = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (workspace, plan) = (workspace.clone(), plan.clone());
            alert
                .confirm()
                .title(format!("Reconnect {count} files?"))
                .description(lines.join("\n"))
                .ok_text("Reconnect")
                .on_ok(move |_, window, cx| {
                    window.close_dialog(cx);
                    workspace
                        .update_in(cx, |ws, window, cx| {
                            let root = ws.root().to_owned();
                            let plan = plan.clone();
                            let task = cx.background_spawn(async move { plan.apply(&root) });
                            cx.spawn_in(window, async move |this, cx| {
                                let result = task.await;
                                this.update_in(cx, |ws, window, cx| {
                                    ws.project.refresh();
                                    ws.refresh_binder(cx);
                                    if let Err(error) = result {
                                        return ws.report_error(error, cx);
                                    }
                                    ws.reopen_reference(window, cx);
                                    ws.report_info(format!("Reconnected {count} files.").into(), None, cx);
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

    pub(super) fn reopen_reference(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(BinderRef::Research(path)) = self.pane.target().cloned() {
            self.close_open(cx);
            self.open_research(path, true, window, cx);
        }
    }
}
