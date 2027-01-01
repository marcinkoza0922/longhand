//! Document neighbours in canonical order, independent of binder visibility.

use crate::entity::EntityFile;
use crate::note::NotePath;
use crate::story::time::TimeRef;
use crate::{Project, Slug};

/// A missing current item has no neighbours, even in a nonempty sequence.
pub fn neighbours<'a, T: PartialEq>(order: impl IntoIterator<Item = &'a T>, current: &T) -> (Option<&'a T>, Option<&'a T>) {
    let mut order = order.into_iter();
    let mut previous = None;
    while let Some(item) = order.next() {
        if item == current {
            return (previous, order.next());
        }
        previous = Some(item);
    }
    (None, None)
}

impl Project {
    /// Navigate within one manuscript, including excluded documents.
    /// Once manuscripts are explicit, items outside them have no neighbours.
    pub fn document_neighbours(&self, current: &Slug) -> (Option<&Slug>, Option<&Slug>) {
        if let Some(book) = self.document_manuscript(current) {
            neighbours(self.structure.documents_in(&book.id), current)
        } else if self.manuscripts().next().is_none() {
            neighbours(self.structure.documents(), current)
        } else {
            (None, None)
        }
    }

    /// Visit each folder's contents before the loose notes at its level.
    pub fn note_neighbours(&self, current: &NotePath) -> (Option<&NotePath>, Option<&NotePath>) {
        let mut order = Vec::new();
        let mut pending = vec![None];
        while let Some(folder) = pending.pop() {
            let (folders, notes) = self.notes_in(folder);
            order.extend(notes.into_iter().rev());
            pending.extend(folders.into_iter().map(Some));
        }
        neighbours(order.into_iter().rev(), current)
    }

    /// The binder lists dated events in story order before the remaining entries.
    pub fn binder_entries(&self, kind: &Slug) -> Vec<&EntityFile> {
        let entries = self.entities_of(kind);
        if !self.is_event_type(kind) {
            return entries;
        }
        let mut placed = std::collections::HashSet::new();
        let mut order = Vec::new();
        for item in self.timeline().story {
            if let TimeRef::Event(id) = item.item
                && let Some(entity) = self.entity(&id)
                && &entity.meta().kind == kind
                && placed.insert(id)
            {
                order.push(entity);
            }
        }
        order.extend(entries.into_iter().filter(|entity| !placed.contains(&entity.meta().id)));
        order
    }

    pub fn entity_neighbours(&self, current: &Slug) -> (Option<&Slug>, Option<&Slug>) {
        let Some(entity) = self.entity(current) else { return (None, None) };
        neighbours(self.binder_entries(&entity.meta().kind).into_iter().map(|entry| &entry.meta().id), current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_single_items_have_no_neighbours() {
        assert_eq!(neighbours([], &1), (None, None));
        assert_eq!(neighbours([&1], &1), (None, None));
        assert_eq!(neighbours([&1, &2], &3), (None, None));
    }

    #[test]
    fn scenes_cross_chapters_and_follow_moves_within_one_book() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let first = Slug::new("untitled-scene").unwrap();
        let chapter = project.create_chapter("Second").unwrap();
        let next = project.append_document(&chapter, "Arrival").unwrap();
        assert_eq!(project.document_neighbours(&first), (None, Some(&next)));
        assert_eq!(project.document_neighbours(&next), (Some(&first), None));
        project.convert_to_series("Novel").unwrap();
        let book = project.create_section(&Slug::new("manuscript").unwrap(), "Sequel", None).unwrap();
        let sequel = project.create_section(&Slug::new("chapter").unwrap(), "Opening", Some(&book)).unwrap();
        let other = project.append_document(&sequel, "Departure").unwrap();
        assert_eq!(project.document_neighbours(&next), (Some(&first), None));
        assert_eq!(project.document_neighbours(&other), (None, None));
        project.move_section(&chapter, Some(&book)).unwrap();
        assert_eq!(project.document_neighbours(&first), (None, None));
        assert_eq!(project.document_neighbours(&next), (Some(&other), None));
        assert_eq!(project.document_neighbours(&other), (None, Some(&next)));
    }

    #[test]
    fn notes_follow_nested_folders_before_loose_notes() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let root = project.create_note(None, "A", None).unwrap();
        let folder = project.create_note_folder(None, "Z").unwrap();
        let nested = project.create_note_folder(Some(&folder), "Inner").unwrap();
        let middle = project.create_note(Some(&folder), "One", None).unwrap();
        let first = project.create_note(Some(&nested), "Two", Some(&Slug::new("character").unwrap())).unwrap();
        assert_eq!(project.note_neighbours(&first), (None, Some(&middle)));
        assert_eq!(project.note_neighbours(&middle), (Some(&first), Some(&root)));
        assert_eq!(project.note_neighbours(&root), (Some(&middle), None));
        project.delete_note(&middle).unwrap();
        assert_eq!(project.note_neighbours(&middle), (None, None));
        assert_eq!(project.note_neighbours(&root), (Some(&first), None));
    }

    #[test]
    fn entries_stay_in_type_and_follow_binder_names() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let kind = Slug::new("character").unwrap();
        let last = project.create_entity(&kind, "Zoe").unwrap();
        let first = project.create_entity(&kind, "Ada").unwrap();
        let place = project.create_entity(&Slug::new("location").unwrap(), "Beach").unwrap();
        assert_eq!(project.entity_neighbours(&first), (None, Some(&last)));
        assert_eq!(project.entity_neighbours(&last), (Some(&first), None));
        assert_eq!(project.entity_neighbours(&place), (None, None));
    }
}
