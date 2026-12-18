//! Row icons, misplaced-section notes, research cover labels and finding
//! status labels shown alongside rows in the binder tree.

use std::collections::HashMap;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::*;

use super::super::Workspace;
use crate::assets::type_icon;
use crate::binder::{self, BinderRef};

impl Workspace {
    /// The icons of the sections' rows, manuscripts and the entity types', by row id.
    pub(super) fn binder_icons(&self) -> HashMap<SharedString, SharedString> {
        let types = (self.project.entity_types()).map(|(id, _)| {
            (BinderRef::EntityType(id.clone()).id(), type_icon(self.project.entity_type_effective_icon(id)))
        });
        let sections = [
            (binder::MANUSCRIPT, LucideIcon::BookOpen),
            (binder::CODEX, LucideIcon::Library),
            (binder::EVENTS, LucideIcon::Clock),
            (binder::FACTS, LucideIcon::Lightbulb),
            (binder::CALENDARS, LucideIcon::CalendarDays),
            (binder::NOTES, LucideIcon::Notebook),
            (binder::EDITORIAL, LucideIcon::Book),
            (BinderRef::View(binder::StoryView::Findings), LucideIcon::Flag),
            (binder::RESEARCH, LucideIcon::Folder),
        ];
        let fact_groups = self
            .project
            .fact_groups()
            .keys()
            .map(|id| (BinderRef::FactGroup(id.clone()).id(), LucideIcon::Folder.path()));
        let fact_types = self.project.entity_types().map(|(id, _)| {
            (BinderRef::FactType(id.clone()).id(), type_icon(self.project.entity_type_effective_icon(id)))
        });
        let fact_entities = self
            .project
            .entities()
            .map(|(id, _)| (BinderRef::FactEntity(id.clone()).id(), LucideIcon::Folder.path()));
        // So that an empty one doesn't look like a note.
        let folders = (self.project.note_folders().into_iter())
            .map(|folder| (BinderRef::NoteFolder(folder.clone()).id(), LucideIcon::Folder.path()));
        let research = self
            .project
            .research()
            .iter()
            .filter(|(_, entry)| matches!(entry, longhand_core::research::Entry::Folder))
            .map(|(path, _)| (BinderRef::ResearchFolder(path.clone()).id(), LucideIcon::Folder.path()));
        let levels = self.project.levels();
        let container_sections = self
            .project
            .structure
            .sections
            .iter()
            .filter(|s| !levels.is_leaf(&s.level) && !levels.is_manuscript(&s.level))
            .map(|s| (BinderRef::Section(s.id.clone()).id(), LucideIcon::Folder.path()));
        let manuscripts = self.project.manuscripts().map(|section| {
            let row = if levels.is_leaf(&section.level)
                && let [scene_id] = section.scenes.as_slice()
            {
                BinderRef::Scene(scene_id.clone())
            } else {
                BinderRef::Section(section.id.clone())
            };
            (row.id(), LucideIcon::BookMarked.path())
        });
        types
            .chain(fact_groups)
            .chain(fact_types)
            .chain(fact_entities)
            .chain(container_sections)
            .chain(manuscripts)
            .chain(research)
            .chain(folders)
            .chain(sections.map(|(row, icon)| (row.id(), icon.path())))
            .collect()
    }

    /// Why each section that the novel's levels don't allow where it is isn't
    /// allowed there, by row id.
    pub(in crate::workspace) fn misplaced_sections(&self) -> HashMap<SharedString, SharedString> {
        let mistakes = self.project.structure.mistakes(self.project.levels()).into_iter();
        mistakes.map(|m| (BinderRef::Section(m.section).id(), m.message.into())).collect()
    }

    /// Resolve the project and book covers against the inventory. A
    /// missing file gets a warning on the section, never a phantom row.
    pub(in crate::workspace) fn research_labels(&self) -> HashMap<SharedString, SharedString> {
        let manifest = &self.project.manifest;
        let books = manifest.manuscript.books.values().filter_map(|book| book.cover.as_deref());
        let covers = manifest.export.cover.as_deref().into_iter().chain(books);
        let mut labels = HashMap::new();
        for cover in covers {
            let file = self.root().join(cover.trim());
            let Ok(relative) = file.strip_prefix(self.root()) else { continue };
            let Some(path) = relative.to_str().filter(|path| path.starts_with("research/")) else { continue };
            let item = BinderRef::Research(path.to_owned());
            if self.exists(&item) {
                labels.insert(item.id(), "cover".into());
            } else {
                labels.insert(binder::RESEARCH.id(), "missing cover".into());
            }
        }
        labels
    }

    /// What the binder says beside Editorial › Findings (how many are open),
    /// bubbled up onto Editorial so open findings aren't hidden when collapsed.
    pub(super) fn finding_notes(&self) -> HashMap<SharedString, SharedString> {
        let mut notes = HashMap::new();
        let open = self.project.open_findings();
        if open > 0 {
            let label: SharedString = format!("{open} open").into();
            notes.insert(BinderRef::View(binder::StoryView::Findings).id(), label.clone());
            notes.insert(binder::EDITORIAL.id(), label);
        }
        notes
    }
}
