//! Back and Forward (`docs/design/ui/back-and-forward.md`): each pane
//! remembers the places the writer was, as a document and the cursor in it.
//!
//! Looking through the binder with the arrow keys opens documents without
//! going to them: a place counts once the keyboard was in it
//! ([`Places::visited`]), so Back goes to where the writer was working, not
//! through everything they looked at.

use gpui_kit::*;

use super::{Doc, Workspace};
use crate::binder::BinderRef;

actions!(
    workspace,
    [
        /// Go back to where you were before: the document, and the cursor in it.
        Back,
        /// Go forward again, after Back.
        Forward,
    ]
);

/// How many places each way are remembered.
const MAX_PLACES: usize = 100;

/// What came of going back or forward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Travel {
    Arrived,
    Nowhere,
    /// The open document couldn't be saved, so the writer is asked first.
    Asked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Place {
    item: BinderRef,
    /// The cursor, in a document with prose.
    cursor: Option<usize>,
}

/// Where the writer has been in a pane, the last place at the end.
#[derive(Debug, Default)]
pub(super) struct Places {
    back: Vec<Place>,
    forward: Vec<Place>,
    /// The writer has been in the document open now.
    visited: bool,
    /// Going back or forward: what is left is put on the other list by that.
    travelling: bool,
}

impl Places {
    /// The writer is in the open document, rather than looking at it from the
    /// binder.
    pub(super) fn visited(&mut self) {
        self.visited = true;
    }

    pub(super) fn is_visited(&self) -> bool {
        self.visited
    }

    /// The writer goes somewhere else from `place`.
    fn leave(&mut self, place: Place) {
        if !self.visited || self.travelling {
            return;
        }
        self.forward.clear();
        push(&mut self.back, place);
    }

    fn list(&mut self, back: bool) -> &mut Vec<Place> {
        if back { &mut self.back } else { &mut self.forward }
    }

    /// Documents that were moved or got another id are elsewhere now.
    pub(super) fn follow(&mut self, moved: impl Fn(&BinderRef) -> Option<BinderRef>) {
        for place in self.back.iter_mut().chain(&mut self.forward) {
            if let Some(new) = moved(&place.item) {
                place.item = new;
            }
        }
    }
}

/// Add a place to a list, unless it is the last one there.
fn push(places: &mut Vec<Place>, place: Place) {
    if places.last() != Some(&place) {
        places.push(place);
        if places.len() > MAX_PLACES {
            places.remove(0);
        }
    }
}

impl Workspace {
    /// Where the writer is in the pane that leads.
    fn place(&self, cx: &App) -> Option<Place> {
        let open = self.pane.open.as_ref()?;
        // The split view's manuscript isn't kept.
        if open.target == BinderRef::Import {
            return None;
        }
        let cursor = open.prose(cx).map(|editor| editor.read(cx).cursor(cx));
        Some(Place { item: open.target.clone(), cursor })
    }

    /// Remember where the writer is: they are about to be taken somewhere
    /// else, in this document or another.
    pub(super) fn leave_place(&mut self, cx: &App) {
        if let Some(place) = self.place(cx) {
            self.pane.places.leave(place);
        }
    }

    /// Another document was opened in this pane: the writer hasn't been in it.
    pub(super) fn arrive(&mut self) {
        if !self.pane.places.travelling {
            self.pane.places.visited = false;
        }
    }

    /// Whether Back (or Forward) has somewhere to go.
    pub(super) fn can_travel(&self, back: bool, cx: &App) -> bool {
        if back && self.can_resume_view() { return true; }
        let here = self.place(cx);
        let places = if back { &self.pane.places.back } else { &self.pane.places.forward };
        places.iter().any(|place| Some(place) != here.as_ref() && self.can_return_to(place))
    }

    /// `place` still exists, and isn't in the other pane.
    fn can_return_to(&self, place: &Place) -> bool {
        self.exists(&place.item) && !self.is_beside(&place.item)
    }

    /// Go to the last place in this pane's list, `back` or forward.
    pub(super) fn travel(&mut self, back: bool, focus: bool, window: &mut Window, cx: &mut Context<Self>) -> Travel {
        let here = self.place(cx);
        let next = loop {
            let Some(place) = self.pane.places.list(back).pop() else { return Travel::Nowhere };
            // Not where the writer is already, or what is gone since.
            if Some(&place) != here.as_ref() && self.can_return_to(&place) {
                break place;
            }
        };
        let leaves = here.as_ref().is_some_and(|here| here.item != next.item);
        let again = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            this.travel(back, focus, window, cx);
        };
        if leaves && !self.may_open(again, window, cx) {
            self.pane.places.list(back).push(next);
            return Travel::Asked;
        }
        if let Some(here) = here.filter(|_| self.pane.places.visited) {
            push(self.pane.places.list(!back), here);
        }
        self.pane.places.travelling = true;
        let activate = focus && !matches!(next.item, BinderRef::Research(_));
        self.open_item(next.item, activate, window, cx);
        if let (Some(cursor), Some(editor)) = (next.cursor, self.prose_editor(cx)) {
            editor.update(cx, |editor, cx| {
                editor.set_cursor(cursor, window, cx);
                editor.flash_arrival(None, cx);
            });
        }
        if focus {
            self.focus_open(window, cx);
        }
        self.pane.places.travelling = false;
        self.pane.places.visited = true;
        Travel::Arrived
    }

    fn on_back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if self.back_to_view(window, cx) { return; }
        if self.travel(true, true, window, cx) == Travel::Nowhere {
            self.report("There is nowhere to go back to.".into(), cx);
        }
    }

    fn on_forward(&mut self, _: &Forward, window: &mut Window, cx: &mut Context<Self>) {
        if self.travel(false, true, window, cx) == Travel::Nowhere {
            self.report("There is nowhere to go forward to.".into(), cx);
        }
    }

    /// The mouse's side buttons. In the manual they go through its own pages
    /// first, as its keys do.
    pub(super) fn on_side_button(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Doc::Manual(view)) = self.pane.open.as_ref().map(|open| &open.doc)
            && view.update(cx, |view, cx| view.travel(back, cx))
        {
            return;
        }
        if back { self.on_back(&Back, window, cx) } else { self.on_forward(&Forward, window, cx) }
    }

    pub(super) fn place_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(Self::on_back)).on_action(cx.listener(Self::on_forward))
    }
}
