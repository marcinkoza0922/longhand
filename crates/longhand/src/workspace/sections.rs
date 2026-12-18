//! The manuscript's sections in the binder: chapters, parts and whatever
//! else the novel's levels are called (`docs/design/sections/manuscript-levels.md`).
//! New ones, renaming, moving and deleting.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::structure::Section;
use longhand_core::templates::Kind;

use super::{MoveNote, MoveTo, NewSection, NewSectionOfLevel, Workspace};
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

/// Make a section of `level` near the selection: an item of the binder's
/// menu. Not a command (it needs its level), so neither listed nor bindable.
#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = workspace, no_json, no_register)]
pub struct NewSectionOf {
    pub level: Slug,
}

impl Workspace {
    /// The section the selection is in, or is.
    pub(super) fn target_section(&self, cx: &App) -> Option<Slug> {
        let target = self.target(cx)?;
        if let BinderRef::Scene(id) = &target {
            return self.project.structure.section_of(id).map(|s| s.id.clone());
        }
        if let BinderRef::Section(id) = target { Some(id) } else { None }
    }

    /// A new section of the primary chapter level (with a first scene if the
    /// chapter level is a container, or as a text file directly if it is a leaf).
    pub(super) fn on_new_section(&mut self, _: &NewSection, window: &mut Window, cx: &mut Context<Self>) {
        let level = self.project.levels().chapter_level().id.clone();
        self.new_section(&level, window, cx);
    }

    pub(super) fn on_new_section_of(&mut self, action: &NewSectionOf, window: &mut Window, cx: &mut Context<Self>) {
        self.new_section(&action.level, window, cx);
    }

    /// New section…: ask for the level, if the novel has more than one.
    pub(super) fn on_new_section_of_level(
        &mut self,
        _: &NewSectionOfLevel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let levels = self.project.levels();
        if levels.count() == 1 {
            return self.on_new_section(&NewSection, window, cx);
        }
        let (ids, items): (Vec<Slug>, Vec<PickerItem>) =
            levels.iter().map(|l| (l.id.clone(), PickerItem::new(l.name.clone()))).unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            "New section…",
            items,
            move |ix, window, cx| {
                let Some(level) = ids.get(ix) else { return };
                this.update(cx, |ws, cx| ws.new_section(level, window, cx)).ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// Make a section or leaf text file of `level` near the selection.
    fn new_section(&mut self, level: &Slug, window: &mut Window, cx: &mut Context<Self>) {
        let near = self.target_section(cx);
        let in_manuscript = self.project.levels().manuscript_ancestor(level).is_some();
        let is_leaf = self.project.levels().is_leaf(level);
        let is_chapter = self.project.levels().is_chapter_level(level);
        if !in_manuscript {
            if is_chapter {
                let level = level.clone();
                return self.pick_new_template(Kind::Chapter, near.clone().as_ref(), window, cx, move |ws, choice, window, cx| {
                    ws.new_section_near(&level, near, Some((Kind::Chapter, choice)), window, cx);
                });
            }
            if is_leaf {
                let level = level.clone();
                return self.pick_new_template(Kind::Scene, near.clone().as_ref(), window, cx, move |ws, choice, window, cx| {
                    ws.new_section_near(&level, near, Some((Kind::Scene, choice)), window, cx);
                });
            }
            return self.new_section_near(level, near, None, window, cx);
        }
        let level = level.clone();
        self.with_destination(window, cx, move |ws, book, window, cx| {
            let near = near.filter(|id| book.is_none() || ws.project.manuscript_of(id).map(|s| &s.id) == book.as_ref());
            let near = near.or(book);
            if ws.project.levels().is_chapter_level(&level) {
                ws.pick_new_template(Kind::Chapter, near.clone().as_ref(), window, cx, move |ws, choice, window, cx| {
                    ws.new_section_near(&level, near, Some((Kind::Chapter, choice)), window, cx);
                });
            } else if ws.project.levels().is_leaf(&level) {
                ws.pick_new_template(Kind::Scene, near.clone().as_ref(), window, cx, move |ws, choice, window, cx| {
                    ws.new_section_near(&level, near, Some((Kind::Scene, choice)), window, cx);
                });
            } else {
                ws.new_section_near(&level, near, None, window, cx);
            }
        });
    }

    /// The suggested binder title counts all existing sections, even
    /// when inserting in the middle changes the printed chapter number.
    pub(super) fn new_section_number(&self, level: &Slug, book: Option<&Section>) -> usize {
        let sections = &self.project.structure.sections;
        let inside = book.filter(|s| &s.level != level)
            .and_then(|s| self.project.structure.subtree(&s.id)).and_then(|range| sections.get(range)).unwrap_or(sections);
        inside.iter().filter(|s| &s.level == level).count() + 1
    }

    /// Create a direct child from the combined chapter/section text editor.
    /// For leaf scenes inside a chapter, inherit the chapter's title without prompting.
    pub(super) fn new_child_from_reader(&mut self, level: &Slug, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.levels().is_leaf(level)
            && let Some(BinderRef::Section(parent_id)) = self.pane.target().cloned()
            && let Some(parent_title) = self.project.structure.section(&parent_id).map(|s| s.title.clone())
        {
            let level = level.clone();
            let near = parent_id.clone();
            return self.pick_new_template(Kind::Scene, Some(&near), window, cx, move |ws, choice, window, cx| {
                let result = ws.project.create_leaf_item(&level, &parent_title, Some(&parent_id), None, "", |meta| {
                    meta.template = choice;
                });
                ws.created_scene(result, window, cx);
            });
        }
        self.new_section(level, window, cx);
    }

    /// Add a new child of `level` inside `parent` (from Outline or Corkboard),
    /// prompting with a smart pattern-detected title.
    pub(super) fn add_item_in(
        &mut self,
        parent: Option<Slug>,
        level: &Slug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let levels = self.project.levels();
        let is_leaf = levels.is_leaf(level);
        let is_chapter = levels.is_chapter_level(level);
        let level = level.clone();
        let near = parent.clone();
        if is_chapter && !is_leaf {
            self.pick_new_template(Kind::Chapter, near.as_ref(), window, cx, move |ws, choice, window, cx| {
                ws.new_section_near(&level, parent, Some((Kind::Chapter, choice)), window, cx);
            });
        } else if is_leaf {
            self.pick_new_template(Kind::Scene, near.as_ref(), window, cx, move |ws, choice, window, cx| {
                ws.new_section_near(&level, parent, Some((Kind::Scene, choice)), window, cx);
            });
        } else {
            self.new_section_near(&level, parent, None, window, cx);
        }
    }

    pub(super) fn new_section_near(
        &mut self,
        level: &Slug,
        near: Option<Slug>,
        template: Option<(Kind, Option<Slug>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(level_def) = self.project.levels().get(level).cloned() else { return };
        let is_leaf = self.project.levels().is_leaf(level);
        let word = level_def.lower();
        let required = !is_leaf || level_def.in_book;
        let book = near.as_ref().and_then(|id| self.project.manuscript_of(id));
        let default_roman = self.project.levels().is_chapter_level(level)
            && self
                .project
                .template(
                    Kind::Chapter,
                    book.map(|s| &s.id),
                    template.as_ref().and_then(|(k, c)| matches!(k, Kind::Chapter).then_some(c.as_ref()).flatten()),
                )
                .number_style
                == longhand_core::templates::NumberStyle::Roman;
        let parent_hint = near.as_ref().and_then(|id| {
            let sec = self.project.structure.section(id)?;
            if self.project.levels().allows(Some(&sec.level), level) {
                Some(sec.id.clone())
            } else {
                sec.parent.clone()
            }
        });
        let suggested = self.project.suggest_next_title(level, parent_hint.as_ref(), default_roman);
        let detail = if required { "Title" } else { "Title (optional)" };
        let level = level.clone();
        self.prompt(
            format!("New {word}"),
            detail,
            suggested,
            "Create",
            move |ws, title, window, cx| {
                let trimmed = title.trim();
                if required && trimmed.is_empty() {
                    return Err(format!("A {word} needs a title."));
                }
                let chosen = if is_leaf {
                    crate::scene_title::stored(trimmed).to_owned()
                } else {
                    trimmed.to_owned()
                };
                ws.create_section_now(&level, Some(chosen), near.clone(), template.clone(), window, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn create_section_now(
        &mut self,
        level: &Slug,
        explicit_title: Option<String>,
        near: Option<Slug>,
        template: Option<(Kind, Option<Slug>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(level_def) = self.project.levels().get(level).cloned() else { return };
        let name = &level_def.name;
        let book = near.as_ref().and_then(|id| self.project.manuscript_of(id));
        let number = self.new_section_number(level, book);
        if self.project.levels().is_leaf(level) {
            let title = explicit_title.unwrap_or_else(|| {
                if !level_def.in_book {
                    longhand_core::scene::UNTITLED.to_owned()
                } else if let Some((Kind::Chapter, ref choice)) = template {
                    let chapter = self.project.template(Kind::Chapter, book.map(|s| &s.id), choice.as_ref());
                    chapter.chapter_title(name, number)
                } else {
                    format!("{name} {number}")
                }
            });
            let parent = near.as_ref().filter(|pid| {
                self.project
                    .structure
                    .section(pid)
                    .is_some_and(|s| self.project.levels().allows(Some(&s.level), level))
            });
            let result = if let Some(pid) = parent {
                let choice = template.and_then(|(_, c)| c);
                self.project.create_leaf_item(level, &title, Some(pid), None, "", |meta| {
                    meta.template = choice;
                })
            } else {
                self.project.create_section(level, &title, near.as_ref()).and_then(|sec_id| {
                    self.project
                        .structure
                        .section(&sec_id)
                        .and_then(|s| s.scenes.first().cloned())
                        .ok_or_else(|| longhand_core::Error::Invalid("missing leaf text file".into()))
                })
            };
            return self.created_scene(result, window, cx);
        }
        if let Some((kind, choice)) = template
            && self.project.levels().is_chapter_level(level)
        {
            let explicit = match kind {
                Kind::Chapter => choice.as_ref(),
                Kind::Scene => None,
            };
            let title = explicit_title.unwrap_or_else(|| {
                let chapter = self.project.template(Kind::Chapter, book.map(|s| &s.id), explicit);
                chapter.chapter_title(name, number)
            });
            let result = self.project.create_chapter_with_scene(&title, near.as_ref(), kind, choice);
            return self.created_scene(result, window, cx);
        }
        let title = explicit_title.unwrap_or_else(|| format!("{name} {number}"));
        match self.project.create_section(level, &title, near.as_ref()) {
            Ok(id) => {
                self.structure_changed(cx);
                if let Some(doc) = self.manuscript().filter(|doc| doc.has_scenes()).cloned() {
                    doc.reveal_section(&id, cx);
                } else {
                    self.select_in_binder(&BinderRef::Section(id), cx);
                }
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn created_scene(&mut self, result: longhand_core::Result<Slug>, window: &mut Window, cx: &mut Context<Self>) {
        match result {
            Ok(scene) => {
                self.structure_changed(cx);
                if !self.show_new_scene(&scene, window, cx) {
                    self.open_scene(scene, true, window, cx);
                }
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// What the section's level is called, inside a sentence: "chapter".
    fn level_word(&self, id: &Slug) -> String {
        self.project.structure.section(id).map_or_else(String::new, |s| self.project.level_name(s).to_lowercase())
    }

    pub(super) fn rename_section(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let Some(title) = self.project.structure.section(&id).map(|s| s.title.clone()) else { return };
        let heading = format!("Rename {}", self.level_word(&id));
        self.prompt(heading, "Title", title, "Rename", move |this, title, _, cx| {
            this.project.rename_section(&id, &title).map_err(|e| e.to_string())?;
            this.structure_changed(cx);
            Ok(())
        }, window, cx);
    }

    pub(super) fn change_section_id(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let heading = format!("Change {} ID", self.level_word(&id));
        let detail = "ID in structure.toml (lowercase letters, digits and hyphens)";
        self.prompt(
            heading,
            detail,
            id.to_string(),
            "Change ID",
            move |this, new, _, cx| {
                let new = Slug::new(new.trim()).map_err(|e| e.to_string())?;
                this.save_both(cx)?;
                this.project.change_section_id(&id, &new).map_err(|e| e.to_string())?;
                if this.writing.progress.book.as_ref() == Some(&id) {
                    this.writing.progress.book = Some(new.clone());
                }
                let moved = |item: &BinderRef| {
                    (item == &BinderRef::Section(id.clone())).then(|| BinderRef::Section(new.clone()))
                };
                if let Some(open) = &mut this.pane.open
                    && let Some(target) = moved(&open.target)
                {
                    open.target = target;
                }
                this.documents_moved(moved);
                this.structure_changed(cx);
                this.select_in_binder(&BinderRef::Section(new), cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    /// Ask whether to delete a section, saying what becomes of what it holds.
    pub(super) fn ask_to_delete_section(&mut self, id: Slug, window: &mut Window, cx: &mut Context<Self>) {
        let structure = &self.project.structure;
        let (Some(section), Some(inside)) = (structure.section(&id), structure.subtree(&id)) else { return };
        let word = self.level_word(&id);
        let scenes = match section.scenes.len() {
            0 => None,
            1 => Some("Its scene is kept, under “Unplaced scenes”.".to_owned()),
            n => Some(format!("Its {n} scenes are kept, under “Unplaced scenes”.")),
        };
        let held = match inside.len().saturating_sub(1) {
            0 => None,
            1 => Some("The section in it is kept, in its place in the order.".to_owned()),
            n => Some(format!("The {n} sections in it are kept, in their places in the order.")),
        };
        let mut description = match (held, scenes) {
            (None, None) => format!("The {word} is empty."),
            (held, scenes) => held.into_iter().chain(scenes).collect::<Vec<_>>().join(" "),
        };
        if self.project.manuscript(&id).is_some() {
            let mut after = structure.clone();
            if let Err(e) = after.delete_section(&id, self.project.levels()) {
                return self.report_error(e, cx);
            }
            if let Some(child) = structure.sections.get(inside.start + 1).filter(|s| s.parent.as_ref() == Some(&id))
                && let Some(book) = after.manuscript_of(&child.id, self.project.levels())
            {
                description.push_str(&format!(" Its contents will join “{}”.", book.title));
            }
            if self.project.book_settings(Some(&id)).is_some() {
                description.push_str(" Its manuscript settings will be removed.");
            }
        }
        let heading = format!("Delete the {word} “{}”?", section.title);
        Self::confirm_delete(heading, &description, window, cx, move |ws, _, cx| {
            ws.delete_section_now(&id, cx);
        });
    }

    pub(super) fn delete_section_now(&mut self, id: &Slug, cx: &mut Context<Self>) {
        let Some(change) = self.commit_before_deleting(&BinderRef::Section(id.clone()), cx) else { return };
        match self.project.delete_section(id) {
            Ok(_) => {
                self.structure_changed(cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    /// Move to…: the places the levels allow for the selected scene or
    /// section. It goes to the end of the one picked.
    pub(super) fn on_move_to(&mut self, _: &MoveTo, window: &mut Window, cx: &mut Context<Self>) {
        let structure = &self.project.structure;
        let (title, places, current) = match self.target(cx) {
            Some(BinderRef::Scene(id)) => {
                let levels = self.project.levels();
                let leaf_sec = structure.section_of(&id).filter(|s| levels.is_leaf(&s.level));
                let places = match leaf_sec {
                    Some(sec) => structure.section_places(&sec.id, levels),
                    None => structure
                        .sections
                        .iter()
                        .filter(|s| levels.has_leaf_child(&s.level))
                        .map(|s| Some(s.id.clone()))
                        .collect(),
                };
                let current = self.project.scene_parent(&id).map(|s| Some(s.id.clone()));
                (self.scene_title(&id), places, current)
            }
            Some(BinderRef::Section(id)) => {
                let Some(section) = structure.section(&id) else { return };
                let around = structure.ancestors(&id).last().map(|s| s.id.clone());
                (section.title.clone(), structure.section_places(&id, self.project.levels()), Some(around))
            }
            Some(BinderRef::Note(_) | BinderRef::NoteFolder(_)) => return self.on_move_note(&MoveNote, window, cx),
            _ => return self.report("Select a scene, a section of the manuscript or a note to move.".into(), cx),
        };
        if places.iter().all(|place| Some(place) == current.as_ref()) {
            return self.report(format!("There is nowhere else to move “{title}” to.").into(), cx);
        }
        let items = places.iter().map(|place| {
            let here = Some(place) == current.as_ref();
            let Some(id) = place else {
                let item = PickerItem::new("On its own, in no other section");
                return if here { item.detail("where it is now") } else { item };
            };
            let path = self.project.section_path(id);
            let detail = [path.as_str(), if here { "where it is now" } else { "" }];
            let detail = detail.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            PickerItem::new(self.title_of(&BinderRef::Section(id.clone())).unwrap_or_default()).detail(detail)
        });
        let items = items.collect();
        let Some(moving) = self.target(cx) else { return };
        let this = cx.entity().downgrade();
        Picker::open(
            format!("Move “{title}” to…"),
            items,
            move |ix, window, cx| {
                let Some(place) = places.get(ix) else { return };
                this.update(cx, |ws, cx| ws.move_into(&moving, place.as_ref(), window, cx)).ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// Move a scene or a section to the end of section `into`.
    pub(super) fn move_into(
        &mut self,
        moving: &BinderRef,
        into: Option<&Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let proposed = match (moving, into) {
            (BinderRef::Scene(scene), Some(into)) => {
                let end = self.project.structure.direct_children(Some(into)).len();
                self.project.plan_scene_placement(scene, Some((into, end)))
            }
            (BinderRef::Scene(scene), None) => {
                let Some(sec_id) = self
                    .project
                    .structure
                    .section_of(scene)
                    .filter(|s| self.project.levels().is_leaf(&s.level))
                    .map(|s| s.id.clone())
                else {
                    return;
                };
                let mut order = self.project.structure.clone();
                order.move_section(&sec_id, None, self.project.levels()).map(|()| order)
            }
            (BinderRef::Section(section), into) => {
                let mut order = self.project.structure.clone();
                order.move_section(section, into, self.project.levels()).map(|()| order)
            }
            _ => return,
        };
        self.preview_move(moving, proposed, window, cx);
    }
}
