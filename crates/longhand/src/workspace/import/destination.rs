//! Capture the focused destination before opening a menu, picker or preview.
//! A gap follows its neighbour even if another item is inserted elsewhere.

use super::*;
use crate::binder::{self, BinderRef};
use crate::picker::{Picker, PickerItem};
use longhand_core::structure::CollationHint;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Position {
    pub parent: Option<Slug>,
    pub beside: Option<(Slug, bool)>,
}

impl Position {
    pub fn end(parent: Option<Slug>) -> Self {
        Self { parent, beside: None }
    }

    pub fn description(&self, ws: &Workspace) -> Option<String> {
        let tree = &ws.project.structure;
        let mut label = if let Some(parent) = &self.parent {
            let section = tree.section(parent)?;
            if section.is_file(ws.project.levels()) {
                return None;
            }
            format!("{} ({})", section.title, parent)
        } else {
            "Manuscript".to_string()
        };
        if let Some((anchor, after)) = &self.beside {
            let section = tree.section(anchor)?;
            if section.parent != self.parent {
                return None;
            }
            let side = if *after { "after" } else { "before" };
            label.push_str(&format!(" · {side} “{}”", section.title));
        }
        if self.parent.as_ref().is_some_and(|id| tree.is_excluded(id)) {
            label.push_str(" · Excluded from draft");
        }
        Some(label)
    }

    pub fn index(&self, ws: &Workspace) -> Option<usize> {
        let (id, after) = self.beside.as_ref()?;
        let tree = &ws.project.structure;
        let target = tree.section_index(id)?;
        tree.direct_children(self.parent.as_ref()).iter().position(|i| *i == target).map(|i| i + usize::from(*after))
    }

    pub fn chapters(&self, ws: &Workspace) -> bool {
        self.beside.is_none()
            && self.parent.as_ref().is_none_or(|id| {
                ws.project.structure.section(id).is_some_and(|s| {
                    s.is_manuscript(ws.project.levels())
                        || s.effective_hint(ws.project.levels()) == Some(CollationHint::Part)
                })
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Destination {
    Manuscript(Position),
    Files(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::workspace) enum Scope {
    All,
    Files,
    Manuscript,
}

impl Workspace {
    pub(in crate::workspace) fn row_destination(&self, row: &str, edge: Option<bool>) -> Option<Destination> {
        for (root, folder) in [(binder::NOTES, "notes"), (binder::RESEARCH, "research")] {
            if root.id() == row {
                return Some(Destination::Files(folder.into()));
            }
        }
        let tree = &self.project.structure;
        let item = BinderRef::of_row(row)?;
        let section = match item {
            BinderRef::Section(id) => tree.section(&id)?,
            BinderRef::Document(id) => tree.section_of(&id)?,
            binder::MANUSCRIPT | BinderRef::Manuscript(_) => return Some(Destination::Manuscript(Position::default())),
            BinderRef::NoteFolder(path) => return Some(Destination::Files(path.to_project())),
            BinderRef::ResearchFolder(path) => return Some(Destination::Files(path)),
            BinderRef::Note(path) => {
                return Some(Destination::Files(
                    path.parent().map_or_else(|| path.section().directory().to_owned(), |folder| folder.to_project()),
                ));
            }
            BinderRef::Research(path) => return Some(Destination::Files(path.rsplit_once('/')?.0.to_owned())),
            BinderRef::Group(_)
            | BinderRef::EntityType(_)
            | BinderRef::Entity(_)
            | BinderRef::View(_)
            | BinderRef::Calendar(_)
            | BinderRef::Event(_)
            | BinderRef::Fact(_)
            | BinderRef::Thread(_)
            | BinderRef::Issue(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import => return None,
        };
        let pos = if edge.is_some() || section.is_file(self.project.levels()) {
            Position { parent: section.parent.clone(), beside: Some((section.id.clone(), edge.unwrap_or(true))) }
        } else {
            Position::end(Some(section.id.clone()))
        };
        Some(Destination::Manuscript(pos))
    }

    pub(in crate::workspace) fn with_location(
        &self,
        scope: Scope,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Destination, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.pick_location(scope, "Choose a destination", window, cx, then);
    }

    pub(super) fn pick_location(
        &self,
        scope: Scope,
        title: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Destination, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let mut options = Vec::new();
        if scope != Scope::Files {
            options.push((PickerItem::new("Manuscript"), Destination::Manuscript(Position::default())));
            for section in &self.project.structure.sections {
                let file = section.is_file(self.project.levels());
                let pos = if file {
                    Position { parent: section.parent.clone(), beside: Some((section.id.clone(), true)) }
                } else {
                    Position::end(Some(section.id.clone()))
                };
                let label = if file { format!("After “{}”", section.title) } else { section.title.clone() };
                options.push((PickerItem::new(label).detail(section.id.to_string()), Destination::Manuscript(pos)));
            }
        }
        if scope != Scope::Manuscript {
            for folder in ["notes".to_owned(), "research".to_owned()]
                .into_iter()
                .chain(self.project.page_folders().map(|p| p.to_project()))
            {
                options.push((PickerItem::new(folder_label(&folder)), Destination::Files(folder)));
            }
        }
        let (items, targets): (Vec<_>, Vec<_>) = options.into_iter().unzip();
        let ws = cx.entity().downgrade();
        Picker::open(
            title,
            items,
            move |ix, window, cx| {
                if let Some(target) = targets.get(ix) {
                    ws.update(cx, |ws, cx| then(ws, target.clone(), window, cx)).ok();
                }
            },
            window,
            cx,
        );
    }

    pub(in crate::workspace) fn focused_location(
        &mut self,
        scope: Scope,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Destination, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let row = if self.context_row.is_some()
            || self.binder_active
            || self.binder.focus_handle(cx).contains_focused(window, cx)
        {
            self.command_row(cx)
        } else {
            self.manuscript()
                .and_then(|doc| doc.selected(cx))
                .as_ref()
                .or_else(|| self.pane.target())
                .map(BinderRef::id)
        };
        if let Some(target) = row.and_then(|row| self.row_destination(&row, None))
            && matches!(
                (&target, scope),
                (_, Scope::All)
                    | (Destination::Files(_), Scope::Files)
                    | (Destination::Manuscript(_), Scope::Manuscript)
            )
        {
            return then(self, target, window, cx);
        }
        self.with_location(scope, window, cx, then);
    }
}
