//! Validated binder paths and read-only discovery across Notes and Research.

pub mod records;
pub mod links;

use crate::research::Entry;
use crate::{Error, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    Notes,
    Research,
}

impl Section {
    pub fn directory(self) -> &'static str {
        match self {
            Self::Notes => "notes",
            Self::Research => "research",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemPath {
    pub section: Section,
    relative: String,
}

impl ItemPath {
    pub fn new(section: Section, relative: &str) -> Option<Self> {
        relative
            .split('/')
            .all(|part| {
                crate::fsutil::ordinary_name(part)
                    && !part.starts_with('.')
                    && !part.contains(['\\', ':'])
            })
            .then(|| Self {
                section,
                relative: relative.to_owned(),
            })
    }

    pub fn parse(path: &str) -> Option<Self> {
        let (root, relative) = path.split_once('/')?;
        let section = match root {
            "notes" => Section::Notes,
            "research" => Section::Research,
            _ => return None,
        };
        Self::new(section, relative)
    }

    pub fn relative(&self) -> &str {
        &self.relative
    }

    pub fn project_path(&self) -> String {
        format!("{}/{}", self.section.directory(), self.relative)
    }

    pub fn from_note(path: &crate::note::NotePath) -> Option<Self> {
        Self::new(path.section(), path.as_str())
    }

    pub fn note_path(&self) -> Option<crate::note::NotePath> {
        crate::note::NotePath::page_path(&self.project_path())
    }

    pub fn read_page(&self, root: &Path) -> Result<String> {
        let file = crate::fsutil::checked_path(root, &self.project_path())?;
        if !self.page_candidate() || !file.is_file() {
            return Err(Error::Invalid(format!("Expected a page at {}", file.display())));
        }
        let text = crate::fsutil::read_to_string(&file)?;
        if text.contains('\0') {
            return Err(Error::Invalid(format!("NUL in {}", file.display())));
        }
        Ok(text)
    }

    pub fn page_candidate(&self) -> bool {
        self.relative.rsplit_once('.').is_some_and(|(_, ext)| {
            ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("txt")
        })
    }
}

pub fn file_path(root: &Path, path: &str) -> Result<std::path::PathBuf> {
    if ItemPath::parse(path).is_some() {
        let file = crate::fsutil::checked_path(root, path)?;
        if file.is_file() {
            return Ok(file);
        }
    }
    Err(Error::Invalid(format!("Unavailable file {path}")))
}

/// Keep the previous inventory on scan failure. Only an absent root is empty.
pub fn discover(root: &Path, section: Section) -> Result<BTreeMap<ItemPath, Entry>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![section.directory().to_owned()];
    while let Some(folder) = pending.pop() {
        let dir = match crate::fsutil::checked_path(root, &folder) {
            Ok(path) => path,
            Err(Error::Io { source, .. })
                if folder == section.directory()
                    && source.kind() == std::io::ErrorKind::NotFound =>
            {
                break;
            }
            Err(error) => return Err(error),
        };
        for entry in fs::read_dir(&dir).map_err(|e| Error::io(&dir, e))? {
            let entry = entry.map_err(|e| Error::io(&dir, e))?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = format!("{folder}/{name}");
            let Some(item) = ItemPath::parse(&path) else {
                continue;
            };
            let meta = entry.metadata().map_err(|e| Error::io(entry.path(), e))?;
            if meta.is_dir() {
                pending.push(path);
                found.insert(item, Entry::Folder);
            } else if meta.is_file() {
                found.insert(
                    item,
                    Entry::File {
                        bytes: meta.len(),
                        modified: meta.modified().ok(),
                    },
                );
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sections_keep_distinct_paths_and_skip_hidden_entries() {
        let dir = tempfile::tempdir().unwrap();
        let mut paths = Vec::new();
        for section in [Section::Notes, Section::Research] {
            let root = dir.path().join(section.directory());
            fs::create_dir_all(root.join("empty")).unwrap();
            fs::write(root.join("Page.TXT"), "text").unwrap();
            fs::write(root.join("audio"), [0, 1]).unwrap();
            fs::write(root.join(".hidden"), "").unwrap();
            let found = discover(dir.path(), section).unwrap();
            assert_eq!(found.len(), 3);
            let page = ItemPath::new(section, "Page.TXT").unwrap();
            assert!(page.page_candidate());
            assert_eq!(page.read_page(dir.path()).unwrap(), "text");
            assert!(found.contains_key(&page));
            assert_eq!(ItemPath::parse(&page.project_path()), Some(page.clone()));
            paths.push(page);
        }
        assert_ne!(paths.first(), paths.last());
        for path in [
            "notes/",
            "notes/../x",
            "notes/a//b",
            "research/a\\b",
            "research/.git/a",
            "/notes/x",
        ] {
            assert!(ItemPath::parse(path).is_none());
        }
    }
}
