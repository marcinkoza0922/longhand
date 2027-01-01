//! Document navigation follows the pane and resolves its neighbours again
//! on activation. The same actions drive the desk, header and compact menu.

use gpui_kit::*;
use crate::binder::BinderRef;
use crate::manuscript::{ManuscriptDoc, reading::ReadingView};
use crate::navigation::{Screen, Scroll};
use crate::workspace::{Doc, OpenDoc, Workspace, ScrollToTop, ScrollToBottom, ScrollPageDown, ScrollPageUp, ToggleNavigationControls};
use super::Pane;

mod controls;
pub(in crate::workspace) use controls::Measurements;

#[derive(Clone, Copy)]
enum Action {
    Scroll(Scroll),
    Step(bool),
}

impl OpenDoc {
    fn reading_view(&self) -> Option<&Entity<ReadingView>> {
        if let Doc::Manuscript(ManuscriptDoc::Reading(view)) = &self.doc { Some(view) } else { None }
    }

    fn screen(&self, cx: &App) -> Option<Screen> {
        if let Some(sheet) = self.sheet() {
            return Some(sheet.read(cx).screen(cx));
        }
        if let Some(view) = self.reading_view() {
            return Some(view.read(cx).screen(cx));
        }
        self.prose(cx).map(|body| body.read(cx).screen(cx))
    }

    fn scroll(&self, action: Scroll, window: &mut Window, cx: &mut App) {
        if let Some(sheet) = self.sheet() {
            sheet.update(cx, |sheet, cx| sheet.scroll_screen(action, cx));
        } else if let Some(view) = self.reading_view() {
            view.update(cx, |view, cx| view.scroll_screen(action, window, cx));
        } else if let Some(body) = self.prose(cx) {
            body.update(cx, |body, cx| body.scroll_screen(action, cx));
        }
    }
}

fn choose<'a, T>(pair: (Option<&'a T>, Option<&'a T>), forward: bool) -> Option<&'a T> {
    if forward { pair.1 } else { pair.0 }
}

impl Workspace {
    pub(in crate::workspace) fn navigation_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|ws, _: &ToggleNavigationControls, window, cx| {
            ws.toolbars.hide_navigation = !ws.toolbars.hide_navigation;
            ws.persist_ui_state(cx);
            window.refresh();
        }))
        .on_action(cx.listener(|ws, _: &ScrollToTop, window, cx| ws.scroll_document(Scroll::Top, window, cx)))
        .on_action(cx.listener(|ws, _: &ScrollPageUp, window, cx| ws.scroll_document(Scroll::Up, window, cx)))
        .on_action(cx.listener(|ws, _: &ScrollPageDown, window, cx| ws.scroll_document(Scroll::Down, window, cx)))
        .on_action(cx.listener(|ws, _: &ScrollToBottom, window, cx| ws.scroll_document(Scroll::Bottom, window, cx)))
    }

    pub(in crate::workspace) fn can_scroll(&self, cx: &App) -> bool {
        self.pane.open.as_ref().and_then(|open| open.screen(cx)).is_some()
    }

    fn scroll_document(&self, action: Scroll, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.pane.open {
            open.scroll(action, window, cx);
            cx.notify();
        }
    }

    fn neighbour(&self, pane: &Pane, forward: bool, cx: &App) -> Option<BinderRef> {
        let open = pane.open.as_ref()?;
        if let Some(view) = open.reading_view() {
            return view.read(cx).neighbour(forward).cloned().map(BinderRef::Document);
        }
        match &open.target {
            BinderRef::Document(id) => {
                let pair = if pane.reading.is_some() { self.adjacent(pane)? } else { self.project.document_neighbours(id) };
                choose(pair, forward).cloned().map(BinderRef::Document)
            }
            BinderRef::Note(path) => choose(self.project.note_neighbours(path), forward).cloned().map(BinderRef::Note),
            BinderRef::Entity(id) => choose(self.project.entity_neighbours(id), forward).cloned().map(BinderRef::Entity),
            BinderRef::Section(_) | BinderRef::Manuscript(_) | BinderRef::View(_) | BinderRef::EntityType(_)
            | BinderRef::Group(_) | BinderRef::NoteFolder(_) | BinderRef::Research(_) | BinderRef::ResearchFolder(_)
            | BinderRef::Calendar(_) | BinderRef::Event(_) | BinderRef::Fact(_) | BinderRef::Thread(_)
            | BinderRef::Issue(_) | BinderRef::Manual | BinderRef::Settings | BinderRef::History | BinderRef::Import => None,
        }
    }

    fn navigate(&mut self, id: EntityId, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.lead_from(id, window, cx);
        let Some(open) = &self.pane.open else { return };
        if open.doc.entity_id() != id {
            return;
        }
        match action {
            Action::Scroll(scroll) => self.scroll_document(scroll, window, cx),
            Action::Step(forward) => {
                if let Some(view) = open.reading_view() {
                    view.update(cx, |view, cx| {
                        view.jump(forward, cx);
                        view.focus_handle(cx).focus(window, cx);
                    });
                } else if let Some(target) = self.neighbour(&self.pane, forward, cx) {
                    self.open_beginning(target, window, cx);
                }
            }
        }
    }
}
