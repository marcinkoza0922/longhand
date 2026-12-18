//! The workspace's pickers (`docs/design/ui/keymaps.md`); the command palette
//! is in `palette`.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::note::NotePath;
use longhand_core::story::{Event, Fact, Thread};

use super::Workspace;
use crate::binder::{BinderRef, Editorial, ManuscriptView, StoryView};
use crate::picker::{self, Picker, PickerItem};

/// How many recent commands and items are remembered.
const MAX_RECENT: usize = 30;

impl Workspace {
    pub(super) fn on_pick_scene(&mut self, _: &picker::Scenes, window: &mut Window, cx: &mut Context<Self>) {
        let (scenes, items) = self.scene_items();
        self.open_go_to("Go to scene…", scenes.into_iter().map(BinderRef::Scene).collect(), items, window, cx);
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

    fn destinations(&self) -> Vec<(BinderRef, PickerItem)> {
        let mut entries = Vec::new();
        let levels = self.project.levels();
        for section in &self.project.structure.sections {
            let is_single_leaf = levels.is_leaf(&section.level) && section.scenes.len() == 1;
            if !is_single_leaf {
                let item = PickerItem::new(section.title.clone()).detail(self.project.level_name(section));
                entries.push((BinderRef::Section(section.id.clone()), item));
            }
            for id in &section.scenes {
                let level_name = self.project.scene_level(id).map_or_else(|| "Scene".to_owned(), |l| l.name.clone());
                let detail = match self.project.scene_parent(id) {
                    Some(parent) => format!("{level_name} in {}", parent.title),
                    None => level_name,
                };
                entries.push((BinderRef::Scene(id.clone()), PickerItem::new(self.scene_label(id)).detail(detail)));
            }
        }
        for id in self.project.unplaced_scenes() {
            entries.push((BinderRef::Scene(id.clone()), PickerItem::new(self.scene_label(id)).detail("Unplaced scene")));
        }
        entries.extend(self.entity_items());
        entries.extend(self.project.notes().map(|(path, _)| (BinderRef::Note(path.clone()), note_item(path))));
        for (path, entry) in self.project.research() {
            if matches!(entry, longhand_core::research::Entry::File { .. }) {
                entries.push((BinderRef::Research(path.clone()), PickerItem::new(path.clone()).detail("Research")));
            }
        }
        let views = ManuscriptView::ALL.map(|v| {
            let item = PickerItem::new(v.label()).detail("Manuscript view");
            (v, if v == ManuscriptView::Corkboard { item.keywords(["cards"]) } else { item })
        });
        entries.extend(views.map(|(v, item)| (BinderRef::Manuscript(v), item)));
        entries.extend(StoryView::ALL.map(|v| (BinderRef::View(v), PickerItem::new(v.path()).detail("View"))));
        entries.extend(Editorial::ALL.map(|v| (BinderRef::Editorial(v), PickerItem::new(v.label()).detail("Editorial"))));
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
                        let detail = self.project.scene_level(id).map_or_else(|| "Scene".to_owned(), |l| l.name.clone());
                        PickerItem::new(crate::scene_title::label(self.project.scene(id)?)).detail(detail)
                    }
                    BinderRef::Section(id) => {
                        let section = self.project.structure.section(id)?;
                        PickerItem::new(section.title.clone()).detail(self.project.level_name(section))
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
                    BinderRef::Editorial(view) => PickerItem::new(view.label()).detail("Editorial"),
                    BinderRef::Manuscript(view) => PickerItem::new(view.path()).detail("Manuscript view"),
                    BinderRef::Research(path) if self.exists(&target) => PickerItem::new(path.clone()).detail("Research"),
                    BinderRef::Note(path) if self.exists(&target) => note_item(path),
                    BinderRef::Group(_)
                    | BinderRef::Finding(_)
                    | BinderRef::Calendar(_)
                    | BinderRef::Event(_)
                    | BinderRef::Fact(_)
                    | BinderRef::FactGroup(_)
                    | BinderRef::FactType(_)
                    | BinderRef::FactEntity(_)
                    | BinderRef::Thread(_)
                    | BinderRef::Manual
                    | BinderRef::Settings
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
    /// order, then its revision marks by pass (while they are shown);
    /// Enter shows one in the editor.
    pub(super) fn on_pick_annotation(&mut self, _: &picker::Annotations, window: &mut Window, cx: &mut Context<Self>) {
        let Some(list) = self.annotation_list(cx) else {
            return self.report("Open a scene to find its comments and suggestions.".into(), cx);
        };
        let marks: Vec<(String, crate::inspector::AnnotationRow)> = match self.marks.revisions() {
            true => (list.revisions.iter())
                .flat_map(|group| group.rows.iter().map(|row| (group.name.clone(), row.clone())))
                .collect(),
            false => Vec::new(),
        };
        let rows: Vec<_> = list.open.into_iter().chain(list.closed).collect();
        if rows.is_empty() && marks.is_empty() {
            return self.report("This scene has no comments or suggestions.".into(), cx);
        }
        let (ids, items): (Vec<String>, Vec<PickerItem>) = rows
            .into_iter()
            .map(|row| {
                let kind = match (&row.kind, row.status.is_open()) {
                    (longhand_core::annotation::Kind::Suggestion, true) => "Suggestion",
                    (longhand_core::annotation::Kind::Suggestion, false) => "Closed suggestion",
                    (_, true) => "Comment",
                    (_, false) => "Resolved comment",
                };
                let detail = format!("{kind} · {} · {}", row.author, row.summary);
                (row.id, PickerItem::new(format!("“{}”", row.excerpt)).detail(detail))
            })
            .chain(marks.into_iter().map(|(pass, row)| {
                let label = if row.excerpt.is_empty() { row.summary.clone() } else { format!("“{}”", row.excerpt) };
                let detail = format!("Revision mark · {pass} · {}", row.summary);
                (row.id, PickerItem::new(label).detail(detail))
            }))
            .unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            "Go to annotation…",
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
            BinderRef::Editorial(view) => Some(view.label().to_owned()),
            BinderRef::Manuscript(view) => Some(view.path()),
            BinderRef::Calendar(id) => self.project.calendars().get(id).map(|c| format!("{} (calendar)", c.name)),
            BinderRef::Event(id) => self.project.record::<Event>(id).map(|r| r.title.clone()),
            BinderRef::Fact(id) => self.project.record::<Fact>(id).map(|r| r.statement.clone()),
            BinderRef::FactGroup(id) => self.project.fact_group(id).map(|g| g.name.clone()),
            BinderRef::FactType(id) => self.project.entity_type(id).map(|t| t.name.clone()),
            BinderRef::FactEntity(id) => self.project.entity(id).map(|e| e.meta().name.clone()),
            BinderRef::Thread(id) => self.project.record::<Thread>(id).map(|r| r.title.clone()),
            BinderRef::Finding(id) => self.project.finding(id).map(|f| f.finding().summary.clone()),
            BinderRef::Manual => Some("Manual".to_owned()),
            BinderRef::Settings => Some("Settings".to_owned()),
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
    let detail = path.parent().map_or_else(|| "Note".to_owned(), |folder| format!("Note in {folder}"));
    PickerItem::new(path.name().to_owned()).detail(detail)
}

/// Move `item` to the front of a most-recent-first list.
fn remember(list: &mut Vec<String>, item: &str) {
    list.retain(|i| i != item);
    list.insert(0, item.to_owned());
    list.truncate(MAX_RECENT);
}
