//! What the workspace keeps of views as the writer left them, and the one shown
//! last.
//!
//! Each view is a document of its own here. One that another document replaces
//! is kept as it was, so its selection, scroll and modes are still there when
//! the writer comes back; its modes are also in the UI state, for the next time
//! the app starts.

use std::collections::HashMap;

use super::OpenDoc;
use crate::view_switcher::DocumentView;

pub(super) struct Views<V: DocumentView> {
    kept: HashMap<V, OpenDoc>,
    /// The view shown last.
    pub(super) last: V,
}

impl<V: DocumentView> Views<V> {
    /// `last` is the key of the view shown last, from the UI state.
    pub(super) fn new(last: Option<&str>) -> Self {
        let last = V::all().iter().copied().find(|view| Some(view.key()) == last).unwrap_or_default();
        Self { kept: HashMap::new(), last }
    }

    /// Keep a view that another document replaced.
    pub(super) fn keep(&mut self, view: V, open: OpenDoc) {
        self.kept.insert(view, open);
    }

    /// The view as the writer left it, if it was open before.
    pub(super) fn take(&mut self, view: V) -> Option<OpenDoc> {
        self.kept.remove(&view)
    }
}
