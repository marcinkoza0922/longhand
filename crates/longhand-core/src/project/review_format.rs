//! Detect incompatible review folders before recovery or client file generation.

use std::fs;
use std::path::Path;

use crate::manifest::REVIEW_FORMAT;
use crate::{Error, Project, Result};

fn populated(root: &Path, name: &str) -> Result<bool> {
    let path = root.join(name);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(Error::io(&path, e)),
        Ok(meta) if !meta.is_dir() => return Err(Error::Invalid(format!("Expected a folder at {}", path.display()))),
        Ok(_) => {}
    }
    let mut entries = fs::read_dir(&path).map_err(|e| Error::io(&path, e))?;
    Ok(entries.next().transpose().map_err(|e| Error::io(&path, e))?.is_some())
}

fn folders(root: &Path, names: &[&str]) -> Result<Vec<String>> {
    let mut present = Vec::new();
    for name in names {
        if populated(root, name)? {
            present.push(format!("{name}/"));
        }
    }
    Ok(present)
}

pub(super) fn check(root: &Path) -> Result<()> {
    let old = folders(root, &["findings", "proposals"])?;
    let new = folders(root, &["issues", "suggestions", "entry-annotations"])?;
    if old.is_empty() {
        return Ok(());
    }
    let old = old.join(", ");
    if new.is_empty() {
        return Err(Error::Invalid(format!(
            "Convert {old} in a copy before opening this project. Run cargo xtask upgrade-review <source.longhand> <new.longhand>."
        )));
    }
    Err(Error::Invalid(format!("Mixed review folders in {} ({old} and {}). Restore a consistent copy.", root.display(), new.join(", "))))
}

pub(super) fn check_version(root: &Path, format: u32) -> Result<()> {
    if format < REVIEW_FORMAT {
        let new = folders(root, &["issues", "suggestions", "entry-annotations"])?;
        if !new.is_empty() {
            return Err(Error::Invalid(format!("{} requires project format {REVIEW_FORMAT}", new.join(", "))));
        }
    }
    Ok(())
}

impl Project {
    pub(crate) fn ensure_review_format(&mut self) -> Result<()> {
        check(self.root())?;
        self.ensure_format(REVIEW_FORMAT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::annotation::{Annotation, Kind};
    use crate::manifest::{MANIFEST_FILE, SINGLE_FORMAT};

    #[test]
    fn opening_and_refreshing_wait_for_the_first_review_write() {
        let dir = tempfile::tempdir().unwrap();
        let fresh = Project::create(dir.path(), "Harbour").unwrap();
        assert_eq!(fresh.manifest.format, REVIEW_FORMAT);
        let mut project = crate::project::older_format(fresh);
        let manifest = dir.path().join(MANIFEST_FILE);
        let before = fs::read(&manifest).unwrap();
        project.refresh();
        assert_eq!(project.manifest.format, SINGLE_FORMAT);
        assert_eq!(fs::read(&manifest).unwrap(), before);
        let scene = project.structure.documents().next().unwrap().clone();
        project.save_document_prose(&scene, "Tide").unwrap();
        let mut notes = project.annotations(&scene);
        let mut suggestion = Annotation::new(Kind::Suggestion, "agent:Jo");
        suggestion.replacement = Some("Sea".into());
        let id = notes.add(suggestion, Some(0..4), "Tide");
        project.set_annotations(&scene, notes).unwrap();
        let reopened = Project::open(dir.path()).unwrap();
        assert_eq!(reopened.manifest.format, REVIEW_FORMAT);
        assert_eq!(reopened.annotations(&scene).suggestion_edit(&id, "Tide").unwrap().1, "Sea");
    }

    #[test]
    fn old_folders_block_initialization_before_client_files() {
        let dir = tempfile::tempdir().unwrap();
        Project::create(dir.path(), "Harbour").unwrap();
        let guidance = dir.path().join("AGENTS.md");
        fs::remove_file(&guidance).unwrap();
        for name in ["findings", "proposals"] {
            let path = dir.path().join(name);
            fs::create_dir(&path).unwrap();
            fs::write(path.join("old.toml"), "bad").unwrap();
        }
        let message = Project::open(dir.path()).err().unwrap().to_string();
        assert!(message.contains("findings/") && message.contains("proposals/"));
        assert!(!guidance.exists());
    }
}
