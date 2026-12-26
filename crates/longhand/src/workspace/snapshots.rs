//! Snapshot commands shared by History and manuscript export.

use std::sync::{Arc, Mutex};

use gpui_kit::*;
use longhand_core::filename::{project_folder, project_stem};
use longhand_core::manifest::Versioning;
use longhand_core::vcs::snapshot::{self, Snapshot};
use longhand_core::vcs::snapshot::submission::{Record, Summary};
use longhand_core::manuscript::sample::Sample;
use longhand_core::vcs::{Author, CommitOutcome, Vcs};

use super::Workspace;
use crate::recent_projects::OpenRecentProject;

mod backups;
mod comparison;
mod dialog;

pub(super) use backups::Backups;

actions!(
    workspace,
    [
        /// Give the current whole-project draft a durable name.
        SaveSnapshot,
        /// Browse drafts and check what was saved, archived or pushed.
        ShowSnapshots,
    ]
);

/// Keep the exact revision even if the writer carries on editing during
/// export. Publishing the name doesn't require the workspace to stay open.
pub(super) struct Prepared {
    record: Record,
    vcs: Arc<Mutex<Vcs>>,
    author: Author,
    limits: Versioning,
}

impl Prepared {
    pub(super) fn check_source(&self, sample: &Sample) -> Result<(), String> {
        let draft = &self.record.draft;
        for scene in sample.scenes() {
            let path = format!("manuscript/scenes/{}.html", scene.id);
            if draft.ignored.contains(&path) || draft.held_back.contains(&path) {
                return Err(format!("The snapshot cannot recover {path}. Check ignored and held-back files."));
            }
        }
        Ok(())
    }

    pub(super) fn attach(&mut self, summary: Summary, sample: &Sample) {
        // Exports are local. Earlier destination names can themselves
        // disclose the recipient of a reader copy.
        self.record.draft.ignored.retain(|path| !path.starts_with("exports/"));
        self.record.draft.submission = Some(summary);
        self.record.paragraphs.clone_from(&sample.chapters);
    }

    pub(super) fn record(&self) -> longhand_core::Result<(Snapshot, CommitOutcome)> {
        let mut vcs = self.vcs.lock().unwrap_or_else(|e| e.into_inner());
        let draft = &self.record.draft;
        let outcome = if draft.submission.is_some() {
            vcs.record_submission(&self.record, &self.author, &self.limits)?
        } else {
            vcs.record_snapshot(draft, &self.author, &self.limits)?
        };
        Ok((draft.clone(), outcome))
    }
}

impl Workspace {
    pub(super) fn check_snapshots(&mut self, cx: &mut Context<Self>) {
        match snapshot::list(self.project.root()) {
            Err(e) => self.report(format!("Couldn't read snapshots. {e}").into(), cx),
            Ok(drafts) if drafts.iter().any(|(_, available)| !available) => {
                self.report("Some snapshots need missing history. See Snapshots and backups in History.".into(), cx)
            }
            Ok(_) => {}
        }
    }

    /// Both panes, without changing which one leads. Recheck after any
    /// prompt or file chooser, which can stay open while files change.
    pub(super) fn save_both(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        if !self.save_to_leave(cx) {
            return Err("Resolve the unsaved edits and try again.".into());
        }
        if self.in_other_pane(cx, Self::flush_typing) == Some(false)
            || self.beside_unsaved() && self.in_other_pane(cx, Self::save_to_leave) != Some(true) {
            return Err("Resolve the unsaved edits in the other pane and try again.".into());
        }
        Ok(())
    }

    pub(super) fn on_save_snapshot(&mut self, _: &SaveSnapshot, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt(
            "Save snapshot",
            "Name this draft of the whole project. Find it again in History under Snapshots and backups.",
            String::new(),
            "Save snapshot",
            |this, name, _, cx| {
                this.save_both(cx)?;
                let prepared = this.prepare_snapshot(&name, cx)?;
                let (draft, outcome) = prepared.record().map_err(|e| e.to_string())?;
                let message = this.snapshot_saved(&draft, outcome, cx);
                this.report_info(message.into(), None, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    /// Called immediately after saving both panes.
    pub(super) fn prepare_snapshot(&mut self, name: &str, cx: &mut Context<Self>) -> Result<Prepared, String> {
        let vcs = self.vcs.clone().ok_or("This project isn't under version control.")?;
        let limits = self.project.manifest.versioning.clone();
        let (draft, outcome, author) = {
            let mut repo = vcs.lock().unwrap_or_else(|e| e.into_inner());
            let author = repo.author(&self.project.manifest.author);
            let (draft, outcome) = repo.prepare_snapshot(name, &author, &limits).map_err(|e| e.to_string())?;
            (draft, outcome, author)
        };
        self.idle_commit = None;
        self.commit_finished(Ok(outcome), cx);
        Ok(Prepared { record: Record { draft, paragraphs: Vec::new() }, vcs, author, limits })
    }

    pub(super) fn snapshot_saved(
        &mut self,
        draft: &Snapshot,
        mut outcome: CommitOutcome,
        cx: &mut Context<Self>,
    ) -> String {
        // The catalogue-only commit knows nothing about held-back images.
        outcome.held_back.clone_from(&self.held_back);
        self.commit_finished(Ok(outcome), cx);
        let mut message = format!("Saved snapshot “{}”.", draft.name);
        let omitted = draft.ignored.len() + draft.held_back.len();
        if omitted > 0 {
            message.push_str(&format!(" Omitted {omitted}. See Snapshots and backups."));
        }
        message
    }

    fn copy_snapshot(&mut self, draft: Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        self.copy_revision(draft.commit, draft.name, window, cx);
    }

    pub(super) fn copy_revision(&mut self, commit: String, label: String, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.project.root().to_path_buf();
        let parent = root.parent().unwrap_or(&root);
        let name = project_folder(format!("{} copy", project_stem(&root).display()).into());
        let dest = cx.prompt_for_new_path(parent, name.to_str());
        cx.spawn_in(window, async move |this, cx| {
            let dest = match dest.await {
                Ok(Ok(Some(dest))) => project_folder(dest),
                Ok(Err(e)) => {
                    this.update(cx, |ws, cx| ws.report(format!("Couldn't choose a folder. {e}").into(), cx)).ok();
                    return;
                }
                _ => return,
            };
            let result = cx
                .background_spawn(async move {
                    snapshot::open_revision(&root, &commit, &label, &dest).map(|copy| copy.root().to_owned())
                })
                .await;
            // Use the normal project switch, including its unsaved-edits check.
            this.update_in(cx, |ws, window, cx| match result {
                Ok(path) => window.dispatch_action(Box::new(OpenRecentProject { path }), cx),
                Err(e) => ws.report(format!("Couldn't open a copy. {e}").into(), cx),
            })
            .ok();
        })
        .detach();
    }
}
