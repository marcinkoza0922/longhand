//! The workspace's pickers (`docs/design/ui/keymaps.md`); the command palette
//! is in `palette`.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::items::Section;
use longhand_core::note::NotePath;
use longhand_core::story::{Event, Fact, Thread};

use super::Workspace;
use crate::binder::{BinderRef, ManuscriptView, StoryView};
use crate::picker::{self, Picker, PickerItem};

/// How many recent commands and items are remembered.
const MAX_RECENT: usize = 30;

impl Workspace {
    pub(super) fn on_pick_scene(&mut self, _: &picker::Scenes, window: &mut Window, cx: &mut Context<Self>) {
        let (targets, items) = self.manuscript_destinations().into_iter().unzip();
        self.open_go_to("Go to manuscript item…", targets, items, window, cx);
    }

    /// Every scene with its enclosing section, in reading order, then the unplaced.
    pub(super) fn scene_items(&self) -> (Vec<Slug>, Vec<PickerItem>) {
        let structure = &self.project.structure;
        let placed = structure.sections.iter().flat_map(|c| {
            c.scenes.iter().map(move |s| {
                let parent = self.project.scene_parent(s).map(|p| p.title.as_str());
                (s, parent)
            })
        });
        let unplaced = self.project.unplaced_scenes().into_iter().map(|s| (s, None));
        (placed.chain(unplaced))
            .map(|(id, chapter)| {
                let item = PickerItem::new(self.scene_label(id)).detail(chapter.unwrap_or("Unplaced").to_owned());
                (id.clone(), item)
            })
            .unzip()
    }

    pub(super) fn on_pick_entity(&mut self, _: &picker::Entities, window: &mut Window, cx: &mut Context<Self>) {
        let (targets, items) = self.entity_items().into_iter().unzip();
        self.open_go_to("Go to entry…", targets, items, window, cx);
    }

    /// Use binder kinds regardless of a folder's or document's collation hint.
    fn manuscript_destinations(&self) -> Vec<(BinderRef, PickerItem)> {
        let mut entries = Vec::new();
        let levels = self.project.levels();
        for section in &self.project.structure.sections {
            if !section.is_file(levels) {
                let item = PickerItem::new(section.title.clone()).detail("Folder");
                entries.push((BinderRef::Section(section.id.clone()), item));
            }
            for id in &section.scenes {
                let detail = match self.project.scene_parent(id) {
                    Some(parent) => format!("Document in {}", parent.title),
                    None => "Document".to_owned(),
                };
                entries.push((BinderRef::Scene(id.clone()), PickerItem::new(self.scene_label(id)).detail(detail)));
            }
        }
        for id in self.project.unplaced_scenes() {
            entries.push((BinderRef::Scene(id.clone()), PickerItem::new(self.scene_label(id)).detail("Unplaced document")));
        }
        entries
    }

    /// Both sections can hold editable pages and files. Use the section
    /// for discovery and the document kind for the editor that opens it.
    fn reference_items(&self, section: Section) -> impl Iterator<Item = (BinderRef, PickerItem)> {
        let pages = self.project.pages()
            .filter(move |(path, _)| path.section() == section)
            .map(|(path, _)| (BinderRef::Note(path.clone()), note_item(path)));
        let (files, kind) = match section {
            Section::Notes => (self.project.note_files(), "Attachment in Notes"),
            Section::Research => (self.project.research(), "Research file"),
        };
        pages.chain(files.iter().filter_map(move |(path, entry)| {
            if NotePath::page_path(path).is_some_and(|p| self.project.note(&p).is_some()) { return None; }
            matches!(entry, longhand_core::research::Entry::File { .. })
                .then(|| (BinderRef::Research(path.clone()), PickerItem::new(path.clone()).detail(kind)))
        }))
    }

    pub(super) fn on_pick_note(&mut self, _: &picker::Notes, window: &mut Window, cx: &mut Context<Self>) {
        let (targets, items) = self.reference_items(Section::Notes).unzip();
        self.open_go_to("Go to note…", targets, items, window, cx);
    }

    pub(super) fn on_pick_research(&mut self, _: &picker::Research, window: &mut Window, cx: &mut Context<Self>) {
        let (targets, items) = self.reference_items(Section::Research).unzip();
        self.open_go_to("Go to research…", targets, items, window, cx);
    }

    pub(super) fn on_last_document(&mut self, _: &picker::LastDocument, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.project.structure.scenes().last().cloned();
        if let Some(id) = last {
            self.go_to(BinderRef::Scene(id), false, window, cx);
        } else {
            self.report("There are no documents in manuscript order.".into(), cx);
        }
    }

    fn destinations(&self) -> Vec<(BinderRef, PickerItem)> {
        let mut entries = self.manuscript_destinations();
        entries.extend(self.entity_items());
        entries.extend(self.reference_items(Section::Notes));
        entries.extend(self.reference_items(Section::Research));
        entries.extend(ManuscriptView::ALL.map(|view| {
            let item = PickerItem::new(view.label()).detail("Manuscript view").keywords(view.keywords().iter().copied());
            (BinderRef::Manuscript(view), item)
        }));
        entries.extend(StoryView::ALL.map(|v| (BinderRef::View(v), PickerItem::new(v.path()).detail("View"))));
        entries
    }

    /// The same project destinations as Go to anything, except the document
    /// that will stay in place. Enter always opens in the named pane.
    pub(super) fn choose_companion(&self, window: &mut Window, cx: &mut Context<Self>) {
        let (targets, items): (Vec<_>, _) = self.destinations().into_iter()
            .filter(|(item, _)| item.opens() && !self.is_open(item)).unzip();
        let this = cx.entity().downgrade();
        Picker::open(self.split_label(), items, move |ix, window, cx| {
            if let Some(target) = targets.into_iter().nth(ix) {
                this.update(cx, |ws, cx| ws.go_to(target, true, window, cx)).ok(); // closing
            }
        }, window, cx);
    }

    pub(super) fn on_pick_anything(&mut self, _: &picker::Everything, window: &mut Window, cx: &mut Context<Self>) {
        let (targets, mut items): (Vec<BinderRef>, Vec<PickerItem>) = self.destinations().into_iter().unzip();
        // Then the manual's sections, after the novel's own items.
        let (sections, manual): (Vec<String>, Vec<PickerItem>) = super::manual::manual_items(false, cx).into_iter().unzip();
        items.extend(manual);
        // The novel's items, then the manual's sections.
        let this = cx.entity().downgrade();
        let pick = move |to_side: bool| {
            let (this, targets, sections) = (this.clone(), targets.clone(), sections.clone());
            move |ix: usize, window: &mut Window, cx: &mut App| {
                let section = ix.checked_sub(targets.len()).and_then(|ix| sections.get(ix));
                this.update(cx, |ws, cx| match (targets.get(ix), section) {
                    (Some(target), _) => ws.go_to(target.clone(), to_side, window, cx),
                    (None, Some(section)) => {
                        if to_side {
                            ws.open_to_side(BinderRef::Manual, window, cx);
                        }
                        ws.open_manual(Some(section), true, window, cx);
                    }
                    (None, None) => {}
                })
                .ok(); // closing
            }
        };
        let picker = Picker::open("Go to anything…", items, pick(false), window, cx);
        picker.update(cx, |picker, _| picker.set_side(pick(true)));
    }

    pub(super) fn on_pick_recent(&mut self, _: &picker::Recent, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.pane.open.as_ref().map(|o| o.target.id());
        let (targets, items) = self
            .recent_items
            .iter()
            // The open scene isn't a place to go back to; skipping it puts
            // the previous item first, so the picker toggles between two.
            .filter(|id| Some(id.as_str()) != open.as_deref())
            .filter_map(|id| BinderRef::parse(id))
            .filter_map(|target| {
                let item = match &target {
                    BinderRef::Scene(id) => {
                        PickerItem::new(crate::scene_title::label(self.project.scene(id)?)).detail("Document")
                    }
                    BinderRef::Section(id) => {
                        let section = self.project.structure.section(id)?;
                        PickerItem::new(section.title.clone()).detail("Folder")
                    }
                    BinderRef::Entity(id) => {
                        let entity = self.project.entity(id)?.meta();
                        let kind = self.project.entity_type(&entity.kind).map_or(entity.kind.to_string(), |t| t.name.clone());
                        PickerItem::new(entity.name.clone()).detail(kind)
                    }
                    BinderRef::EntityType(id) => {
                        PickerItem::new(self.project.entity_type(id)?.name.clone()).detail("Type")
                    }
                    BinderRef::View(view) => PickerItem::new(view.path()).detail("View"),
                    BinderRef::Manuscript(view) => PickerItem::new(view.path())
                        .detail("Manuscript view")
                        .keywords(view.keywords().iter().copied()),
                    BinderRef::Research(path) if self.exists(&target) => PickerItem::new(path.clone()).detail("Research"),
                    BinderRef::Note(path) if self.exists(&target) => note_item(path),
                    BinderRef::Group(_)
                    | BinderRef::Finding(_)
                    | BinderRef::Calendar(_)
                    | BinderRef::Event(_)
                    | BinderRef::Fact(_)
                    | BinderRef::Thread(_)
                    | BinderRef::Manual
                    | BinderRef::Settings
                    | BinderRef::History
                    | BinderRef::Import
                    | BinderRef::Note(_)
                    | BinderRef::Research(_)
                    | BinderRef::ResearchFolder(_)
                    | BinderRef::NoteFolder(_) => return None,
                };
                Some((target, item))
            })
            .unzip();
        self.open_go_to("Go to recent…", targets, items, window, cx);
    }

    /// The open scene's comments and suggestions, open ones first, in text
    /// order, then its previous edits (while they are shown);
    /// Enter shows one in the editor.
    pub(super) fn on_pick_annotation(&mut self, _: &picker::Annotations, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_passage(false, window, cx);
    }

    pub(super) fn on_draft_marks(&mut self, _: &super::ShowDraftMarks, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_passage(true, window, cx);
    }

    fn pick_passage(&mut self, draft: bool, window: &mut Window, cx: &mut Context<Self>) {
        use longhand_core::annotation::Kind;
        let Some(list) = self.annotation_list(cx) else {
            return self.report("Open a manuscript document to find its comments and suggestions.".into(), cx);
        };
        let marks = if !draft && self.marks.revisions() { list.revisions } else { Vec::new() };
        let rows: Vec<_> = list.open.into_iter().chain(list.closed)
            .filter(|r| !draft || (r.status.is_open() && matches!(r.kind, Kind::Todo | Kind::Provisional))).collect();
        if draft && rows.is_empty() {
            return self.report_info("This document has no draft marks.".into(), None, cx);
        }
        if rows.is_empty() && marks.is_empty() {
            return self.report("This document has no comments or suggestions.".into(), cx);
        }
        let (ids, items): (Vec<String>, Vec<PickerItem>) = rows
            .into_iter()
            .map(|row| {
                let kind = match (&row.kind, row.status.is_open()) {
                    (Kind::Todo, _) => "TODO",
                    (Kind::Provisional, _) => "Provisional",
                    (Kind::Suggestion, true) => "Suggestion",
                    (Kind::Suggestion, false) => "Closed suggestion",
                    (_, true) => "Comment",
                    (_, false) => "Resolved comment",
                };
                let detail = format!("{kind} · {} · {}", row.author, row.summary);
                (row.id, PickerItem::new(format!("“{}”", row.excerpt)).detail(detail))
            })
            .chain(marks.into_iter().map(|row| {
                let label = if row.excerpt.is_empty() { row.summary.clone() } else { format!("“{}”", row.excerpt) };
                let detail = format!("Previous edit · {}", row.summary);
                (row.id, PickerItem::new(label).detail(detail))
            }))
            .unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            if draft { "Show draft marks…" } else { "Go to annotation…" },
            items,
            move |ix, window, cx| {
                let Some(id) = ids.get(ix).cloned() else { return };
                this.update(cx, |ws, cx| ws.jump_to_annotation(&id, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    /// Open a picker whose items are places to go.
    fn open_go_to(
        &mut self,
        placeholder: &'static str,
        targets: Vec<BinderRef>,
        items: Vec<PickerItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let this = cx.entity().downgrade();
        let pick = move |to_side: bool| {
            let (this, targets) = (this.clone(), targets.clone());
            move |ix: usize, window: &mut Window, cx: &mut App| {
                let Some(target) = targets.get(ix).cloned() else { return };
                this.update(cx, |ws, cx| ws.go_to(target, to_side, window, cx)).ok(); // closing
            }
        };
        let picker = Picker::open(placeholder, items, pick(false), window, cx);
        picker.update(cx, |picker, _| picker.set_side(pick(true)));
    }

    /// Open what was picked, here or in the other pane.
    pub(super) fn go_to(&mut self, target: BinderRef, to_side: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let BinderRef::Section(_) = &target {
            self.remember_item(&target, cx);
        }
        if to_side && target.opens() {
            self.open_to_side(target, window, cx);
        } else {
            self.open_item(target, true, window, cx);
        }
    }

    fn entity_items(&self) -> Vec<(BinderRef, PickerItem)> {
        self.project
            .entity_types_in_tree_order(None)
            .into_iter()
            .filter_map(|type_id| self.project.entity_type(&type_id).map(|ty| (type_id, ty)))
            .flat_map(|(type_id, ty)| {
                let icon = crate::assets::type_icon(self.project.entity_type_effective_icon(&type_id));
                self.project.entities_of(&type_id).into_iter().map(move |e| {
                    let meta = e.meta();
                    // Aliases are searchable too: "the Voss girl" finds Mara.
                    let mut detail = ty.name.clone();
                    if !meta.aliases.is_empty() {
                        detail = format!("{detail} · {}", meta.aliases.join(", "));
                    }
                    (
                        BinderRef::Entity(meta.id.clone()),
                        PickerItem::new(meta.name.clone()).icon(icon.clone()).detail(detail),
                    )
                })
            })
            .collect()
    }

    /// The stored title, also used in history and commit messages. A
    /// navigation excerpt must never end up in one of those.
    pub(super) fn title_of(&self, item: &BinderRef) -> Option<String> {
        match item {
            BinderRef::Scene(id) => self.project.scene(id).map(|s| s.meta().title.clone()),
            BinderRef::Section(id) => self.project.structure.section(id).map(|c| c.title.clone()),
            BinderRef::Entity(id) => self.project.entity(id).map(|e| e.meta().name.clone()),
            BinderRef::EntityType(id) => self.project.entity_type(id).map(|t| format!("{} (type)", t.name)),
            BinderRef::Group(_) => None,
            BinderRef::View(view) => Some(view.path()),
            BinderRef::Manuscript(view) => Some(view.path()),
            BinderRef::Calendar(id) => self.project.calendars().get(id).map(|c| format!("{} (calendar)", c.name)),
            BinderRef::Event(id) => self.project.record::<Event>(id).map(|r| r.title.clone()),
            BinderRef::Fact(id) => self.project.record::<Fact>(id).map(|r| r.statement.clone()),
            BinderRef::Thread(id) => self.project.record::<Thread>(id).map(|r| r.title.clone()),
            BinderRef::Finding(id) => self.project.finding(id).map(|f| f.finding().summary.clone()),
            BinderRef::Manual => Some("Manual".to_owned()),
            BinderRef::Settings => Some("Settings".to_owned()),
            BinderRef::History => Some("History".to_owned()),
            BinderRef::Import => self.import.as_ref().map(|i| format!("Import: {}", i.name)),
            BinderRef::Note(path) => self.project.note(path).map(|_| path.name().to_owned()),
            BinderRef::Research(path) | BinderRef::ResearchFolder(path) => path.rsplit('/').next().map(str::to_owned),
            BinderRef::NoteFolder(path) => Some(path.file_name().to_owned()),
        }
    }

    pub(super) fn scene_label(&self, id: &Slug) -> String {
        self.project.scene(id).map(crate::scene_title::label).unwrap_or_else(|| id.to_string())
    }

    /// The stored title for notes, history and deriving a title on split.
    pub(super) fn scene_title(&self, id: &Slug) -> String {
        self.project.scene(id).map(|s| s.meta().title.clone()).unwrap_or_else(|| id.to_string())
    }

    pub(super) fn remember_command(&mut self, name: &str, cx: &mut Context<Self>) {
        remember(&mut self.recent_commands, name);
        self.persist_ui_state(cx);
    }

    pub(super) fn remember_item(&mut self, item: &BinderRef, cx: &mut Context<Self>) {
        remember(&mut self.recent_items, &item.id());
        self.persist_ui_state(cx);
    }
}

/// A note in a picker, with the folder it is in.
fn note_item(path: &NotePath) -> PickerItem {
    let kind = match path.section() {
        Section::Notes => "Note",
        Section::Research => "Research page",
    };
    let detail = path.parent().map_or_else(|| kind.to_owned(), |folder| format!("{kind} in {folder}"));
    PickerItem::new(path.name().to_owned()).detail(detail)
}

/// Move `item` to the front of a most-recent-first list.
fn remember(list: &mut Vec<String>, item: &str) {
    list.retain(|i| i != item);
    list.insert(0, item.to_owned());
    list.truncate(MAX_RECENT);
}
