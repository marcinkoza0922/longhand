//! Tests of a preset's bindings as the key binding editor shows them.

use gpui::TestAppContext;

use super::{Change, Conflict, Owned, State, Table};
use crate::config::Preset;
use crate::keymap::layers::Origin;

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
}

fn table(preset: Preset, mine: &str, cx: &mut TestAppContext) -> Table {
    cx.update(|cx| Table::build(preset, "space", Some(("keymap.toml", mine)), cx))
}

/// `(keys, origin, state)` of each of a command's bindings.
fn shown(table: &Table, command: &str) -> Vec<(String, Origin, State)> {
    table.bindings_of(command).into_iter().map(|s| (s.keys, s.origin, s.state)).collect()
}

#[gpui::test]
fn a_presets_bindings_with_their_origin(cx: &mut TestAppContext) {
    init(cx);
    let standard = table(Preset::Standard, "", cx);
    assert_eq!(shown(&standard, "workspace::Save"), [("Ctrl+S".into(), Origin::Preset(Preset::Standard), State::Active)]);
    assert!(!standard.is_changed("workspace::Save"));
    let helix = table(Preset::Helix, "", cx);
    let scenes = shown(&helix, "picker::Scenes");
    assert!(scenes.contains(&("Space f".into(), Origin::Preset(Preset::Helix), State::Active)), "{scenes:?}");
    assert_eq!(helix.usual_context("workspace::Save").as_deref(), Some("Workspace"));
    assert_eq!(helix.usual_context("scene_editor::ToggleBold").as_deref().map(|c| c.contains("SceneEditor")), Some(true));
    assert_eq!(helix.usual_context("longhand::About"), None, "everywhere");
    assert!(standard.commands_for_keys(&["ctrl-s".into()]).contains(&"workspace::Save".to_owned()));
    let chord = standard.commands_for_keys(&["ctrl-alt-v".into()]);
    assert!(chord.contains(&"workspace::OpenTimeline".to_owned()), "a prefix finds the sequences it starts: {chord:?}");
    assert!(standard.contexts().first().is_some_and(Option::is_none), "everywhere first");
}

#[gpui::test]
fn the_writers_changes_and_resetting_them(cx: &mut TestAppContext) {
    init(cx);
    let mine = r#"
[[section]]
context = "Workspace"
preset = "standard"

[section.bindings]
"ctrl-s" = false
"f9" = "workspace::Save"
"ctrl-alt-s" = "workspace::Export"
"#;
    let standard = table(Preset::Standard, mine, cx);
    let save = shown(&standard, "workspace::Save");
    assert_eq!(save.len(), 2, "{save:?}");
    assert_eq!(save.first().map(|s| &s.2), Some(&State::Removed));
    assert_eq!(save.get(1).map(|s| (s.0.as_str(), s.1)), Some(("F9", Origin::Mine(Some(Preset::Standard)))));
    assert!(standard.is_changed("workspace::Save"));
    let checkpoint = shown(&standard, "workspace::Checkpoint");
    assert_eq!(checkpoint.first().map(|s| &s.2), Some(&State::Taken("workspace::Export".into())));
    // A change to Standard reaches Helix, which doesn't bind Ctrl+S itself.
    let helix = table(Preset::Helix, mine, cx);
    assert!(helix.is_changed("workspace::Save"));
    let mut text = mine.to_owned();
    for change in standard.reset("workspace::Save") {
        text = change.apply(&text, "space").unwrap();
    }
    assert_eq!(text.trim(), mine.trim().replace("\"ctrl-s\" = false\n\"f9\" = \"workspace::Save\"\n", ""));
    let reset = table(Preset::Standard, &text, cx);
    assert!(!reset.is_changed("workspace::Save"));
    assert_eq!(
        standard.reset("workspace::Checkpoint"),
        [Change::Remove { scope: Some(Preset::Standard), context: Some("Workspace".into()), keys: "ctrl-alt-s".into() }],
        "the key it lost comes back"
    );
}

#[gpui::test]
fn removing_and_adding(cx: &mut TestAppContext) {
    init(cx);
    let vim = table(Preset::Vim, "", cx);
    let save = vim.bindings_of("workspace::Save");
    let entry = save.first().map(|s| s.entry).unwrap();
    assert_eq!(
        vim.remove(entry),
        Some(Change::Set {
            scope: Some(Preset::Vim),
            context: Some("Workspace".into()),
            keys: "ctrl-s".into(),
            binding: Owned::Unbind
        }),
        "a preset's binding is unbound, for the preset edited"
    );
    let text = vim.add("workspace::Save", "g w", Some("Workspace")).apply("", "space").unwrap();
    let vim = table(Preset::Vim, &text, cx);
    let mine = vim.bindings_of("workspace::Save").into_iter().find(|s| s.origin.is_mine()).unwrap();
    assert_eq!(mine.keys, "g w");
    let text = vim.remove(mine.entry).unwrap().apply(&text, "space").unwrap();
    assert_eq!(text, "", "the writer's own is deleted");
    let standard = table(Preset::Standard, "", cx);
    assert!(!standard.is_changed("workspace::Save"), "a Vim section isn't in Standard");
}

#[gpui::test]
fn conflicts_name_the_command_that_loses_its_keys(cx: &mut TestAppContext) {
    init(cx);
    let standard = table(Preset::Standard, "", cx);
    let conflicts = cx.update(|cx| standard.conflicts("workspace::Save", "ctrl-n", Some("Workspace"), None, cx));
    assert!(
        conflicts.iter().any(|c| matches!(c, Conflict::Takes { command, .. } if command == "workspace::NewDocument")),
        "{conflicts:?}"
    );
    // A binding with no context counts as the deepest (GPUI's rule), so
    // everywhere takes the key from every context.
    let conflicts = cx.update(|cx| standard.conflicts("workspace::Save", "ctrl-n", None, None, cx));
    assert!(
        conflicts.iter().any(|c| matches!(c, Conflict::Takes { command, .. } if command == "workspace::NewDocument")),
        "{conflicts:?}"
    );
    // The editor's Ctrl+B is deeper than the project.
    let conflicts = cx.update(|cx| standard.conflicts("workspace::Save", "ctrl-b", Some("Workspace"), None, cx));
    assert_eq!(
        conflicts,
        [Conflict::HiddenBy { command: "scene_editor::ToggleBold".into(), place: "in the editor".into() }]
    );
    let free = cx.update(|cx| standard.conflicts("workspace::Save", "ctrl-alt-shift-f12", Some("Workspace"), None, cx));
    assert_eq!(free, []);
    // Its own keys, edited in place, conflict with nothing.
    let save = standard.bindings_of("workspace::Save").first().map(|s| s.entry);
    let same = cx.update(|cx| standard.conflicts("workspace::Save", "ctrl-s", Some("Workspace"), save, cx));
    assert_eq!(same, []);
    let helix = table(Preset::Helix, "", cx);
    let conflicts = cx.update(|cx| {
        helix.conflicts("workspace::Save", "w", Some("SceneEditor && mode == normal > Input"), None, cx)
    });
    let Some(Conflict::Takes { command, place }) = conflicts.first() else { panic!("{conflicts:?}") };
    assert_eq!(command, "modal::NextWordStart");
    assert_eq!(place, "in the editor, normal mode");
}
