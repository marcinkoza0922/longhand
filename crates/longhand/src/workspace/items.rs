//! Binder creation and role commands. Resolve the parent before opening a
//! picker so a later selection change cannot redirect the writer's action.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::structure::{CollationHint, SectionRole};
use longhand_core::templates::{Kind, NumberStyle};

use super::{
    ChangeRole, MakeFolder, NewDocument, NewManuscriptFolder, NewSection, NewSectionOfLevel, SetHint, ToggleExcluded,
    Workspace,
};
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

mod hint_prompt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NewItem {
    Document,
    Scene,
    Folder(SectionRole),
}

impl NewItem {
    fn role(self) -> SectionRole {
        match self {
            Self::Document => SectionRole::Plain,
            Self::Scene => SectionRole::Scene,
            Self::Folder(role) => role,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Document => "Document",
            Self::Scene => "Scene",
            Self::Folder(SectionRole::Plain) => "Folder",
            Self::Folder(role) => role.name(),
        }
    }

    fn from_id(level: &Slug) -> Self {
        match level.as_str() {
            "document" => Self::Document,
            "scene" => Self::Scene,
            _ => Self::Folder(
                SectionRole::ALL
                    .into_iter()
                    .find(|r| r.field_id(false) == *level)
                    .unwrap_or(SectionRole::Plain),
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = workspace, no_json, no_register)]
pub(super) struct NewSectionOf {
    pub(super) role: SectionRole,
}

impl Workspace {
    pub(super) fn on_new_document(&mut self, _: &NewDocument, window: &mut Window, cx: &mut Context<Self>) {
        self.create_at_focus(true, window, cx);
    }

    pub(super) fn on_new_folder(&mut self, _: &NewManuscriptFolder, window: &mut Window, cx: &mut Context<Self>) {
        self.create_at_focus(false, window, cx);
    }

    fn create_at_focus(&mut self, file: bool, window: &mut Window, cx: &mut Context<Self>) {
        use super::import::{Destination, Scope};
        self.focused_location(Scope::All, window, cx, move |ws, target, window, cx| match target {
            Destination::Files(folder) => ws.new_page_item(&folder, file, window, cx),
            Destination::Manuscript(pos) => {
                let near = pos.beside.map(|(id, _)| id).or(pos.parent);
                let item = if file { NewItem::Document } else { NewItem::Folder(SectionRole::Plain) };
                ws.prompt_item(item, near.as_ref(), None, window, cx);
            }
        });
    }

    pub(super) fn on_new_section(&mut self, _: &NewSection, window: &mut Window, cx: &mut Context<Self>) {
        self.add_in_manuscript(NewItem::Folder(SectionRole::Chapter), window, cx);
    }

    /// Keep a remembered card or scene only if it belongs to the chosen work.
    pub(super) fn add_in_manuscript(&mut self, item: NewItem, window: &mut Window, cx: &mut Context<Self>) {
        let near = self.target_section(cx);
        self.with_destination(window, cx, move |ws, book, window, cx| {
            let near = near
                .filter(|id| book.is_none() || ws.project.manuscript_of(id).map(|s| &s.id) == book.as_ref())
                .or(book);
            ws.add_near(item, near, window, cx);
        });
    }

    pub(super) fn on_new_section_of(&mut self, action: &NewSectionOf, window: &mut Window, cx: &mut Context<Self>) {
        self.add_near(NewItem::Folder(action.role), self.target_section(cx), window, cx);
    }

    pub(super) fn on_new_section_of_level(
        &mut self,
        _: &NewSectionOfLevel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let near = self.target_section(cx);
        let roles = [
            SectionRole::Part,
            SectionRole::Act,
            SectionRole::Book,
            SectionRole::Chapter,
            SectionRole::Manuscript,
        ];
        let items = roles
            .iter()
            .map(|role| {
                PickerItem::new(role.name()).detail(match role {
                    SectionRole::Manuscript => "Independent work with its own export",
                    SectionRole::Chapter => "Chapter with a first scene",
                    SectionRole::Book | SectionRole::Part | SectionRole::Act => "Division within a manuscript",
                    SectionRole::Plain | SectionRole::Scene => "Folder",
                })
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "New section…",
            items,
            move |ix, window, cx| {
                let Some(role) = roles.get(ix).copied() else { return };
                this.update(cx, |ws, cx| {
                    ws.add_near(NewItem::Folder(role), near.clone(), window, cx)
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn new_child_from_reader(&mut self, level: &Slug, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(BinderRef::Section(parent)) = self.pane.target().cloned() {
            let item = NewItem::from_id(level);
            if matches!(item, NewItem::Scene | NewItem::Document)
                && let Some(title) = self.project.structure.section(&parent).map(|s| s.title.clone())
            {
                return self.pick_new_template(
                    Kind::Scene,
                    Some(&parent.clone()),
                    window,
                    cx,
                    move |ws, choice, window, cx| {
                        let pov = ws.project.initial_pov(&parent, choice.as_ref());
                        let result = ws
                            .project
                            .create_document(item.role(), &title, Some(&parent), None, "", |meta| {
                                meta.template = choice;
                                meta.pov = pov;
                            });
                        ws.created_scene(result, window, cx);
                    },
                );
            }
            self.add_item_in(Some(parent), level, window, cx);
        } else {
            self.add_item_in(None, level, window, cx);
        }
    }

    pub(super) fn add_item_in(
        &mut self,
        parent: Option<Slug>,
        level: &Slug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.add_near(NewItem::from_id(level), parent, window, cx);
    }

    fn add_near(&mut self, item: NewItem, near: Option<Slug>, window: &mut Window, cx: &mut Context<Self>) {
        let kind = match item {
            NewItem::Scene => Kind::Scene,
            NewItem::Folder(SectionRole::Chapter) => Kind::Chapter,
            NewItem::Document | NewItem::Folder(_) => return self.prompt_item(item, near.as_ref(), None, window, cx),
        };
        self.pick_new_template(
            kind,
            near.clone().as_ref(),
            window,
            cx,
            move |ws, choice, window, cx| {
                ws.prompt_item(item, near.as_ref(), choice, window, cx);
            },
        );
    }

    /// Insert plain documents and folders directly inside the selected folder
    /// (or beside a selected document). For shortcut commands like New chapter
    /// or New part, step past equal-or-lower hinted containers so Chapter 2
    /// appears beside Chapter 1 rather than inside it.
    fn insertion(&self, near: Option<&Slug>, role: SectionRole) -> (Option<Slug>, Option<usize>) {
        let order = &self.project.structure;
        let levels = self.project.levels();
        let mut parent = near;
        let mut after = None;
        for _ in 0..order.sections.len() {
            let Some(id) = parent else { break };
            let Some(sec) = order.section(id) else { break };
            let fits_shortcut = if role == SectionRole::Plain {
                !sec.is_file(levels)
            } else {
                !sec.is_file(levels) && {
                    let outer = sec
                        .hint
                        .and_then(|h| match h {
                            CollationHint::Volume | CollationHint::Book => Some(SectionRole::Book),
                            CollationHint::Part => Some(SectionRole::Part),
                            CollationHint::Act => Some(SectionRole::Act),
                            CollationHint::Chapter => Some(SectionRole::Chapter),
                            CollationHint::Scene => Some(SectionRole::Scene),
                            CollationHint::Group
                            | CollationHint::Dedication
                            | CollationHint::Foreword
                            | CollationHint::Preface
                            | CollationHint::Introduction
                            | CollationHint::Prologue
                            | CollationHint::Interlude
                            | CollationHint::Plate
                            | CollationHint::Denouement
                            | CollationHint::Epilogue
                            | CollationHint::Afterword
                            | CollationHint::Acknowledgments
                            | CollationHint::Appendix
                            | CollationHint::Glossary => None,
                        })
                        .unwrap_or_else(|| sec.role(levels));
                    outer == SectionRole::Plain || outer.allows(role)
                }
            };
            if fits_shortcut {
                break;
            }
            after = order.section_index(id);
            parent = sec.parent.as_ref();
        }
        let index = after
            .and_then(|i| order.direct_children(parent).iter().position(|ix| *ix == i))
            .map(|p| p + 1);
        (parent.cloned(), index)
    }

    pub(super) fn prompt_item(
        &mut self,
        item: NewItem,
        near: Option<&Slug>,
        choice: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let role = item.role();
        let (parent, index) = self.insertion(near, role);
        if role == SectionRole::Manuscript
            && (parent.is_none() || self.project.manuscripts().next().is_none())
        {
            return self.prompt_top_level(role, window, cx);
        }
        if role != SectionRole::Manuscript
            && let Some(work) = near.and_then(|id| self.project.manuscript_of(id))
            && work.is_file(self.project.levels())
        {
            return self.report(
                format!("Convert “{}” to a folder before adding items to it.", work.title).into(),
                cx,
            );
        }
        let book = parent.as_ref().and_then(|id| self.project.manuscript_of(id));
        let roman = role == SectionRole::Chapter
            && self
                .project
                .template(Kind::Chapter, book.map(|s| &s.id), choice.as_ref())
                .number_style
                == NumberStyle::Roman;
        let file = matches!(item, NewItem::Document | NewItem::Scene);
        let level = role.field_id(file);
        let suggestion = if item == NewItem::Document || item == NewItem::Folder(SectionRole::Plain) {
            String::new()
        } else {
            self.project.suggest_next_title(&level, parent.as_ref(), roman)
        };
        let word = item.name().to_lowercase();
        if matches!(item, NewItem::Document | NewItem::Folder(SectionRole::Plain)) {
            let initial_hint = hint_prompt::smart_hint(self, parent.as_ref(), file);
            let title_label = if file { "Title (optional)" } else { "Title *" };
            let action = if file { "New document" } else { "New folder" };
            let place = parent
                .as_ref()
                .and_then(|id| self.project.structure.section(id))
                .map_or("Manuscript", |s| s.title.as_str());
            let heading = format!("{action} in {place}");
            return self.prompt_with_hint(
                heading,
                title_label,
                suggestion,
                initial_hint,
                "Create",
                move |ws, title, hint, window, cx| {
                    let title = title.trim();
                    if !file && title.is_empty() {
                        return Err("Give the folder a title.".to_owned());
                    }
                    let parent = parent.as_ref();
                    let pov = parent.and_then(|id| ws.project.initial_pov(id, choice.as_ref()));
                    if file {
                        let result = ws.project.new_document(
                            crate::scene_title::stored(title),
                            parent,
                            index,
                            hint,
                            "",
                            |m| {
                                m.template.clone_from(&choice);
                                m.pov = pov;
                            },
                        );
                        ws.created_scene(result, window, cx);
                    } else {
                        let id = ws
                            .project
                            .new_folder(title, parent, index, hint)
                            .map_err(|e| e.to_string())?;
                        ws.structure_changed(cx);
                        ws.reveal_new_folder(id, parent, window, cx);
                    }
                    Ok(())
                },
                window,
                cx,
            );
        }
        self.prompt(
            format!("New {word}"),
            if file { "Title (optional)" } else { "Title *" },
            suggestion,
            "Create",
            move |ws, title, window, cx| {
                let title = title.trim();
                if !file && title.is_empty() {
                    return Err(format!("Give the {word} a title."));
                }
                let parent = parent.as_ref();
                let pov = parent.and_then(|id| ws.project.initial_pov(id, choice.as_ref()));
                let result = match item {
                    NewItem::Document => {
                        ws.project
                            .new_document(crate::scene_title::stored(title), parent, index, None, "", |m| {
                                m.template.clone_from(&choice);
                                m.pov = pov;
                            })
                    }
                    NewItem::Scene => {
                        ws.project
                            .new_document(crate::scene_title::stored(title), parent, index, Some(CollationHint::Scene), "", |m| {
                                m.template.clone_from(&choice);
                                m.pov = pov;
                            })
                    }
                    NewItem::Folder(SectionRole::Chapter) => {
                        ws.project.start_chapter(title, parent, index, choice.clone())
                    }
                    NewItem::Folder(role) => {
                        let hint = CollationHint::from_legacy_role(role);
                        let id = ws
                            .project
                            .new_folder(title, parent, index, hint)
                            .map_err(|e| e.to_string())?;
                        ws.structure_changed(cx);
                        ws.reveal_new_folder(id, parent, window, cx);
                        return Ok(());
                    }
                };
                ws.created_scene(result, window, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn on_toggle_excluded(&mut self, _: &ToggleExcluded, _: &mut Window, cx: &mut Context<Self>) {
        let (Some(item), Some(id)) = (self.target(cx), self.target_section(cx)) else {
            return self.report("Select a folder or document in the manuscript.".into(), cx);
        };
        let Some(section) = self.project.structure.section(&id) else { return };
        let next = !section.excluded;
        let verb = if next { "Excluded" } else { "Included" };
        let Ok(change) = self
            .capture_change(&item, verb, false)
            .map_err(|e| self.report_error(e, cx))
        else {
            return;
        };
        match self.project.set_section_excluded(&id, next) {
            Ok(()) => {
                self.structure_changed(cx);
                self.select_in_binder(&item, cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(super) fn on_set_hint(&mut self, _: &SetHint, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(item), Some(id)) = (self.target(cx), self.target_section(cx)) else {
            return self.report("Select a folder or document in the manuscript.".into(), cx);
        };
        let Some(section) = self.project.structure.section(&id) else { return };
        let current = section.hint;
        let mut choices: Vec<Option<CollationHint>> = std::iter::once(None)
            .chain(CollationHint::ALL.into_iter().map(Some))
            .collect();
        choices.sort_by_key(|h| *h != current);
        let options: Vec<PickerItem> = choices
            .iter()
            .map(|hint| match hint {
                None => {
                    let detail = if current.is_none() {
                        "Current · Auto-detect from folder hierarchy"
                    } else {
                        "Auto-detect from folder hierarchy"
                    };
                    PickerItem::new("Auto (no hint)").detail(detail)
                }
                Some(h) => {
                    let prefix = if *hint == current { "Current · " } else { "" };
                    let detail = format!("{prefix}{} — {}", h.category().label(), h.description());
                    PickerItem::new(h.name()).detail(detail)
                }
            })
            .collect();
        let this = cx.entity().downgrade();
        let title = format!("Collation hint for “{}”", section.title);
        Picker::open(
            title,
            options,
            move |ix, _, cx| {
                let Some(hint) = choices.get(ix).copied() else { return };
                this.update(cx, |ws, cx| {
                    let Ok(change) = ws
                        .capture_change(&item, "Changed collation hint of", false)
                        .map_err(|e| ws.report_error(e, cx))
                    else {
                        return;
                    };
                    match ws.project.set_section_hint(&id, hint) {
                        Ok(()) => {
                            ws.structure_changed(cx);
                            ws.select_in_binder(&item, cx);
                            ws.record_change(change, cx);
                        }
                        Err(e) => ws.report_error(e, cx),
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn on_change_role(&mut self, _: &ChangeRole, window: &mut Window, cx: &mut Context<Self>) {
        self.on_set_hint(&SetHint, window, cx);
    }

    pub(super) fn on_make_folder(&mut self, _: &MakeFolder, _: &mut Window, cx: &mut Context<Self>) {
        let Some(item @ BinderRef::Scene(_)) = self.target(cx) else {
            return self.report("Select a manuscript document to convert.".into(), cx);
        };
        let BinderRef::Scene(id) = &item else { return };
        let Ok(change) = self
            .capture_change(&item, "Converted", false)
            .map_err(|e| self.report_error(e, cx))
        else {
            return;
        };
        match self.project.make_folder(id) {
            Ok(folder) => {
                self.structure_changed(cx);
                self.select_in_binder(&BinderRef::Section(folder), cx);
                self.record_change(change, cx);
            }
            Err(e) => self.report_error(e, cx),
        }
    }
}
