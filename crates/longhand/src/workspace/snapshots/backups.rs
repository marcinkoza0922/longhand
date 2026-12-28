//! A local receipt for each kind of save. Background jobs can finish
//! after the workspace closes, independently of cursor and layout saves.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use longhand_core::vcs::{history, remote, snapshot};
use serde::{Deserialize, Serialize};

use super::super::{SaveState, Workspace};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub(in crate::workspace) struct Report {
    pub success: Option<Receipt>,
    pub failure: Option<Receipt>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::workspace) struct Receipt {
    pub time: i64,
    pub destination: String,
    pub detail: String,
    pub omitted: Vec<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub(in crate::workspace) struct Records {
    pub local: Report,
    pub archive: Report,
    #[serde(default)]
    pub complete_archive: Report,
    pub push: Report,
    #[serde(skip)]
    pub error: Option<String>,
}

impl Report {
    fn record(&mut self, destination: String, result: Result<String, String>, omitted: Vec<String>) {
        let success = result.is_ok();
        let receipt = Receipt {
            time: jiff::Timestamp::now().as_second(),
            destination,
            detail: result.unwrap_or_else(|reason| reason),
            omitted,
        };
        if success {
            self.success = Some(receipt);
            self.failure = None;
        } else {
            self.failure = Some(receipt);
        }
    }
}

#[derive(Clone)]
pub(in crate::workspace) struct Backups {
    path: Option<PathBuf>,
    records: Arc<Mutex<Records>>,
}

impl Backups {
    pub(in crate::workspace) fn load(path: Option<PathBuf>) -> Self {
        let mut records = Records::default();
        if let Some(file) = &path {
            match fs::read_to_string(file) {
                Ok(text) => match toml::from_str(&text) {
                    Ok(value) => records = value,
                    Err(e) => records.error = Some(format!("Couldn't read backup status. {e}")),
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => records.error = Some(format!("Couldn't read backup status. {e}")),
            }
        }
        Self { path, records: Arc::new(Mutex::new(records)) }
    }

    pub(in crate::workspace) fn records(&self) -> Records {
        self.records.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn update(&self, change: impl FnOnce(&mut Records)) {
        let mut records = self.records.lock().unwrap_or_else(|e| e.into_inner());
        change(&mut records);
        if let Some(path) = &self.path {
            records.error = persist(path, &records).err().map(|e| format!("Couldn't save backup status. {e}"));
        }
    }

    pub(in crate::workspace) fn archive_stopped(&self) {
        self.update(|r| {
            r.archive.record(
                "Before choosing a destination".into(),
                Err("Some edits couldn't be saved.".into()),
                Vec::new(),
            )
        });
    }

    pub(in crate::workspace) fn archive(
        &self,
        path: &Path,
        history: bool,
        result: Result<&longhand_core::export::archive::ArchiveSummary, String>,
    ) {
        let mut omitted = vec!["exports/".to_owned()];
        let complete = result.as_ref().is_ok_and(|summary| summary.missing_references.is_empty() && summary.skipped.is_empty());
        let detail = result.map(|summary| {
            omitted.extend_from_slice(&summary.missing_references);
            omitted.extend_from_slice(&summary.skipped);
            let scope = if history { "with history" } else { "without history or earlier drafts" };
            format!("Whole project {scope} · {} files", summary.files)
        });
        self.update(|r| {
            r.archive.record(path.display().to_string(), detail, omitted);
            if complete { r.complete_archive = r.archive.clone(); }
        });
    }

    pub(in crate::workspace) fn push(&self, root: &Path) -> Result<(), remote::PushError> {
        let destination = remote::push_destination(root).unwrap_or_else(|| "origin".into());
        let before = history::head_id(root);
        let result = remote::push(root);
        let mut omitted = Vec::new();
        let detail = match &result {
            Ok(()) => {
                let tip = remote::pushed_commit(root)
                    .or_else(|| before.filter(|id| history::head_id(root).as_ref() == Some(id)));
                if let Some(commit) = tip {
                    let short = commit.get(..10).unwrap_or(&commit);
                    let mut detail = format!("Committed files through {short}. Unsaved edits stay on this device.");
                    match snapshot::uncommitted(root, &commit) {
                        Ok(files) => omitted = files,
                        Err(e) => detail.push_str(&format!(" Couldn't check omissions. {e}")),
                    }
                    Ok(detail)
                } else {
                    Ok("Committed files only. Couldn't verify the pushed revision.".into())
                }
            }
            // Git's raw diagnostics may contain a URL with credentials.
            Err(remote::PushError::Failed(_)) => Err("Git push failed. Check the remote and credentials.".into()),
            Err(e) => Err(e.to_string()),
        };
        self.update(|r| r.push.record(destination, detail, omitted));
        result
    }
}

fn persist(path: &Path, records: &Records) -> anyhow::Result<()> {
    let dir = path.parent().ok_or_else(|| anyhow::anyhow!("Missing state directory"))?;
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(toml::to_string(records)?.as_bytes())?;
    file.persist(path)?;
    Ok(())
}

impl Workspace {
    pub(in crate::workspace) fn record_local_save(&self) {
        let Some(target) = self.pane.target() else { return };
        let name = self.history_item(target).map_or_else(|| target.id().to_string(), |doc| doc.path);
        let result = match &self.pane.save_state {
            SaveState::Saved => Ok(format!("Saved {name} in the project folder.")),
            SaveState::Failed(reason) => Err(format!("{name} · {reason}")),
            SaveState::Conflict => Err(format!("{name} changed on disk. Resolve the conflict to save.")),
            SaveState::Pending => return,
        };
        let folder = self.project.root().display().to_string();
        self.backups.update(|r| r.local.record(folder, result, Vec::new()));
    }
}
