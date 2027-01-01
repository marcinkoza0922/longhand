//! Recheck the frozen preview after the file chooser. Publish the optional
//! snapshot only after the atomic rename and retry it independently.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::{ExportDialog, Proof, Workspace, file_name, format_count};
use crate::workspace::snapshots::Prepared;

impl Workspace {
    pub(super) fn export_to(
        &mut self,
        dialog: Entity<ExportDialog>,
        proof: Proof,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ready_to_export(cx) {
            return;
        }
        self.refresh_from_disk(window, cx);
        if let Some(problem) = self.project.problems.iter().find(|problem| {
            problem.path == self.project.root().join("longhand.toml")
                || problem.path == self.project.root().join("manuscript/structure.toml")
                || proof.sample.scenes().any(|scene| self.project.document_path(&scene.id) == problem.path)
        }) {
            return self
                .report(format!("Export stopped. Check {}. {}", problem.path.display(), problem.message).into(), cx);
        }
        // The draft can change while the system file dialog is open. Only
        // publish the proof the writer saw (`docs/spec/interchange.md#io-021`).
        if self.settings_changed(&dialog, cx)
            || dialog.read(cx).request(cx) != proof.request
            || !proof.matches(&self.project)
        {
            return self.refresh_export(dialog, window, cx);
        }
        let request = &proof.request;
        let name = file_name(&path);
        if request.manuscript.contact != Default::default()
            && let Err(reason) = private_destination(self.project.root(), &path)
        {
            return self.report(format!("Couldn't export {name}: {reason}").into(), cx);
        }
        let automatic = format!("{} · {}", proof.sample.book.title, request.preset);
        let title = request.snapshot.as_deref().or(request.record.then_some(automatic.as_str()));
        let mut prepared = match title.map(|name| self.prepare_snapshot(name, cx)).transpose() {
            Ok(draft) => draft,
            Err(e) => return self.report(format!("Export stopped. Couldn't snapshot the draft. {e}").into(), cx),
        };
        if request.record
            && let Some(draft) = &prepared
            && let Err(e) = draft.check_source(&proof.sample)
        {
            return self.report(format!("Export stopped. {e}").into(), cx);
        }
        let words = proof.sample.book.word_count();
        let ignore = self.before_writing_to(&path, cx);
        self.report_info(format!("Exporting {name}…").into(), None, cx);
        let task = cx.background_spawn(async move {
            ignore();
            let summary = proof.save(&path)?;
            if let (Some(summary), Some(draft)) = (summary, &mut prepared) {
                draft.attach(summary, &proof.sample);
            }
            let recorded = prepared.map(|draft| (draft.record(), draft));
            Ok::<_, String>((path, recorded))
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            // The write and record run even if the window closes.
            this.update_in(cx, |this, window, cx| match result {
                Ok((path, recorded)) => {
                    let mut message = format!("Exported {} words to {name}", format_count(words));
                    match recorded {
                        Some((Ok((draft, outcome)), _)) => {
                            message.push_str(". ");
                            message.push_str(&this.snapshot_saved(&draft, outcome, cx));
                        }
                        Some((Err(e), prepared)) => {
                            this.retry_record(Arc::new(prepared), path, e.to_string(), window, cx);
                            return;
                        }
                        None => {}
                    }
                    this.report_info(message.into(), Some(path.display().to_string().into()), cx);
                }
                Err(e) => {
                    let message = format!("Couldn't export {name}: {e}");
                    this.report(message.clone().into(), cx);
                    if dialog.read(cx).request(cx).record {
                        dialog.update(cx, |dialog, cx| {
                            dialog.message = Some(message);
                            cx.notify();
                        });
                        this.show_export(dialog, window, cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn retry_record(
        &mut self,
        draft: Arc<Prepared>,
        path: PathBuf,
        error: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = format!("The file exists at {}. Couldn't save the record. {error}", path.display());
        self.report(message.clone().into(), cx);
        let ws = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (draft, ws, path) = (draft.clone(), ws.clone(), path.clone());
            alert.confirm().title("Export written").description(message.clone()).ok_text("Retry recording").on_ok(
                move |_, window, cx| {
                    window.close_dialog(cx);
                    // The project may have closed while the alert was up.
                    ws.update(cx, |ws, cx| match draft.record() {
                        Ok((saved, outcome)) => {
                            let message = ws.snapshot_saved(&saved, outcome, cx);
                            ws.report_info(message.into(), Some(path.display().to_string().into()), cx);
                        }
                        Err(e) => ws.retry_record(draft.clone(), path.clone(), e.to_string(), window, cx),
                    })
                    .ok();
                    false
                },
            )
        });
    }
}

/// An export with contact details must stay out of both project archives
/// and version control. Check before preparing a snapshot of the folder.
fn private_destination(root: &Path, file: &Path) -> Result<(), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let parent = file.parent().ok_or("Choose a destination folder.")?.canonicalize().map_err(|e| e.to_string())?;
    if parent.starts_with(&root) {
        if !parent.starts_with(root.join(super::EXPORTS_DIR)) {
            return Err("To keep contact details private, choose exports/ or a folder outside the project.".into());
        }
        longhand_core::vcs::ensure_ignored(&root, "exports/").map_err(|e| e.to_string())?;
    }
    Ok(())
}
