//! Key contexts in the writer's words, for the key binding editor: "in the
//! editor, normal mode" for `SceneEditor && mode == normal > Input`,
//! "everywhere" for no context. A context Longhand doesn't know is shown as
//! written.

use gpui_kit::KeyBindingContextPredicate as P;

/// Places, most specific first: the identifiers a context must have, and
/// what to call it.
pub const PLACES: &[(&[&str], &str)] = &[
    (&["EntitySheet", "SceneEditor"], "in an entry's prose"),
    (&["SceneEditor"], "in the editor"),
    (&["EntitySheetFields"], "in an entry's fields"),
    (&["EntitySheetView"], "in an entry's view mode"),
    (&["EntitySheet"], "in an entry"),
    (&["Binder", "Input"], "in the binder's filter"),
    (&["Binder"], "in the binder"),
    (&["InspectorValue"], "in the inspector's goal and time fields"),
    (&["Inspector", "Input"], "in the inspector's fields"),
    (&["Inspector"], "in the inspector"),
    (&["ReferenceReader"], "in a reference document"),
    (&["SearchResults"], "in Find in Project's results"),
    (&["SearchQuery"], "in Find in Project's search field"),
    (&["SearchReplace"], "in Find in Project's replace field"),
    (&["Search", "Input"], "in Find in Project's fields"),
    (&["Search"], "in Find in Project"),
    (&["BottomPanel"], "in the bottom panel"),
    (&["Picker"], "in a picker"),
    (&["TimelineView"], "in the timeline"),
    (&["KnowledgeView"], "in the knowledge matrix"),
    (&["ThreadGraph"], "in the thread graph"),
    (&["IssuesView"], "in Issues"),
    (&["Corkboard"], "in the corkboard"),
    (&["Outline"], "in the outline"),
    (&["ReadingPage"], "in Continuous draft"),
    (&["SceneField"], "in a synopsis on the corkboard, or a cell of the outline"),
    (&["RecordSheet", "Input"], "in the fields of an event, fact or thread"),
    (&["RecordSheet"], "in an event, fact or thread"),
    (&["CalendarEditor"], "in a calendar"),
    (&["TypeEditor"], "in a type"),
    (&["Welcome", "ManualPage"], "in the manual, on the welcome screen"),
    (&["ManualSearch"], "in the manual's search field"),
    (&["ManualResult"], "in the manual's search results"),
    (&["Manual", "Input"], "in the manual's find field"),
    (&["ManualPage"], "in the manual"),
    (&["Manual"], "in the manual"),
    (&["Progress", "Input"], "in Progress's fields"),
    (&["Progress"], "in Progress"),
    (&["ImportView", "Input"], "in Import's fields"),
    (&["ImportView"], "in Import"),
    (&["KeyBindingFilter"], "in Key bindings' filter"),
    (&["KeyBindingReview"], "while saving recorded keys"),
    (&["KeyBindingRow"], "in Key bindings"),
    (&["KeyBindings"], "in Key bindings"),
    (&["SettingsSearch"], "in Settings' search field"),
    (&["SettingsRow", "Input"], "in a setting's field"),
    (&["SettingsRow"], "in Settings"),
    (&["Settings"], "in Settings"),
    (&["Welcome", "Input"], "on the welcome screen's fields"),
    (&["Welcome"], "on the welcome screen"),
    (&["Input"], "in a text field"),
    (&["Workspace"], "in a project"),
    (&["Longhand"], "everywhere"),
];

/// Where `context` applies, in words.
pub fn describe(context: Option<&str>) -> String {
    let Some(context) = context.map(str::trim).filter(|c| !c.is_empty()) else {
        return "everywhere".into();
    };
    let Ok(predicate) = P::parse(context) else { return context.to_owned() };
    let mut names = Vec::new();
    let mut modes = Vec::new();
    let mut negated = false;
    collect(&predicate, &mut names, &mut modes, &mut negated);
    let known = PLACES.iter().find(|(needs, _)| needs.iter().all(|n| names.contains(n)));
    let Some((needs, place)) = known.filter(|_| !negated) else { return context.to_owned() };
    // Every identifier must be accounted for, or the label would hide what
    // the context means; Input, Tree and the window's own add nothing.
    let unexplained = names.iter().any(|n| !needs.contains(n) && !matches!(*n, "Input" | "Longhand" | "Workspace" | "Tree"));
    if unexplained && !needs.contains(&"SceneEditor") {
        return context.to_owned();
    }
    match modes.as_slice() {
        [] => (*place).to_owned(),
        [mode] => format!("{place}, {mode} mode"),
        [rest @ .., last] => format!("{place}, {} and {last} modes", rest.join(", ")),
    }
}

fn collect<'a>(predicate: &'a P, names: &mut Vec<&'a str>, modes: &mut Vec<&'a str>, negated: &mut bool) {
    match predicate {
        P::Identifier(name) => names.push(name.as_ref()),
        P::Equal(key, value) if key.as_ref() == "mode" => modes.push(value.as_ref()),
        // `count` and other keys narrow it without changing the place.
        P::Equal(..) => {}
        P::NotEqual(..) | P::Not(_) => *negated = true,
        P::Descendant(a, b) | P::And(a, b) | P::Or(a, b) => {
            collect(a, names, modes, negated);
            collect(b, names, modes, negated);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::describe;

    #[test]
    fn contexts_in_words() {
        assert_eq!(describe(None), "everywhere");
        assert_eq!(describe(Some("Workspace")), "in a project");
        assert_eq!(describe(Some("SceneEditor")), "in the editor");
        assert_eq!(describe(Some("SceneEditor && mode == normal > Input")), "in the editor, normal mode");
        assert_eq!(
            describe(Some("SceneEditor && (mode == normal || mode == select || mode == operator) > Input")),
            "in the editor, normal, select and operator modes"
        );
        assert_eq!(
            describe(Some("EntitySheet > SceneEditor && (mode == normal || mode == select) > Input")),
            "in an entry's prose, normal and select modes"
        );
        assert_eq!(describe(Some("Binder > Tree")), "in the binder");
        assert_eq!(describe(Some("Binder > Input")), "in the binder's filter");
        assert_eq!(describe(Some("Welcome > ManualPage")), "in the manual, on the welcome screen");
        assert_eq!(describe(Some("Mystery > Input")), "Mystery > Input", "unknown: as written");
        assert_eq!(describe(Some("Workspace && !Binder")), "Workspace && !Binder", "a negation: as written");
        assert_eq!(describe(Some("Workspace &&")), "Workspace &&", "broken: as written");
    }

    #[test]
    fn every_bundled_context_has_words() {
        use crate::keymap::layers::{HELIX, STANDARD, VIM};
        for source in [STANDARD, HELIX, VIM] {
            for line in source.lines() {
                if let Some(context) = line.strip_prefix("context = \"").and_then(|l| l.strip_suffix('"')) {
                    assert_ne!(describe(Some(context)), context, "{context} has no description");
                }
            }
        }
    }
}
