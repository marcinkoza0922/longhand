//! Annotations in the prose editor (`docs/design.md` §3, Annotations, "In
//! the app"): comments, suggestions and link overrides on the open scene.
//!
//! The editor owns the scene's live [`SceneAnnotations`]: their ranges
//! follow every edit exactly ([`AnnotationLayer::edited`]), and the
//! workspace saves them with the prose.

use std::ops::Range;

use gpui_kit::component::input::TextDecoration;
use gpui_kit::component::theme::Theme;
use gpui_kit::*;
use longhand_core::annotation::SceneAnnotations;

use super::SceneEditor;
use super::links::Target;

#[derive(Default)]
pub(super) struct AnnotationLayer {
    pub(super) annotations: SceneAnnotations,
}

impl AnnotationLayer {
    /// `range` (before the edit) was replaced by `new_len` bytes.
    pub(super) fn edited(&mut self, range: Range<usize>, new_len: usize) {
        self.annotations.apply_edit(range, new_len);
    }

    /// Backgrounds for comment and suggestion ranges.
    pub(super) fn decorations(&self, _theme: &Theme) -> Vec<TextDecoration> {
        Vec::new()
    }
}

impl SceneEditor {
    /// The annotation a hover card can show at `offset` (see
    /// `links::Target`): a comment or suggestion whose range holds it.
    pub(super) fn annotation_target_at(&self, _offset: usize) -> Option<Target> {
        None
    }

    /// The hover card for an annotation: a comment thread, or a suggestion
    /// with Apply and Reject.
    pub(super) fn render_annotation_card(&self, _id: &str, _: &Window, _: &mut Context<Self>) -> Option<AnyElement> {
        None
    }

    /// Show these annotations; their ranges must refer to the current text.
    pub fn set_annotations(&mut self, annotations: SceneAnnotations, cx: &mut Context<Self>) {
        self.annotations.annotations = annotations;
        self.restyle(cx);
        cx.notify();
    }

    /// The scene's annotations, with ranges into the current text.
    pub fn annotations(&self) -> &SceneAnnotations {
        &self.annotations.annotations
    }
}
