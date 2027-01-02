//! Carry a visible suggestion underline across a saved review decision.

use gpui_kit::*;
use longhand_core::annotation::DocumentAnnotations;
use longhand_core::Slug;
use longhand_core::review::ReviewKey;

use super::Workspace;
use crate::editor::{ProseEditor, annotations::SuggestionUnderline};

pub(super) struct SceneRejection {
    scene: Slug,
    base: DocumentAnnotations,
    editors: Vec<(Entity<ProseEditor>, Option<SuggestionUnderline>)>,
}

impl Workspace {
    pub(super) fn scene_underlines(
        &self, scene: &Slug, suggestion: &str, accept: bool, cx: &App,
    ) -> Vec<(Entity<ProseEditor>, Option<SuggestionUnderline>)> {
        let shown = if self.shows_both() { 2 } else { 1 };
        self.panes().take(shown).filter_map(|pane| pane.open.as_ref()?.editor_for_document(scene, cx))
            .filter_map(|editor| {
                // Codex fields and previews do not expose scene annotations.
                editor.read(cx).annotations().get(suggestion)?;
                let mark = editor.read(cx).suggestion_underline(suggestion, accept, cx);
                Some((editor, mark))
            })
            .collect()
    }

    pub(super) fn prepare_scene_rejection(&self, key: &ReviewKey, cx: &App) -> Option<SceneRejection> {
        let ReviewKey::Scene(scene, id) = key else { return None };
        let editors = self.scene_underlines(scene, id, false, cx);
        (!editors.is_empty()).then(|| SceneRejection { scene: scene.clone(), base: self.project.annotations(scene), editors })
    }

    pub(super) fn show_scene_rejection(&self, rejection: SceneRejection, cx: &mut App) {
        let SceneRejection { scene, base, editors } = rejection;
        let Some(prose) = self.project.document(&scene).map(|document| document.prose()) else { return };
        let notes = self.project.annotations(&scene);
        for (editor, underline) in editors {
            editor.update(cx, |editor, cx| {
                // A preview or a buffer that no longer matches the saved scene
                // must not use ranges from the just-written annotations.
                if editor.text_str() == prose {
                    editor.merge_annotations(&base, &notes, prose, cx);
                    editor.dissolve_suggestion(underline, cx);
                }
            });
        }
    }
}
