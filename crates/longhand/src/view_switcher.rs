//! View metadata trait (`DocumentView`) and header title helper (`view_title`)
//! shared by Project views (`ManuscriptView`) and standalone views (`StoryView`).

use std::hash::Hash;

use gpui_kit::component::StyledExt as _;
use gpui_kit::*;

use crate::binder::{ManuscriptView, StoryView};
use crate::workspace::{
    OpenCorkboard, OpenFindings, OpenKnowledge, OpenOutline, OpenProgress, OpenReading, OpenThreads, OpenTimeline,
};

/// A view of a document that has several.
pub trait DocumentView: Copy + Default + Eq + Hash + 'static {
    fn all() -> &'static [Self];
    fn key(self) -> &'static str;
    fn label(self) -> &'static str;
    /// The command that opens the document at this view.
    fn open(self) -> Box<dyn Action>;
}

impl DocumentView for StoryView {
    fn all() -> &'static [Self] {
        &Self::ALL
    }

    fn key(self) -> &'static str {
        Self::key(self)
    }

    fn label(self) -> &'static str {
        Self::label(self)
    }

    fn open(self) -> Box<dyn Action> {
        match self {
            Self::Timeline => Box::new(OpenTimeline),
            Self::Knowledge => Box::new(OpenKnowledge),
            Self::Findings => Box::new(OpenFindings),
            Self::Progress => Box::new(OpenProgress),
        }
    }
}

impl DocumentView for ManuscriptView {
    fn all() -> &'static [Self] {
        &Self::ALL
    }

    fn key(self) -> &'static str {
        Self::key(self)
    }

    fn label(self) -> &'static str {
        Self::label(self)
    }

    fn open(self) -> Box<dyn Action> {
        match self {
            Self::Corkboard => Box::new(OpenCorkboard),
            Self::Outline => Box::new(OpenOutline),
            Self::Threads => Box::new(OpenThreads),
            Self::Reading => Box::new(OpenReading),
        }
    }
}

/// The title at the left of a standalone view's header.
pub fn view_title<V: DocumentView>(view: V) -> AnyElement {
    div().flex_none().text_sm().font_semibold().child(view.label()).into_any_element()
}
