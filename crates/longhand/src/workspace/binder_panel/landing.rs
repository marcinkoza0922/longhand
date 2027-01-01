//! Where a row dragged in the binder would land, and putting it there.
//!
//! Manuscript documents and folders can move between rows or into folders.
//! Codex entries and notes sort by name, so a move chooses their container.
//! Dropping onto another document or note can also offer to combine them.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::note::NotePath;

use super::super::Workspace;
use super::dragging::Mark;
use crate::binder::{self, BinderRef};

/// The row under the pointer.
pub(super) struct Over {
    pub(super) row: SharedString,
    /// How far down the row, from 0 to 1.
    pub(super) down: f32,
    pub(super) folded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::workspace) enum Landing {
    Combine(BinderRef),
    /// A document at this index after removing it from its old position.
    Scene { section: Slug, at: usize },
    /// A section, before or after another and what is in it.
    Beside { section: Slug, after: bool },
    /// A section, at the end of what is in another.
    Into(Slug),
    /// An entry, moved to another Codex type or subtype.
    EntityType(Slug),
    /// A note or a folder, in a folder or at the top of Notes.
    Folder(Option<NotePath>),
    ResearchRoot,
}

/// A landing, the row its mark is on, and the mark.
type Marked = (Landing, SharedString, Mark);

impl Workspace {
    pub(super) fn can_drag(item: &BinderRef) -> bool {
        matches!(
            item,
            BinderRef::Document(_)
                | BinderRef::Section(_)
                | BinderRef::Entity(_)
                | BinderRef::Note(_)
                | BinderRef::NoteFolder(_)
                | BinderRef::Research(_) | BinderRef::ResearchFolder(_)
        )
    }

    /// Where `item` would land if it were dropped at `over`.
    pub(super) fn landing(&self, item: &BinderRef, over: &Over, cx: &App) -> Option<Marked> {
        // Filtered rows can hide siblings, so a visible gap cannot determine
        // an insertion point (docs/spec/workspace.md#ui-007).
        let filtered = !self.binder_filter.read(cx).value().trim().is_empty();
        let at = BinderRef::parse(&over.row);
        if let Some(target) = &at && target != item && (0.25..0.75).contains(&over.down)
            && (matches!((item, target), (BinderRef::Document(_), BinderRef::Document(_)))
                || matches!((item, target), (BinderRef::Note(a), BinderRef::Note(b)) if a.section() == b.section()))
        {
            return Some((Landing::Combine(target.clone()), over.row.clone(), Mark::Combine));
        }
        let landing = if let BinderRef::Document(document_id) = item {
            self.document_landing(document_id, at?, over, cx)
        } else if let BinderRef::Section(section) = item {
            self.section_landing(section, &at?, over, cx)
        } else if let BinderRef::Entity(entity) = item {
            self.entity_landing(entity, at?)
        } else if let BinderRef::Note(path) | BinderRef::NoteFolder(path) = item {
            self.note_landing(path, at, over)
        } else if let BinderRef::Research(path) | BinderRef::ResearchFolder(path) = item {
            self.note_landing(&NotePath::page_path(path)?, at, over)
        } else {
            None
        };
        landing.filter(|(_, _, mark)| !filtered || *mark == Mark::Into)
    }

    fn document_landing(&self, document_id: &Slug, at: BinderRef, over: &Over, cx: &App) -> Option<Marked> {
        let (structure, levels) = (&self.project.structure, self.project.levels());
        let moving_leaf = structure.section_of(document_id).filter(|s| s.is_file(levels));
        if let Some(item) = moving_leaf
            && matches!(at, BinderRef::Section(_))
        {
            return self.section_landing(&item.id, &at, over, cx);
        }
        if let BinderRef::Section(id) = at {
            let section = structure.section(&id)?;
            if section.is_file(levels)
                || moving_leaf.is_some_and(|m| !structure.can_move_into(&m.id, Some(&id), levels))
            {
                return None;
            }
            let children = structure.direct_children(Some(&id));
            let others = children
                .iter()
                .filter(|ix| moving_leaf.is_none_or(|m| structure.sections.get(**ix).map(|s| &s.id) != Some(&m.id)))
                .count();
            let already_last = moving_leaf.is_some_and(|m| {
                m.parent.as_ref() == Some(&id)
                    && children.last().and_then(|ix| structure.sections.get(*ix)).map(|s| &s.id) == Some(&m.id)
            });
            return (!already_last).then(|| (Landing::Scene { section: id, at: others }, over.row.clone(), Mark::Into));
        }
        if let BinderRef::Document(id) = at {
            if &id == document_id {
                return None;
            }
            let target_sec = structure.section_of(&id)?;
            let before = over.down < 0.5;
            let depth = self.depth_of(&over.row, cx);
            let mark = if before { Mark::Above { depth } } else { Mark::Below { depth } };
            if target_sec.is_file(levels) {
                if let Some(parent_id) = &target_sec.parent {
                    if moving_leaf.is_some_and(|m| !structure.can_move_into(&m.id, Some(parent_id), levels)) {
                        return None;
                    }
                    let children = structure.direct_children(Some(parent_id));
                    let ix = children
                        .iter()
                        .filter_map(|i| structure.sections.get(*i))
                        .filter(|s| moving_leaf.is_none_or(|m| m.id != s.id))
                        .position(|s| s.id == target_sec.id)?;
                    let pos = if before { ix } else { ix + 1 };
                    let stays = moving_leaf.is_some_and(|m| {
                        m.parent.as_ref() == Some(parent_id)
                            && children
                                .iter()
                                .position(|i| structure.sections.get(*i).map(|s| &s.id) == Some(&m.id))
                                == Some(pos)
                    });
                    return (!stays).then(|| (Landing::Scene { section: parent_id.clone(), at: pos }, over.row.clone(), mark));
                }
                // A top-level document has no parent to supply a child index.
                // Move its section beside the target section instead.
                let moving_id = moving_leaf.map(|m| m.id.clone())?;
                if !structure.can_be_beside(&moving_id, &target_sec.id, levels) {
                    return None;
                }
                let mut moved = structure.clone();
                let ok = moved.move_section_beside(&moving_id, &target_sec.id, !before, levels).is_ok()
                    && moved != *structure;
                return ok.then(|| (Landing::Beside { section: target_sec.id.clone(), after: !before }, over.row.clone(), mark));
            }
            let ix = target_sec.scenes.iter().filter(|other| *other != document_id).position(|other| *other == id)?;
            let pos = if before { ix } else { ix + 1 };
            let from = structure.section_of(document_id).map(|s| (s.id.clone(), s.scenes.iter().position(|x| x == document_id)));
            let stays = from == Some((target_sec.id.clone(), Some(pos)));
            return (!stays).then(|| (Landing::Scene { section: target_sec.id.clone(), at: pos }, over.row.clone(), mark));
        }
        None
    }

    /// The center of a folder row targets its contents when allowed.
    /// The edges place the item before or after the folder's whole subtree.
    fn section_landing(&self, moving: &Slug, at: &BinderRef, over: &Over, cx: &App) -> Option<Marked> {
        let (structure, levels) = (&self.project.structure, self.project.levels());
        let own = if let BinderRef::Section(id) = at { Some(id.clone()) } else { None };
        let row = if let BinderRef::Document(document_id) = at {
            structure.section_of(document_id)?
        } else {
            structure.section(own.as_ref()?)?
        };
        let around = structure.ancestors(&row.id);
        if &row.id == moving || around.iter().any(|s| &s.id == moving) {
            return None;
        }
        let parent = structure.ancestors(moving).last().map(|s| s.id.clone());
        let beside = [row].into_iter().chain(around.iter().rev().copied());
        let beside = beside.map(|s| &s.id).find(|id| structure.can_be_beside(moving, id, levels));
        let on_own_row = beside == Some(&row.id);
        let center = (0.25..0.8).contains(&over.down);
        let allowed = own.is_some() && structure.can_move_into(moving, Some(&row.id), levels);
        let into = !on_own_row || center;
        let landing = if allowed && into {
            let last = structure.sections.iter().rfind(|s| s.parent.as_ref() == Some(&row.id));
            let stays = parent.as_ref() == Some(&row.id) && last.is_some_and(|s| &s.id == moving);
            (!stays).then(|| (Landing::Into(row.id.clone()), over.row.clone(), Mark::Into))
        } else {
            let section = beside?.clone();
            let after = !on_own_row || over.down >= 0.5;
            let row = if on_own_row { over.row.clone() } else { BinderRef::Section(section.clone()).id() };
            let depth = self.depth_of(&row, cx);
            let below = || (self.last_row_in(row.clone(), cx), Mark::Below { depth });
            let (row, mark) = if after { below() } else { (row, Mark::Above { depth }) };
            Some((Landing::Beside { section, after }, row, mark))
        };
        landing.filter(|(landing, ..)| {
            let Landing::Beside { section, after } = landing else { return true };
            let mut moved = structure.clone();
            moved.move_section_beside(moving, section, *after, levels).is_ok() && moved != *structure
        })
    }

    pub(super) fn depth_of(&self, row: &SharedString, cx: &App) -> usize {
        let tree = self.binder.read(cx);
        tree.index_of(row).and_then(|ix| tree.entry(ix)).map_or(0, |entry| entry.depth())
    }

    /// The last row shown of those in `row`, or the row itself.
    pub(super) fn last_row_in(&self, row: SharedString, cx: &App) -> SharedString {
        let tree = self.binder.read(cx);
        let Some(ix) = tree.index_of(&row) else { return row };
        let depth = self.depth_of(&row, cx);
        let inside = (ix + 1..).map_while(|ix| tree.entry(ix)).take_while(|entry| entry.depth() > depth);
        inside.last().map_or(row, |entry| entry.item().id.clone())
    }

    fn entity_landing(&self, entity: &Slug, at: BinderRef) -> Option<Marked> {
        let current = self.project.entity(entity)?.meta().kind.clone();
        let target = match at {
            BinderRef::EntityType(kind) => kind,
            BinderRef::Entity(other) => self.project.entity(&other)?.meta().kind.clone(),
            BinderRef::Group(_)
            | BinderRef::Section(_)
            | BinderRef::Document(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Calendar(_)
            | BinderRef::Event(_)
            | BinderRef::Fact(_)
            | BinderRef::Thread(_)
            | BinderRef::Issue(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import
            | BinderRef::Note(_)
            | BinderRef::NoteFolder(_)
            | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_) => return None,
        };
        if target == current {
            return None;
        }
        let row = BinderRef::EntityType(target.clone());
        Some((Landing::EntityType(target), row.id(), Mark::Into))
    }

    fn note_landing(&self, path: &NotePath, at: Option<BinderRef>, over: &Over) -> Option<Marked> {
        // On a note: in the folder that one is in.
        if over.row == binder::RESEARCH.id() {
            if path.section() == longhand_core::items::Section::Research && path.parent().is_none() { return None; }
            return Some((Landing::ResearchRoot, binder::RESEARCH.id(), Mark::Into));
        }
        let into = if over.row == binder::NOTES.id() {
            None
        } else if let Some(BinderRef::ResearchFolder(folder)) = at {
            Some(NotePath::page_path(&folder)?)
        } else if let Some(BinderRef::Research(file)) = at {
            NotePath::page_path(&file)?.parent()
        } else if let Some(BinderRef::NoteFolder(folder)) = at {
            Some(folder)
        } else if let Some(BinderRef::Note(note)) = at {
            note.parent()
        } else {
            return None;
        };
        let inside = into.as_ref().is_some_and(|into| into == path || into.is_in(path));
        if inside || (path.parent() == into && (into.is_some() || path.section() == longhand_core::items::Section::Notes)) {
            return None;
        }
        let row = into.clone().map_or(binder::NOTES, BinderRef::folder);
        Some((Landing::Folder(into), row.id(), Mark::Into))
    }

    /// Put `item` where it was dropped.
    pub(in crate::workspace) fn land(
        &mut self,
        item: &BinderRef,
        landing: Landing,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (item, &landing) {
            (_, Landing::Combine(target)) => return self.combine_drop(target, item, window, cx),
            (BinderRef::Entity(entity), Landing::EntityType(kind)) => {
                return self.move_to_type(entity, kind.clone(), window, cx);
            }
            (BinderRef::Research(path) | BinderRef::ResearchFolder(path), Landing::Folder(folder)) => {
                if let Some(path) = NotePath::page_path(path) { self.move_note_into(&path, folder.as_ref(), cx); }
                return;
            }
            (BinderRef::Note(_) | BinderRef::NoteFolder(_) | BinderRef::Research(_) | BinderRef::ResearchFolder(_), Landing::ResearchRoot) => {
                let path = if let BinderRef::Note(path) | BinderRef::NoteFolder(path) = item {
                    Some(path.clone())
                } else if let BinderRef::Research(path) | BinderRef::ResearchFolder(path) = item {
                    NotePath::page_path(path)
                } else { None };
                if let Some(path) = path {
                    self.move_to_item_folder(&path, None, longhand_core::items::Section::Research, cx);
                }
                return;
            }
            (BinderRef::Note(path) | BinderRef::NoteFolder(path), Landing::Folder(folder)) => {
                return self.move_note_into(path, folder.as_ref(), cx);
            }
            _ => {}
        }
        let proposed = match (item, landing) {
            (BinderRef::Document(document_id), Landing::Scene { section, at }) => {
                self.project.plan_document_placement(document_id, Some((&section, at)))
            }
            (BinderRef::Document(document_id), Landing::Beside { section, after }) => {
                let Some(moving) = self.project.structure.section_of(document_id).map(|s| s.id.clone()) else { return };
                let mut order = self.project.structure.clone();
                order.move_section_beside(&moving, &section, after, self.project.levels()).map(|()| order)
            }
            (BinderRef::Section(moving), Landing::Beside { section, after }) => {
                let mut order = self.project.structure.clone();
                order.move_section_beside(moving, &section, after, self.project.levels()).map(|()| order)
            }
            (BinderRef::Section(_) | BinderRef::Document(_), Landing::Into(section)) => {
                return self.move_into(item, Some(&section), window, cx);
            }
            _ => return,
        };
        self.preview_move(item, proposed, window, cx);
    }
}
