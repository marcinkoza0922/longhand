//! Private project connections between a manuscript document or Codex entry
//! and a saved item or detail.

use crate::{
    Error, Project, Result, Slug, fsutil,
    items::{ItemPath, records::Index},
    note::NotePath,
    research::{media::Marks, visual::Album},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path};
use uuid::Uuid;

const FILE: &str = "related.toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Scene,
    Entry,
}

#[derive(Clone, Debug, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relation {
    pub kind: Kind,
    pub owner: Slug,
    pub item: Uuid,
    pub detail: Option<Uuid>,
}

#[derive(Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Relations {
    relations: Vec<Relation>,
    #[serde(skip)]
    original: Option<String>,
}

impl Relations {
    pub fn read(root: &Path) -> Result<Self> {
        let Some(text) = fsutil::read_optional(root, FILE)? else {
            return Ok(Self::default());
        };
        let file = root.join(FILE);
        let mut data: Self = toml::from_str(&text).map_err(|e| Error::parse(&file, e))?;
        let mut seen = BTreeSet::new();
        for row in &data.relations {
            if !seen.insert(row)
                || row.item.get_version_num() != 4
                || row.detail.is_some_and(|id| id.get_version_num() != 4)
            {
                return Err(Error::Invalid(
                    "Check duplicate relations and IDs in related.toml.".into(),
                ));
            }
        }
        data.original = Some(text);
        Ok(data)
    }
    pub fn rows(&self) -> &[Relation] {
        &self.relations
    }
    /// Ignore rules and the large-file limit can leave an otherwise successful
    /// checkpoint without the previous version of the connections.
    pub fn check_history(root: &Path) -> Result<()> {
        crate::vcs::check_included(root, FILE)?;
        let Some(text) = fsutil::read_optional(root, FILE)? else {
            return Ok(());
        };
        let head = crate::vcs::history::head_id(root)
            .ok_or_else(|| Error::Invalid("History unavailable.".into()))?;
        if crate::vcs::history::file_at(root, &head, FILE)?.as_deref() != Some(text.as_bytes()) {
            return Err(Error::Invalid(
                "History skipped related.toml. Check ignore rules and Large files…".into(),
            ));
        }
        Ok(())
    }
    pub(crate) fn reserved(&self, kind: Kind, id: &Slug) -> bool {
        self.relations
            .iter()
            .any(|r| r.kind == kind && &r.owner == id)
    }
    fn save(&self, root: &Path) -> Result<()> {
        let path = root.join(FILE);
        let text = toml::to_string_pretty(self).map_err(|e| Error::parse(&path, e))?;
        fsutil::write_checked(&path, self.original.as_deref(), &text)
    }
    pub(crate) fn retarget(
        mut self,
        root: &Path,
        kind: Kind,
        old: &Slug,
        new: &Slug,
    ) -> Result<()> {
        if !self.reserved(kind, old) {
            return Ok(());
        }
        let mut seen = BTreeSet::new();
        self.relations.retain_mut(|r| {
            if r.kind == kind && &r.owner == old {
                r.owner = new.clone();
            }
            seen.insert(r.clone())
        });
        self.save(root)
    }
    pub fn remove(mut self, root: &Path, row: &Relation) -> Result<()> {
        self.relations.retain(|r| r != row);
        self.save(root)
    }
}

/// Return saved labels without decoding the source file.
pub fn details(index: &Index, item: Uuid) -> Result<Vec<(Uuid, String)>> {
    let mut result = Vec::new();
    for d in Album::read(index, item)?.details {
        let prefix = d.page.map_or_else(
            || format!("{:?}", d.kind),
            |p| format!("Page {p} · {:?}", d.kind),
        );
        result.push((d.id, format!("{prefix} · {}", d.text)));
    }
    for m in Marks::read(index, item)?.observations {
        let id = Uuid::parse_str(&m.id).map_err(|e| Error::Invalid(e.to_string()))?;
        result.push((id, format!("{} · {}", m.label(), m.text)));
    }
    let mut seen = BTreeSet::new();
    if result.iter().any(|(id, _)| !seen.insert(*id)) {
        return Err(Error::Invalid("Two details have the same ID.".into()));
    }
    Ok(result)
}

impl Project {
    fn check_relation_owner(&self, kind: Kind, owner: &Slug) -> Result<()> {
        let missing = || Error::Invalid("The scene or entry is missing.".into());
        let (path, expected) = match kind {
            Kind::Scene => (
                self.document_path(owner),
                self.document(owner).ok_or_else(missing)?.file_text(),
            ),
            Kind::Entry => (
                self.entity_path(owner).ok_or_else(missing)?,
                self.entity(owner).ok_or_else(missing)?.to_text().into(),
            ),
        };
        let relative = path
            .strip_prefix(self.root())
            .ok()
            .and_then(Path::to_str)
            .ok_or_else(missing)?;
        if fsutil::read_optional(self.root(), relative)?.as_deref() != Some(expected.as_ref()) {
            return Err(Error::ChangedOnDisk(path));
        }
        Ok(())
    }

    /// Call after saving both panes and checkpointing the project.
    pub fn relate(
        &mut self,
        kind: Kind,
        owner: Slug,
        path: &ItemPath,
        detail: Option<Uuid>,
    ) -> Result<bool> {
        let mut data = Relations::read(self.root())?;
        self.check_relation_owner(kind, &owner)?;
        let name = path.project_path();
        let page = NotePath::page_path(&name).filter(|p| self.note(p).is_some());
        if let Some(page) = &page {
            self.check_note_on_disk(page)?;
        } else if !self.reference_files().any(|p| p == &name) {
            return Err(Error::Invalid(format!("Missing item {name}")));
        }
        // A stale picker must not upgrade the project or assign a page ID.
        let mut index = Index::read(self.root())?;
        index.check()?;
        if let Some(id) = detail {
            let missing = || Error::Invalid("The saved detail is missing.".into());
            let item = index.find(path).ok_or_else(missing)?;
            if !details(&index, item)?.iter().any(|(key, _)| *key == id) {
                return Err(missing());
            }
        }
        if self.manifest.format < crate::manifest::ITEM_LINKS_FORMAT
            || (page.is_none() && index.find(path).is_none())
        {
            self.enable_item_links()?;
            index = Index::read(self.root())?;
            index.check()?;
        }
        self.ensure_format(crate::manifest::RELATED_FORMAT)?;
        let item = if page.is_some() {
            index.identify(self.root(), path, None)?
        } else {
            index
                .find(path)
                .filter(|id| index.record(*id).is_some_and(|r| r.storage.is_some()))
                .ok_or_else(|| Error::Invalid(format!("Missing identity for {name}")))?
        };
        crate::vcs::check_included(self.root(), &format!("item-links/{item}.toml"))?;
        let row = Relation {
            kind,
            owner,
            item,
            detail,
        };
        if data.relations.contains(&row) {
            return Ok(false);
        }
        data.relations.push(row);
        data.save(self.root())?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests;
