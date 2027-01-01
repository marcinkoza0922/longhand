//! Derived binder labels across the complete tree, including set-aside work.

use std::collections::{BTreeMap, HashMap};

use crate::levels::NumberingScope;
use crate::{Project, Slug};

impl Project {
    /// The binder's order is independent of temporary collation choices.
    /// See docs/spec/project.md#project-012.
    pub fn numbered_hints(&self) -> HashMap<&Slug, String> {
        let settings = &self.manifest.manuscript;
        let levels = self.levels();
        let mut books = Vec::with_capacity(self.structure.sections.len());
        let mut groups = BTreeMap::new();
        for (item, parent) in self.structure.sections.iter().zip(self.structure.parents()) {
            let book = if item.is_manuscript(levels) {
                Some(&item.id)
            } else {
                parent.and_then(|ix| books.get(ix).copied().flatten())
            };
            books.push(book);
            let Some(hint) = item.effective_hint(levels) else { continue };
            let scope = self.book_settings(book)
                .and_then(|b| b.numbering_scope)
                .unwrap_or(settings.numbering_scope);
            let siblings = match scope {
                NumberingScope::WholeManuscript => None,
                NumberingScope::DirectParent => parent,
            };
            groups.entry((book, siblings, hint)).or_insert_with(Vec::new).push(&item.id);
        }
        let mut labels = HashMap::new();
        for ((_, _, hint), items) in groups {
            if items.len() > 1 {
                for (index, id) in items.into_iter().enumerate() {
                    labels.insert(id, format!("{} {}", hint.name(), index + 1));
                }
            }
        }
        labels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::{CollationHint, SectionRole::{Act, Chapter, Manuscript}};

    #[test]
    fn every_hint_counts_folders_and_files_including_exclusions() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let folder = p.chapters().next().unwrap().id.clone();
        let scene = p.create_document(Chapter, "End", None, None, "", |_| {}).unwrap();
        let file = p.structure.section_of(&scene).unwrap().id.clone();
        p.structure.sections.retain(|item| item.id == folder || item.id == file);
        p.structure.section_mut(&folder).unwrap().excluded = true;
        for hint in CollationHint::ALL {
            p.structure.section_mut(&folder).unwrap().hint = Some(hint);
            p.structure.section_mut(&file).unwrap().hint = Some(hint);
            let labels = p.numbered_hints();
            assert_eq!(labels[&folder], format!("{} 1", hint.name()));
            assert_eq!(labels[&file], format!("{} 2", hint.name()));
        }
        p.structure.section_mut(&file).unwrap().hint = Some(CollationHint::Prologue);
        assert!(!p.numbered_hints().contains_key(&file));
    }

    #[test]
    fn book_override_restarts_at_immediate_parent_and_moves_recalculate() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let first = p.chapters().next().unwrap().id.clone();
        let a = p.create_folder(Manuscript, "First", None).unwrap();
        let b = p.create_folder(Manuscript, "Second", None).unwrap();
        let left = p.create_folder(Act, "Left", Some(&a)).unwrap();
        let right = p.create_folder(Act, "Right", Some(&a)).unwrap();
        p.move_section(&first, Some(&left)).unwrap();
        let next = p.create_folder(Chapter, "Next", Some(&right)).unwrap();
        let other = p.create_folder(Chapter, "Other", Some(&b)).unwrap();
        assert_eq!(p.numbered_hints()[&next], "Chapter 2");
        assert!(!p.numbered_hints().contains_key(&other));
        let path = p.root().join(crate::manifest::MANIFEST_FILE);
        let text = std::fs::read_to_string(path).unwrap();
        let key = format!("manuscript.books.{a}.numbering_scope");
        let text = crate::manifest::set_key(&text, &key, Some(&"direct_parent".into())).unwrap();
        p.write_manifest_text(&text).unwrap();
        let mut p = Project::open(p.root()).unwrap();
        assert!(!p.numbered_hints().contains_key(&next));
        assert_eq!(p.numbered_hints()[&right], "Act 2");
        p.move_section(&next, Some(&left)).unwrap();
        assert_eq!(p.numbered_hints()[&next], "Chapter 2");
    }
}
