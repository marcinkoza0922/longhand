//! Reconnect missing links below a selected binder folder. A preview is
//! valid only while its rows and sources still match.

use super::{Index, Storage, external, locate, resolve};
use crate::{Error, Result};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub struct Match {
    pub id: Uuid,
    pub binder: String,
    pub source: PathBuf,
    pub uses: usize,
    fingerprint: String,
}

#[derive(Debug)]
pub struct Preview {
    pub matches: Vec<Match>,
    pub unresolved: Vec<String>,
    anchor: Uuid,
    folder: PathBuf,
}

pub fn preview(root: &Path, anchor: Uuid, folder: &Path) -> Result<Preview> {
    let index = Index::read(root)?;
    index.check()?;
    let item = index
        .record(anchor)
        .filter(|r| r.storage == Some(Storage::Linked) && !r.missing)
        .ok_or_else(|| Error::Invalid("Choose a linked file".into()))?;
    let parent = item.path.project_path();
    let (parent, _) = parent.rsplit_once('/').ok_or_else(|| Error::Invalid(parent.clone()))?;
    let mut matches = Vec::new();
    let mut unresolved = Vec::new();
    let mut claimed = BTreeSet::new();
    for (id, record) in index.iter() {
        if record.storage != Some(Storage::Linked) || record.missing {
            continue;
        }
        let binder = record.path.project_path();
        let Some(relative) = binder.strip_prefix(parent).and_then(|rest| rest.strip_prefix('/')) else {
            continue;
        };
        if resolve(root, id).is_ok() {
            continue;
        }
        let source = folder.join(relative);
        if external(root, &source).is_err() || !claimed.insert(source.clone()) {
            unresolved.push(binder);
            continue;
        }
        let fingerprint = crate::items::records::moves::fingerprint(&source)?;
        matches.push(Match {
            id,
            binder,
            source,
            uses: index.uses(id).len(),
            fingerprint,
        });
    }
    matches.sort_by(|a, b| a.binder.cmp(&b.binder));
    Ok(Preview {
        matches,
        unresolved,
        anchor,
        folder: folder.to_owned(),
    })
}

impl Preview {
    pub fn apply(&self, root: &Path) -> Result<()> {
        let current = preview(root, self.anchor, &self.folder)?;
        if current.matches != self.matches || current.unresolved != self.unresolved {
            return Err(Error::Invalid(
                "Files changed during the preview. Choose the folder again.".into(),
            ));
        }
        for item in &self.matches {
            locate(root, item.id, &item.source)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemPath;
    use std::fs;

    #[test]
    fn matches_relative_paths_only_and_rechecks_before_writing() {
        let dir = tempfile::tempdir().unwrap();
        let project = crate::Project::create(dir.path().join("novel"), "Novel").unwrap();
        let root = project.root();
        let mut index = Index::read(root).unwrap();
        let mut ids = Vec::new();
        for name in ["a.ogg", "sub/b.ogg", "missing.ogg"] {
            let path = ItemPath::parse(&format!("research/audio/{name}")).unwrap();
            ids.push(index.identify(root, &path, Some(Storage::Linked)).unwrap());
        }
        let folder = dir.path().join("recordings");
        fs::create_dir_all(folder.join("sub")).unwrap();
        fs::write(folder.join("a.ogg"), "a").unwrap();
        fs::write(folder.join("sub/b.ogg"), "b").unwrap();
        let plan = preview(root, *ids.first().unwrap(), &folder).unwrap();
        assert_eq!(plan.matches.len(), 2);
        assert_eq!(plan.unresolved, ["research/audio/missing.ogg"]);
        fs::write(folder.join("sub/b.ogg"), "changed").unwrap();
        assert!(plan.apply(root).is_err());
        assert!(resolve(root, *ids.first().unwrap()).is_err());
    }
}
