//! Infer writing actions locally. A collation hint describes what an item
//! means in the book, independently of how many files it contains.

use std::collections::BTreeMap;

use crate::collation::{CollationOverrides, CollationPlan, CollationRole};
use crate::levels::NumberingScope;
use crate::scene::UNTITLED;
use crate::structure::{CollationHint as Hint, Section};
use crate::templates::Kind;
use crate::{Error, Project, Result, Slug};

#[derive(Clone, Copy, Debug)]
pub enum Split {
    Peer,
    Children(Option<Hint>),
    Reveal,
}

#[cfg(test)]
mod tests;

fn structural(hint: Hint) -> bool {
    hint != Hint::Group && !hint.is_special_section()
}

fn rank(hint: Hint) -> Option<usize> {
    Hint::STRUCTURE.iter().position(|h| *h == hint)
}

impl Project {
    fn local_items<'a>(&'a self, parent: Option<&Slug>) -> impl Iterator<Item = &'a Section> {
        self.structure.direct_children(parent).into_iter()
            .filter_map(|ix| self.structure.sections.get(ix))
            .filter(|item| !item.is_manuscript(self.levels()))
    }

    /// A strict majority of the known structural hints, across files and folders.
    /// Specials and organizational folders do not vote (docs/spec/workspace.md#ui-022).
    pub fn smart_hint(&self, parent: Option<&Slug>) -> Option<Hint> {
        let mut counts = BTreeMap::new();
        let mut total = 0;
        for hint in self.local_items(parent).filter_map(|item| item.effective_hint(self.levels())).filter(|h| structural(*h)) {
            *counts.entry(hint).or_insert(0usize) += 1;
            total += 1;
        }
        counts.into_iter().find_map(|(hint, count)| (count > total / 2).then_some(hint))
    }

    pub fn drafting_hint(&self, document: &Slug) -> Option<Hint> {
        let item = self.structure.section_of(document)?;
        if item.is_manuscript(self.levels()) {
            return None;
        }
        item.effective_hint(self.levels()).filter(|hint| structural(*hint))
            .or_else(|| self.smart_hint(item.parent.as_ref()))
            .or_else(|| {
                if item.effective_hint(self.levels()).is_some() { return None; }
                if self.local_items(item.parent.as_ref()).any(|s| s.effective_hint(self.levels()).is_some_and(structural)) {
                    return None;
                }
                self.drafting_path(document).ok()?.into_iter().rev().skip(1)
                    .filter_map(|s| s.effective_hint(self.levels()))
                    .find(|hint| *hint != Hint::Group)
                    .and_then(|hint| {
                        if hint == Hint::Scene {
                            Some(Hint::Section)
                        } else if hint == Hint::Chapter || hint.is_special_section() {
                            Some(Hint::Scene)
                        } else {
                            None
                        }
                    })
            })
    }

    /// The path stops at the actual manuscript, even if its binder
    /// ancestors or a neighboring manuscript use the same labels.
    fn drafting_path(&self, document: &Slug) -> Result<Vec<&Section>> {
        let item = self.structure.section_of(document).ok_or_else(|| super::no_document(document))?;
        let book = self.manuscript_of(&item.id);
        if book.is_none() && self.manuscripts().next().is_some() {
            return Err(Error::Invalid("Choose a document inside a manuscript.".into()));
        }
        let mut path = self.structure.ancestors(&item.id);
        path.push(item);
        if let Some(book) = book {
            path = path.into_iter().skip_while(|s| s.id != book.id).skip(1).collect();
        }
        Ok(path)
    }

    pub fn drafting_levels(&self, document: &Slug) -> Result<Vec<Hint>> {
        let mut levels: Vec<Hint> = Vec::new();
        let mut previous_item: Option<&Section> = None;
        for item in self.drafting_path(document)? {
            let Some(hint) = item.effective_hint(self.levels()).filter(|hint| structural(*hint)) else { continue };
            if let Some(previous) = levels.last().filter(|previous| rank(**previous) >= rank(hint)) {
                return Err(Error::Invalid(format!(
                    "“{}” ({}) is inside “{}” ({}). Check their collation hints in the binder.",
                    item.title, hint.name(), previous_item.map_or("", |s| s.title.as_str()), previous.name()
                )));
            }
            levels.push(hint);
            previous_item = Some(item);
        }
        Ok(levels)
    }

    /// Propose only missing hints. Keep effective legacy labels and manuscript
    /// boundaries, and let the writer review the entire proposal before applying it.
    pub fn suggested_hints(&self, root: Option<&Slug>) -> Vec<(Slug, Option<Hint>)> {
        let mut overrides = CollationOverrides::for_root(root.cloned());
        let mut suggested = BTreeMap::new();
        for section in &self.structure.sections {
            if section.is_manuscript(self.levels()) || section.effective_hint(self.levels()).is_some() {
                continue;
            }
            let title = section.title.trim().to_lowercase().replace('é', "e");
            let named = Hint::from_slug(&title).or_else(|| {
                let (name, _) = title.split_once(' ')?;
                let hint = Hint::from_slug(name)?;
                (structural(hint) && crate::structure::naming::is_default_title(&title, hint.name())).then_some(hint)
            });
            if let Some(hint) = named.or_else(|| self.smart_hint(section.parent.as_ref())) {
                // A Section folder collates as a Group but retains its label.
                suggested.insert(&section.id, hint);
                overrides.designations.insert(section.id.clone(), CollationRole::from_hint(hint, section.is_file(self.levels())));
            }
        }
        // Resolve the remaining items in the proposed hierarchy. An Act
        // containing a single file would otherwise look like a chapter.
        let plan = CollationPlan::build(self, &overrides);
        plan.items.iter().filter_map(|item| {
            let section = self.structure.section(&item.id)?;
            if section.is_manuscript(self.levels()) || section.effective_hint(self.levels()).is_some() {
                return None;
            }
            let auto = match item.role {
                CollationRole::Division(hint) | CollationRole::Special(hint) => hint,
                CollationRole::Chapter => Hint::Chapter,
                CollationRole::Scene => Hint::Scene,
                CollationRole::Continue => Hint::Section,
                CollationRole::Group => Hint::Group,
            };
            Some((item.id.clone(), Some(suggested.get(&item.id).copied().unwrap_or(auto))))
        }).collect()
    }

    pub fn assign_hints(&mut self, changes: &[(Slug, Option<Hint>)]) -> Result<()> {
        let mut next = self.structure.clone();
        for (id, hint) in changes {
            let item = next.section_mut(id).ok_or_else(|| crate::structure::moves::no_section(id))?;
            if item.is_manuscript(self.levels()) || item.effective_hint(self.levels()).is_some() {
                return Err(Error::Invalid("The collation hints changed. Review the suggestions again.".into()));
            }
            item.hint = *hint;
        }
        self.apply_move(&self.structure.clone(), next)
    }

    /// Insert a blank peer after the active document, or after the complete
    /// subtree of the named ancestor. Copy a clear local path to writable
    /// prose, falling back to chapter and scene for an empty division.
    pub fn start_draft_peer(&mut self, document: &Slug, hint: Option<Hint>) -> Result<Slug> {
        self.check_document_files(document)?;
        let path = self.drafting_path(document)?;
        let item = self.structure.section_of(document).ok_or_else(|| super::no_document(document))?;
        let mut target = item;
        let current = self.drafting_hint(document);
        if hint != current {
            let Some(hint) = hint else {
                return Err(Error::Invalid("Choose a collation hint for the new item.".into()));
            };
            self.drafting_levels(document)?;
            target = path.into_iter().find(|s| s.effective_hint(self.levels()) == Some(hint))
                .ok_or_else(|| Error::Invalid(format!(
                    "There is no enclosing {}. Check the collation hints in the binder.", hint.name()
                )))?;
        }
        if target.is_manuscript(self.levels()) {
            return Err(Error::Invalid("Split this manuscript into documents first.".into()));
        }
        if self.read_structure_on_disk()? != self.structure {
            return Err(Error::ChangedOnDisk(self.root().join(crate::structure::STRUCTURE_FILE)));
        }
        let parent = target.parent.clone();
        let excluded = target.excluded;
        let position = self.structure.direct_children(parent.as_ref()).iter()
            .position(|ix| self.structure.sections.get(*ix).is_some_and(|s| s.id == target.id))
            .ok_or_else(|| super::no_document(document))? + 1;
        let mut next = self.structure.clone();
        let mut destination = parent.clone();
        let mut level = hint;
        let mut example = Some(target);
        let mut chapter = false;
        let book = self.document_manuscript(document).map(|s| &s.id);
        let scope = self.book_settings(book).and_then(|b| b.numbering_scope)
            .unwrap_or(self.manifest.manuscript.numbering_scope);
        let end = self.structure.subtree(&target.id).ok_or_else(|| super::no_document(document))?.end;
        // Number at the insertion point, using the same scope as the binder
        // (docs/spec/project.md#project-012). Never renumber a later title.
        let start = book.and_then(|id| self.structure.section_index(id)).map_or(0, |ix| ix + 1);
        let preceding = self.structure.sections.get(start..end).unwrap_or_default();
        let mut title = UNTITLED.to_owned();
        while let Some(h) = level {
            let folder = example.is_some_and(|s| !s.is_file(self.levels()) && s.effective_hint(self.levels()) == Some(h));
            if h.is_division() || h == Hint::Chapter {
                let titles: Vec<_> = preceding.iter()
                    .filter(|s| scope == NumberingScope::WholeManuscript || s.parent == destination)
                    .filter(|s| s.effective_hint(self.levels()) == Some(h)).map(|s| s.title.as_str()).collect();
                let roman = h == Hint::Chapter && self.template(Kind::Chapter, book, None).number_style
                    == crate::templates::NumberStyle::Roman;
                title = crate::structure::naming::suggest_next_title_with_count(&titles, titles.len() + 1, h.name(), roman, true);
            }
            if !(h.is_division() || matches!(h, Hint::Chapter | Hint::Scene) && folder) {
                break;
            }
            chapter |= h == Hint::Chapter;
            let folder = next.append_plain_folder(&title, destination.as_ref(), Some(h));
            if destination == parent {
                next.move_section_to_index(&folder, parent.as_ref(), position, None)?;
                next.section_mut(&folder).expect("just inserted").excluded = excluded;
            }
            title = UNTITLED.to_owned();
            destination = Some(folder);
            let child = example.and_then(|s| self.smart_hint(Some(&s.id))).filter(|child| rank(*child) > rank(h));
            example = example.and_then(|s| self.local_items(Some(&s.id)).find(|item| item.effective_hint(self.levels()) == child));
            level = child.or(Some(if h.is_division() { Hint::Chapter } else if h == Hint::Chapter { Hint::Scene } else { Hint::Section }));
        }
        let template = chapter.then(|| self.template(Kind::Chapter, book, None).first_scene.clone()).flatten();
        let pov = self.template(Kind::Scene, book, template.as_ref()).pov.clone();
        let id = self.create_unplaced_document(&title, "", |meta| {
            meta.template = template;
            meta.pov = pov;
        })?;
        let position = (destination == parent).then_some(position);
        next.insert_plain_document(&title, destination.as_ref(), position, level, id.clone());
        if position.is_some() && excluded {
            let section = next.section_of(&id).expect("just inserted").id.clone();
            next.section_mut(&section).expect("just inserted").excluded = true;
        }
        self.apply_move(&self.structure.clone(), next)?;
        Ok(id)
    }
}
