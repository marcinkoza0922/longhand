//! The command palette and the workspace's pickers (`docs/design/ui/keymaps.md`).

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::{Event, Fact, Thread};

use super::{MoveSceneToChapter, Workspace};
use crate::binder::{BinderRef, StoryView};
use crate::commands;
use crate::picker::{self, Picker, PickerItem};

/// How many recent commands and items are remembered.
const MAX_RECENT: usize = 30;

impl Workspace {
    pub(super) fn on_commands(&mut self, _: &picker::Commands, window: &mut Window, cx: &mut Context<Self>) {
        // Key hints as they apply where the writer was, not in the palette.
        let focus = window.focused(cx).unwrap_or_else(|| self.focus.clone());
        let mut commands = commands::all(cx);
        // Recently used first, most recent first; the rest keep title order.
        commands.sort_by_key(|c| self.recent_commands.iter().position(|r| r == c.name).unwrap_or(usize::MAX));
        let items = commands
            .iter()
            .map(|c| {
                let binding = window.highest_precedence_binding_for_action_in(c.action.as_ref(), &focus);
                PickerItem::new(c.title.clone())
                    .keys(binding.as_ref().map(picker::format_binding))
                    .aliases(c.aliases)
                    .keywords(c.keywords.iter().copied())
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Run a command…",
            items,
            move |ix, window, cx| {
                let Some(command) = commands.get(ix) else { return };
                this.update(cx, |ws, cx| ws.remember_command(command.name, cx)).ok();
                window.dispatch_action(command.action.boxed_clone(), cx);
            },
            window,
            cx,
        )
        .update(cx, |picker, _| picker.set_help("keyboard.md#the-command-palette"));
    }

    pub(super) fn on_pick_scene(&mut self, _: &picker::Scenes, window: &mut Window, cx: &mut Context<Self>) {
        let structure = &self.project.structure;
        let placed = structure.chapters.iter().flat_map(|c| c.scenes.iter().map(move |s| (s, Some(c.title.as_str()))));
        let unplaced = self.project.unplaced_scenes().into_iter().map(|s| (s, None));
        let (targets, items) = placed
            .chain(unplaced)
            .map(|(id, chapter)| {
                let item = PickerItem::new(self.scene_title(id)).detail(chapter.unwrap_or("Unplaced").to_owned());
                (BinderRef::Scene(id.clone()), item)
            })
            .unzip();
        self.open_go_to("Go to scene…", targets, items, window, cx);
    }

    pub(super) fn on_pick_entity(&mut self, _: &picker::Entities, window: &mut Window, cx: &mut Context<Self>) {
        let (targets, items) = self.entity_items().into_iter().unzip();
        self.open_go_to("Go to entity…", targets, items, window, cx);
    }

    pub(super) fn on_pick_anything(&mut self, _: &picker::Everything, window: &mut Window, cx: &mut Context<Self>) {
        let mut entries = Vec::new();
        for chapter in &self.project.structure.chapters {
            entries.push((BinderRef::Chapter(chapter.id.clone()), PickerItem::new(chapter.title.clone()).detail("Chapter")));
            for id in &chapter.scenes {
                let detail = format!("Scene in {}", chapter.title);
                entries.push((BinderRef::Scene(id.clone()), PickerItem::new(self.scene_title(id)).detail(detail)));
            }
        }
        for id in self.project.unplaced_scenes() {
            entries.push((BinderRef::Scene(id.clone()), PickerItem::new(self.scene_title(id)).detail("Unplaced scene")));
        }
        entries.extend(self.entity_items());
        entries.extend(StoryView::ALL.map(|v| (BinderRef::View(v), PickerItem::new(v.path()).detail("Story view"))));
        let (targets, mut items): (Vec<BinderRef>, Vec<PickerItem>) = entries.into_iter().unzip();
        // Then the manual's sections, after the novel's own items.
        let (sections, manual): (Vec<String>, Vec<PickerItem>) = super::manual::manual_items(false, cx).into_iter().unzip();
        items.extend(manual);
        let this = cx.entity().downgrade();
        Picker::open(
            "Go to anything…",
            items,
            move |ix, window, cx| {
                // The novel's items, then the manual's sections.
                let section = ix.checked_sub(targets.len()).and_then(|ix| sections.get(ix));
                this.update(cx, |ws, cx| match (targets.get(ix), section) {
                    (Some(target), _) => ws.go_to(target.clone(), window, cx),
                    (None, Some(section)) => ws.open_manual(Some(section), true, window, cx),
                    (None, None) => {}
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn on_pick_recent(&mut self, _: &picker::Recent, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.open.as_ref().map(|o| o.target.id());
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
                        PickerItem::new(self.project.scene(id)?.meta().title.clone()).detail("Scene")
                    }
                    BinderRef::Chapter(id) => {
                        PickerItem::new(self.project.structure.chapter(id)?.title.clone()).detail("Chapter")
                    }
                    BinderRef::Entity(id) => {
                        let entity = self.project.entity(id)?.meta();
                        let kind = self.project.entity_type(&entity.kind).map_or(entity.kind.to_string(), |t| t.name.clone());
                        PickerItem::new(entity.name.clone()).detail(kind)
                    }
                    BinderRef::EntityType(id) => {
                        PickerItem::new(self.project.entity_type(id)?.name.clone()).detail("Entity type")
                    }
                    BinderRef::View(view) => PickerItem::new(view.path()).detail("Story view"),
                    BinderRef::Group(_)
                    | BinderRef::EntityGroup { .. }
                    | BinderRef::Story
                    | BinderRef::Finding(_)
                    | BinderRef::Calendar(_)
                    | BinderRef::Event(_)
                    | BinderRef::Fact(_)
                    | BinderRef::Thread(_)
                    | BinderRef::Manual
                    | BinderRef::Settings
                    | BinderRef::Import => return None,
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
        let marks: Vec<(String, crate::inspector::AnnotationRow)> = match self.show_revision_marks {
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

    pub(super) fn on_move_to_chapter(&mut self, _: &MoveSceneToChapter, window: &mut Window, cx: &mut Context<Self>) {
        let Some(BinderRef::Scene(scene)) = self.target(cx) else {
            return self.report("Select a scene to move.".into(), cx);
        };
        let current = self.project.structure.chapter_of(&scene).map(|c| c.id.clone());
        let (chapters, items): (Vec<Slug>, Vec<PickerItem>) = self
            .project
            .structure
            .chapters
            .iter()
            .map(|c| {
                let item = PickerItem::new(c.title.clone());
                let item = if Some(&c.id) == current.as_ref() { item.detail("current chapter") } else { item };
                (c.id.clone(), item)
            })
            .unzip();
        let this = cx.entity().downgrade();
        let title = self.scene_title(&scene);
        Picker::open(
            format!("Move “{title}” to chapter…"),
            items,
            move |ix, _, cx| {
                let Some(chapter) = chapters.get(ix) else { return };
                this.update(cx, |ws, cx| {
                    let end = ws.project.structure.chapter(chapter).map_or(0, |c| c.scenes.len());
                    match ws.project.place_scene(&scene, Some((chapter, end))) {
                        Ok(()) => ws.structure_changed(cx),
                        Err(e) => ws.report_error(e, cx),
                    }
                })
                .ok();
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
        Picker::open(
            placeholder,
            items,
            move |ix, window, cx| {
                let Some(target) = targets.get(ix).cloned() else { return };
                this.update(cx, |ws, cx| ws.go_to(target, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    /// Open a scene, an entity or a type; show a chapter in the binder.
    pub(super) fn go_to(&mut self, target: BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        if let BinderRef::Chapter(_) = &target {
            self.remember_item(&target, cx);
        }
        self.open_item(target, true, window, cx);
    }

    fn entity_items(&self) -> Vec<(BinderRef, PickerItem)> {
        self.project
            .entity_types()
            .flat_map(|(type_id, ty)| {
                self.project.entities_of(type_id).into_iter().map(|e| {
                    let meta = e.meta();
                    // Aliases are searchable too: "the Voss girl" finds Mara.
                    let mut detail = ty.name.clone();
                    if !meta.aliases.is_empty() {
                        detail = format!("{detail} · {}", meta.aliases.join(", "));
                    }
                    (BinderRef::Entity(meta.id.clone()), PickerItem::new(meta.name.clone()).detail(detail))
                })
            })
            .collect()
    }

    /// What the status bar and pickers call an item.
    pub(super) fn title_of(&self, item: &BinderRef) -> Option<String> {
        match item {
            BinderRef::Scene(id) => self.project.scene(id).map(|s| s.meta().title.clone()),
            BinderRef::Chapter(id) => self.project.structure.chapter(id).map(|c| c.title.clone()),
            BinderRef::Entity(id) => self.project.entity(id).map(|e| e.meta().name.clone()),
            BinderRef::EntityType(id) => self.project.entity_type(id).map(|t| format!("{} (type)", t.name)),
            BinderRef::Group(_) | BinderRef::EntityGroup { .. } => None,
            BinderRef::Story => Some("Story".to_owned()),
            BinderRef::View(view) => Some(view.path()),
            BinderRef::Calendar(id) => self.project.calendars().get(id).map(|c| format!("{} (calendar)", c.name)),
            BinderRef::Event(id) => self.project.record::<Event>(id).map(|r| r.title.clone()),
            BinderRef::Fact(id) => self.project.record::<Fact>(id).map(|r| r.statement.clone()),
            BinderRef::Thread(id) => self.project.record::<Thread>(id).map(|r| r.title.clone()),
            BinderRef::Finding(id) => self.project.finding(id).map(|f| f.finding().summary.clone()),
            BinderRef::Manual => Some("Manual".to_owned()),
            BinderRef::Settings => Some("Settings".to_owned()),
            BinderRef::Import => self.import.as_ref().map(|i| format!("Import: {}", i.name)),
        }
    }

    pub(super) fn scene_title(&self, id: &Slug) -> String {
        self.project.scene(id).map(|s| s.meta().title.clone()).unwrap_or_else(|| id.to_string())
    }

    fn remember_command(&mut self, name: &str, cx: &mut Context<Self>) {
        remember(&mut self.recent_commands, name);
        self.persist_ui_state(cx);
    }

    pub(super) fn remember_item(&mut self, item: &BinderRef, cx: &mut Context<Self>) {
        remember(&mut self.recent_items, &item.id());
        self.persist_ui_state(cx);
    }
}

/// Move `item` to the front of a most-recent-first list.
fn remember(list: &mut Vec<String>, item: &str) {
    list.retain(|i| i != item);
    list.insert(0, item.to_owned());
    list.truncate(MAX_RECENT);
}
