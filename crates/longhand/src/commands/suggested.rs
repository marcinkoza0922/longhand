//! What the palette suggests, with nothing typed, for where the keyboard was
//! (`docs/design/ui/keymaps.md`): a few commands that fit the place.

use gpui_kit::KeyContext;

/// Key contexts, most specific first, and the commands suggested in each.
pub(super) const SUGGESTED: &[(&str, &[&str])] = &[
    ("Binder", &["workspace::NewScene", "workspace::NewEntity", "workspace::NewNote", "workspace::RenameItem", "workspace::MoveTo"]),
    ("Inspector", &["workspace::OpenKnowledge", "workspace::OpenTimeline", "workspace::NewThread", "workspace::FocusEditor"]),
    ("Search", &["workspace::NextSearchResult", "workspace::ReplaceInProject", "workspace::FocusEditor"]),
    (
        "BottomPanel",
        &["workspace::NextReviewItem", "workspace::AcceptProposal", "workspace::RejectProposal", "workspace::RestoreVersion", "workspace::Checkpoint"],
    ),
    (
        "TimelineView",
        &["workspace::NewEvent", "timeline_view::CycleOrder", "timeline_view::CycleLanes", "workspace::NewCalendar"],
    ),
    ("KnowledgeView", &["workspace::NewFact", "knowledge_view::Activate", "knowledge_view::SwitchOrder"]),
    ("ThreadGraph", &["workspace::NewThread", "workspace::NewEvent", "thread_graph::ToggleSpacing", "thread_graph::ZoomFit"]),
    (
        "FindingsView",
        &["workspace::NextFindingPassage", "workspace::ResolveFinding", "workspace::DismissFinding", "findings_view::CycleStatus"],
    ),
    ("Corkboard", &["workspace::NewScene", "manuscript_view::FilterScenes", "manuscript_view::EditSelected", "workspace::OpenOutline", "workspace::MoveTo"]),
    ("Outline", &["workspace::NewScene", "manuscript_view::FilterScenes", "manuscript_view::SortByColumn", "workspace::OpenCorkboard", "workspace::MoveTo"]),
    ("ReadingPage", &["manuscript_view::NextScene", "manuscript_view::PreviousScene", "workspace::OpenCorkboard", "workspace::OpenOutline"]),
    ("RecordSheet", &["workspace::RenameItem", "workspace::OpenTimeline", "workspace::OpenKnowledge", "workspace::OpenThreads"]),
    ("Progress", &["workspace::SetSessionGoal", "progress::FocusGoals", "workspace::ToggleRevisionProgress", "workspace::SetRevisionGoal", "workspace::FocusEditor"]),
    ("Manual", &["picker::Manual", "workspace::KeyboardReference"]),
    ("TypeEditor", &["workspace::NewEntity", "workspace::NewEntityType"]),
    // A note with a template's fields is drawn as an entry is.
    (
        "Note",
        &["workspace::NewNote", "workspace::SetNoteTemplate", "workspace::MoveToCodex", "workspace::MoveNote", "workspace::FindInProject"],
    ),
    (
        "EntitySheet",
        &["workspace::NewEntity", "workspace::MoveToGroup", "workspace::EditEntityType", "workspace::FindInProject"],
    ),
    (
        "SceneEditor",
        &[
            "scene_editor::AddComment",
            "workspace::NewScene",
            "workspace::FindInProject",
            "workspace::CycleEditorView",
            "workspace::ToggleFocusMode",
        ],
    ),
    (
        "Workspace",
        &["workspace::NewScene", "workspace::NewEntity", "picker::Everything", "workspace::OpenTimeline", "workspace::OpenManual"],
    ),
];

/// The commands suggested where the keyboard is, best first.
pub fn suggested(stack: &[KeyContext]) -> &'static [&'static str] {
    let place = SUGGESTED.iter().find(|(place, _)| stack.iter().any(|context| context.contains(place)));
    place.map_or(&[], |(_, names)| names)
}

#[cfg(test)]
mod tests {
    use gpui_kit::KeyContext;

    use super::suggested;

    fn stack(names: &[&str]) -> Vec<KeyContext> {
        let context = |name: &&str| {
            let mut context = KeyContext::default();
            context.add((*name).to_owned());
            context
        };
        names.iter().map(context).collect()
    }

    #[test]
    fn the_most_specific_place_decides() {
        let first = |names: &[&str]| suggested(&stack(names)).first().copied();
        assert_eq!(first(&["Longhand", "Workspace", "SceneEditor", "Input"]), Some("scene_editor::AddComment"));
        let in_an_entry = first(&["Longhand", "Workspace", "EntitySheet", "SceneEditor", "Input"]);
        assert_eq!(in_an_entry, Some("workspace::NewEntity"), "an entry's prose is an editor too");
        assert_eq!(first(&["Longhand", "Workspace"]), Some("workspace::NewScene"));
        assert_eq!(first(&["Longhand"]), None);
    }
}
