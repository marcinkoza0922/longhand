//! Resolve the selected manuscript once, before a picker or preview changes
//! the selection. Creation and import share the same destination rules.

use gpui_kit::*;
use longhand_core::{Slug, manifest::Goals};

use super::Workspace;
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

impl Workspace {
    pub(super) fn open_book(&self) -> Option<&Slug> {
        let target = self.pane.target()?;
        if let BinderRef::Scene(id) = target {
            return self.project.scene_manuscript(id).map(|s| &s.id);
        }
        let BinderRef::Section(id) = target else { return None };
        self.project.manuscript_of(id).map(|s| &s.id)
    }

    pub(super) fn active_goals(&self) -> Goals {
        self.project.book_goals(self.open_book())
    }

    pub(super) fn active_book(&self, cx: &App) -> Option<Slug> {
        self.target_section(cx)
            .and_then(|id| self.project.manuscript_of(&id).map(|s| s.id.clone()))
            .or_else(|| self.open_book().cloned())
    }

    pub(super) fn with_destination(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Option<Slug>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.project.levels().manuscript().is_none() {
            return then(self, None, window, cx);
        }
        if let Some(book) = self.active_book(cx) {
            return then(self, Some(book), window, cx);
        }
        let (ids, items): (Vec<_>, Vec<_>) = self
            .project
            .manuscripts()
            .map(|s| (s.id.clone(), PickerItem::new(s.title.clone()).detail(s.id.to_string())))
            .unzip();
        match ids.as_slice() {
            [] => return self.report("Add a manuscript to Project first.".into(), cx),
            [only] => return then(self, Some(only.clone()), window, cx),
            _ => {}
        }
        let this = cx.entity().downgrade();
        Picker::open(
            "Choose a manuscript",
            items,
            move |index, window, cx| {
                let Some(id) = ids.get(index) else { return };
                this.update(cx, |ws, cx| {
                    if ws.project.manuscript(id).is_some() {
                        then(ws, Some(id.clone()), window, cx);
                    } else {
                        ws.report("That manuscript no longer exists.".into(), cx);
                    }
                })
                .ok(); // closed with its window
            },
            window,
            cx,
        );
    }
}
