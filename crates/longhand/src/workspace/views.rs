//! What the workspace keeps of a document with several views, Story or the
//! Manuscript: the dropdown in each view's header, the views as the writer
//! left them, and the one shown last.
//!
//! Each view is a document of its own here. One that another document
//! replaces is kept as it was, so its selection, scroll and modes are still
//! there when the writer comes back; its modes are also in the UI state, for
//! the next time the app starts.

use std::collections::HashMap;

use gpui_kit::*;

use super::{OpenDoc, Workspace};
use crate::binder::BinderRef;
use crate::view_switcher::{DocumentView, SwitcherEvent, ViewSwitcher};

pub(super) struct Views<V: DocumentView> {
    /// One each, since two views can be side by side.
    switchers: HashMap<V, Entity<ViewSwitcher<V>>>,
    kept: HashMap<V, OpenDoc>,
    /// The view that the document's row in the binder opens.
    pub(super) last: V,
}

impl<V: DocumentView> Views<V> {
    /// `last` is the key of the view shown last, from the UI state.
    pub(super) fn new(last: Option<&str>) -> Self {
        let last = V::all().iter().copied().find(|view| Some(view.key()) == last).unwrap_or_default();
        Self { switchers: HashMap::new(), kept: HashMap::new(), last }
    }

    /// The dropdown in `view`'s header, once the view was opened.
    pub(super) fn switcher(&self, view: V) -> Option<&Entity<ViewSwitcher<V>>> {
        self.switchers.get(&view)
    }

    /// Show a count beside a view, in every dropdown.
    pub(super) fn set_count(&self, count: Option<&(V, SharedString)>, cx: &mut App) {
        for switcher in V::all().iter().filter_map(|view| self.switcher(*view)) {
            switcher.update(cx, |switcher, cx| switcher.set_count(count.cloned(), cx));
        }
    }

    /// Keep a view that another document replaced.
    pub(super) fn keep(&mut self, view: V, open: OpenDoc) {
        self.kept.insert(view, open);
    }

    /// The view as the writer left it, if it was open before.
    pub(super) fn take(&mut self, view: V) -> Option<OpenDoc> {
        self.kept.remove(&view)
    }

    pub(super) fn add_switcher(&mut self, view: V, switcher: Entity<ViewSwitcher<V>>) {
        self.switchers.insert(view, switcher);
    }
}

impl Workspace {
    /// The dropdown for the header of `view`, which is the document `target`.
    /// `open` shows the view picked from it.
    pub(super) fn new_switcher<V: DocumentView>(
        &mut self,
        view: V,
        target: BinderRef,
        open: fn(&mut Self, V, &mut Window, &mut Context<Self>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<ViewSwitcher<V>>, Subscription) {
        let switcher = cx.new(|cx| ViewSwitcher::new(view, window, cx));
        let subscription = cx.subscribe_in(&switcher, window, move |this, _, event, window, cx| {
            // Its menu can be over the other pane.
            this.show_open(&target, window, cx);
            match event {
                SwitcherEvent::Picked(picked) => open(this, *picked, window, cx),
                SwitcherEvent::Dismissed => this.focus_open(window, cx),
            }
        });
        (switcher, subscription)
    }
}
