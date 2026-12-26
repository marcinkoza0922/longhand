//! Requests from the Highlights list.

use longhand_core::Slug;

#[derive(Debug, Clone, PartialEq)]
pub enum BottomPanelEvent {
    JumpHighlight(Slug, String),
    EditHighlight(Slug, String, Option<longhand_core::annotation::HighlightColor>),
}
