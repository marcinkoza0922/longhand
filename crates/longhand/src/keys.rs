//! A command's key in the active keymap, as the writer reads it: for the
//! manual's `{namespace::Command}` placeholders, tooltips and pickers
//! (`docs/design/ui/help.md`).
//!
//! The manual and a tooltip aren't where the command runs, so the binding
//! can't come from the focused element's context. Instead it is looked up in
//! a few typical places, in order: the prose editor (in normal mode, in the
//! Helix and Vim presets), an entity sheet's prose, the workspace, then each
//! panel and view, then the manual on the welcome screen. None needs a
//! project open, so the welcome screen's manual shows the same keys. The
//! first place where the command has a key gives it, and there the key bound
//! last wins, as it would when pressed: the writer's keymap over the preset,
//! the preset over Standard.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{Action, AnyView, App, Global, KeyBinding, KeyContext, Modifiers, SharedString, Window};

use crate::config::{Config, Preset};

type KeyLabelEntries = Vec<(Box<dyn Action>, Option<SharedString>)>;

/// Cached formatted key labels per action for the active keymap; cleared on
/// every [`crate::keymap::reload`].
#[derive(Default)]
struct KeyLabelCache(RefCell<HashMap<&'static str, KeyLabelEntries>>);

impl Global for KeyLabelCache {}

/// Drop cached key labels after keymap changes.
pub(crate) fn clear_cache(cx: &mut App) {
    cx.set_global(KeyLabelCache::default());
}

fn places_cached(modal: bool) -> &'static [Vec<KeyContext>] {
    static STANDARD: OnceLock<Vec<Vec<KeyContext>>> = OnceLock::new();
    static MODAL: OnceLock<Vec<Vec<KeyContext>>> = OnceLock::new();
    if modal {
        MODAL.get_or_init(|| places(true))
    } else {
        STANDARD.get_or_init(|| places(false))
    }
}

/// The key contexts the places are made of, outermost first. `Input` is the
/// text field inside the prose editor, sheets and the find field.
pub(crate) fn places(modal: bool) -> Vec<Vec<KeyContext>> {
    let context = |name: &str| {
        let mut context = KeyContext::default();
        context.add(name.to_owned());
        context
    };
    let editor = || {
        let mut editor = context("SceneEditor");
        if modal {
            editor.set("mode", "normal");
        }
        editor
    };
    let base = || vec![context("Longhand"), context("Workspace")];
    let within = |names: &[&str]| {
        let mut stack = base();
        stack.extend(names.iter().map(|n| context(n)));
        stack
    };
    let mut places = Vec::new();
    let mut prose = base();
    prose.extend([editor(), context("Input")]);
    places.push(prose);
    let mut sheet_prose = within(&["EntitySheet"]);
    sheet_prose.extend([editor(), context("Input")]);
    places.push(sheet_prose);
    places.push(base());
    for names in [
        &["Binder", "Tree"][..],
        &["Binder", "Input"],
        &["Picker", "Input"],
        &["Inspector"],
        &["BottomPanel"],
        &["Search", "SearchResults"],
        &["TimelineView"],
        &["KnowledgeView"],
        &["ThreadGraph"],
        &["IssuesView"],
        &["Corkboard"],
        &["Outline"],
        &["ReadingPage"],
        &["RecordSheet"],
        &["CalendarEditor"],
        &["TypeEditor"],
        &["EntitySheet", "EntitySheetView"],
        &["EntitySheet", "EntitySheetFields", "Input"],
        &["Manual", "ManualPage"],
        &["Manual", "Input"],
        &["Progress"],
        &["ImportView"],
    ] {
        places.push(within(names));
    }
    // The manual on the welcome screen, for the key that leaves it.
    places.push(vec![context("Longhand"), context("Welcome"), context("Manual"), context("ManualPage")]);
    places.push(vec![context("Longhand")]);
    places
}

/// The binding that runs `action` in the first place that has one.
pub fn binding(action: &dyn Action, cx: &App) -> Option<KeyBinding> {
    let modal = cx.try_global::<Config>().is_some_and(|c| c.keymap.preset != Preset::Standard);
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    // Skip scanning 27 context stacks when the action isn't bound anywhere.
    let candidates: Vec<&KeyBinding> = keymap.bindings_for_action(action).rev().collect();
    if candidates.is_empty() {
        return None;
    }
    places_cached(modal).iter().find_map(|stack| {
        candidates
            .iter()
            .find(|binding| {
                // It must be the binding those keys run there, not one a
                // deeper or later binding of the same keys hides.
                let (found, _) = keymap.bindings_for_input(binding.keystrokes(), stack);
                found.first().is_some_and(|f| f.action().partial_eq(binding.action()))
            })
            .copied()
            .cloned()
    })
}

/// The keys for `action`, formatted (`Ctrl+Shift+P`, `Space f`), cached per
/// active keymap.
pub fn keys_shared(action: &dyn Action, cx: &App) -> Option<SharedString> {
    if let Some(cache) = cx.try_global::<KeyLabelCache>() {
        if let Some(bucket) = cache.0.borrow().get(action.name())
            && let Some((_, cached)) = bucket.iter().find(|(a, _)| a.partial_eq(action))
        {
            return cached.clone();
        }
        let computed = binding(action, cx).map(|b| SharedString::from(format_binding(&b)));
        cache
            .0
            .borrow_mut()
            .entry(action.name())
            .or_default()
            .push((action.boxed_clone(), computed.clone()));
        return computed;
    }
    binding(action, cx).map(|b| SharedString::from(format_binding(&b)))
}

/// The keys for `action`, formatted (`Ctrl+Shift+P`, `Space f`).
pub fn keys(action: &dyn Action, cx: &App) -> Option<String> {
    keys_shared(action, cx).map(|s| s.to_string())
}

/// The keys for the command named `name` (`workspace::Save`). `None` if it
/// isn't bound, or isn't a command.
pub fn keys_for_name(name: &str, cx: &App) -> Option<String> {
    let action = cx.build_action(name, None).ok()?;
    keys(action.as_ref(), cx)
}

/// A control's tooltip: what it does, and the key that does it in the active
/// keymap. Built when the control is drawn, so it follows keymap changes.
pub fn tooltip(label: &str, action: &dyn Action, cx: &App) -> SharedString {
    match keys_shared(action, cx) {
        Some(keys) => format!("{label} ({keys})").into(),
        None => label.to_owned().into(),
    }
}

/// A tooltip for an element that isn't a GPUI Kit button, which takes text:
/// `.tooltip(keys::tip(keys::tooltip("Story order", &SwitchOrder, cx)))`.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

/// A binding's keystrokes as the writer types them: `Ctrl+Alt+V T`,
/// `Space v t`, `g g`, `] r`, `Shift+F1`.
pub fn format_binding(binding: &KeyBinding) -> String {
    let strokes: Vec<(Modifiers, &str)> = binding.keystrokes().iter().map(|k| (*k.modifiers(), k.key())).collect();
    format_strokes(&strokes)
}

/// Keystrokes as written in a keymap file (`ctrl-alt-v t`, `G`), formatted.
/// A keystroke that can't be read is shown as written.
pub fn format_written(keys: &str) -> String {
    let parsed: Vec<Result<gpui_kit::Keystroke, &str>> = keys
        .split_whitespace()
        .map(|k| gpui_kit::Keystroke::parse_with_os(k, gpui_kit::OperatingSystem::Linux).map_err(|_| k))
        .collect();
    if let Some(bad) = parsed.iter().find_map(|k| k.as_ref().err()) {
        return (*bad).to_owned();
    }
    let parsed: Vec<gpui_kit::Keystroke> = parsed.into_iter().filter_map(Result::ok).collect();
    let strokes: Vec<(Modifiers, &str)> = parsed.iter().map(|k| (k.modifiers, k.key.as_str())).collect();
    format_strokes(&strokes)
}

pub(crate) fn format_strokes(strokes: &[(Modifiers, &str)]) -> String {
    // After a chord (Ctrl+Alt+V), the keys that follow read as keys
    // ("then T"); in a modal sequence (`space v t`) they are typed letters.
    let chorded = strokes.first().is_some_and(|(m, _)| m.control || m.alt || m.platform);
    strokes.iter().map(|(m, key)| format_stroke(*m, key, chorded)).collect::<Vec<_>>().join(" ")
}

pub(crate) fn format_stroke(modifiers: Modifiers, key: &str, chorded: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    if modifiers.control {
        parts.push("Ctrl".into());
    }
    if modifiers.alt {
        parts.push("Alt".into());
    }
    if modifiers.platform {
        parts.push("Super".into());
    }
    let letter = key.chars().count() == 1;
    let held = modifiers.control || modifiers.alt || modifiers.platform;
    let name = match key {
        "space" => "Space".to_owned(),
        "enter" => "Enter".into(),
        "escape" => "Escape".into(),
        "tab" => "Tab".into(),
        "backspace" => "Backspace".into(),
        "delete" => "Delete".into(),
        "insert" => "Insert".into(),
        "up" => "Up".into(),
        "down" => "Down".into(),
        "left" => "Left".into(),
        "right" => "Right".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        _ if letter && (held || chorded) => key.to_uppercase(),
        // Shift and a letter is the capital, as typed in a modal keymap.
        _ if letter && modifiers.shift && key.chars().all(char::is_alphabetic) => {
            return parts.into_iter().chain([key.to_uppercase()]).collect::<Vec<_>>().join("+");
        }
        _ if letter => key.to_owned(),
        // F1, F12.
        _ if key.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok()) => key.to_uppercase(),
        _ => {
            let mut chars = key.chars();
            chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
        }
    };
    if modifiers.shift {
        parts.push("Shift".into());
    }
    parts.push(name);
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::{format_written as format_typed, keys_for_name};
    use crate::config::{Config, Preset};

    #[test]
    fn keys_read_as_typed() {
        assert_eq!(format_typed("ctrl-shift-p"), "Ctrl+Shift+P");
        assert_eq!(format_typed("ctrl-alt-v t"), "Ctrl+Alt+V T");
        assert_eq!(format_typed("space v t"), "Space v t");
        assert_eq!(format_typed("g g"), "g g");
        assert_eq!(format_typed("] r"), "] r");
        assert_eq!(format_typed("G"), "G");
        assert_eq!(format_typed("shift-g"), "G");
        assert_eq!(format_typed("shift-f1"), "Shift+F1");
        assert_eq!(format_typed("f7"), "F7");
        assert_eq!(format_typed("alt-up"), "Alt+Up");
        assert_eq!(format_typed("ctrl-alt-shift-m"), "Ctrl+Alt+Shift+M");
        assert_eq!(format_typed("ctrl-."), "Ctrl+.");
        assert_eq!(format_typed("escape"), "Escape");
        assert_eq!(format_typed("pagedown"), "Page Down");
        assert_eq!(format_typed("space c D"), "Space c D");
    }

    fn init(preset: Preset, cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            let mut config = Config::default();
            config.keymap.preset = preset;
            crate::app::init_with(config, None, cx);
        });
    }

    #[gpui::test]
    fn standard_keys(cx: &mut TestAppContext) {
        init(Preset::Standard, cx);
        cx.update(|cx| {
            let keys = |name| keys_for_name(name, cx);
            assert_eq!(keys("workspace::Save").as_deref(), Some("Ctrl+S"));
            assert_eq!(keys("workspace::OpenTimeline").as_deref(), Some("Ctrl+Alt+V T"));
            assert_eq!(keys("scene_editor::AddComment").as_deref(), Some("Ctrl+Alt+M"));
            assert_eq!(keys("workspace::AcceptSuggestion").as_deref(), Some("Ctrl+Alt+A"));
            assert_eq!(keys("timeline_view::CycleOrder").as_deref(), Some("o"));
            assert_eq!(keys("workspace::FocusEditor").as_deref(), Some("Ctrl+2"), "not Escape in a panel");
            assert_eq!(keys("workspace::NewEntityType"), None, "not bound");
            assert_eq!(keys("workspace::NoSuchCommand"), None);
            assert_eq!(keys("workspace::Help").as_deref(), Some("F1"));
            assert_eq!(keys("picker::Manual").as_deref(), Some("Shift+F1"));
            assert_eq!(keys("manual::Find").as_deref(), Some("Ctrl+F"));
            assert_eq!(keys("manual::Back").as_deref(), Some("Alt+Left"));
            assert_eq!(keys("longhand::CloseManual").as_deref(), Some("Escape"), "on the welcome screen");
        });
    }

    #[gpui::test]
    fn helix_keys_prefer_the_preset(cx: &mut TestAppContext) {
        init(Preset::Helix, cx);
        cx.update(|cx| {
            let keys = |name| keys_for_name(name, cx);
            assert_eq!(keys("scene_editor::AddComment").as_deref(), Some("Space c c"));
            assert_eq!(keys("workspace::OpenTimeline").as_deref(), Some("Space v t"));
            assert_eq!(keys("picker::Scenes").as_deref(), Some("Space f"));
            assert_eq!(keys("workspace::NextReviewItem").as_deref(), Some("] r"));
            assert_eq!(keys("workspace::AcceptSuggestion").as_deref(), Some("Space c a"));
            assert_eq!(keys("entity_sheet::FocusFields").as_deref(), Some("g f"));
            assert_eq!(keys("workspace::Save").as_deref(), Some("Ctrl+S"));
            assert_eq!(keys("workspace::FocusEditor").as_deref(), Some("Ctrl+2"));
            assert_eq!(keys("picker::Manual").as_deref(), Some("Space h"));
            assert_eq!(keys("manual::Find").as_deref(), Some("/"));
            assert_eq!(keys("manual::Bottom").as_deref(), Some("g e"));
            assert_eq!(keys("workspace::Help").as_deref(), Some("F1"));
        });
    }

    #[gpui::test]
    fn vim_keys(cx: &mut TestAppContext) {
        init(Preset::Vim, cx);
        cx.update(|cx| {
            let keys = |name| keys_for_name(name, cx);
            assert_eq!(keys("scene_editor::FixDiagnostic").as_deref(), Some("z ="));
            assert_eq!(keys("scene_editor::AddWordToDictionary").as_deref(), Some("z g"));
            assert_eq!(keys("manual::Bottom").as_deref(), Some("G"));
            assert_eq!(keys("manual::Back").as_deref(), Some("Ctrl+O"));
        });
    }
}
