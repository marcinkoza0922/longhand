//! Next keys in the focused context, without moving focus away from it.

use std::collections::BTreeMap;

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::*;

use super::{LonghandApp, Screen};
use crate::config::{Config, Preset};
use crate::editor::SceneEditor;
use crate::keys::{format_stroke, format_strokes};

fn editor<'a>(app: &LonghandApp, window: &Window, cx: &'a App) -> Option<&'a SceneEditor> {
    let Screen::Workspace(workspace) = &app.screen else { return None };
    let editor = workspace.read(cx).prose_editor(cx)?.read(cx);
    (editor.is_focused(window, cx) && !editor.pending_keys().is_empty()).then_some(editor)
}

fn modal_context(c: &KeyContext) -> bool {
    c.contains(crate::editor::CONTEXT) && c.get("mode").is_some_and(|mode| mode != "insert")
}

fn sequence(window: &Window) -> Option<&[Keystroke]> {
    let input = window.pending_input_keystrokes()?;
    let modifiers = input.first()?.modifiers;
    // A workspace binding can still start with Space inside a text field.
    // Keep ordinary typing quiet, including in the editor's Insert mode.
    if !modifiers.control && !modifiers.platform && !modifiers.alt {
        let stack = window.context_stack();
        if stack.iter().any(|c| c.contains("Input")) && !stack.iter().any(modal_context) {
            return None;
        }
    }
    Some(input)
}

pub(super) fn observe(window: &mut Window, cx: &Context<LonghandApp>) -> Subscription {
    let mut showing = false;
    cx.observe_pending_input(window, move |app, window, cx| {
        let active = cx.global::<Config>().keymap.preset != Preset::Standard
            && (sequence(window).is_some() || editor(app, window, cx).is_some());
        // The prose input accepts text even in Normal mode, so GPUI would
        // otherwise replay the prefix after one second. Preserve the timeout
        // for ambiguous bindings that also run a command on their own.
        if active && let Some(input) = sequence(window) {
            let stack = window.context_stack();
            if stack.iter().any(modal_context)
                && cx.key_bindings().borrow().bindings_for_input(input, &stack).0.is_empty()
            {
                window.set_pending_input_timeout_paused(&cx.entity(), true, cx);
            }
        }
        if active || showing {
            showing = active;
            cx.notify();
        }
    })
}

type Rows = BTreeMap<String, String>;

fn choices(bindings: impl IntoIterator<Item = KeyBinding>, skip: usize) -> Rows {
    let mut rows = Rows::new();
    // GPUI returns the highest priority binding first, including user overrides.
    for binding in bindings {
        let mut keys = binding.keystrokes().iter().skip(skip);
        let Some(next) = keys.next() else { continue };
        let key = format_stroke(*next.modifiers(), next.key(), false);
        let name = binding.action().name();
        let label = if keys.next().is_none() {
            crate::commands::title(name)
        } else {
            match key.as_str() {
                "c" => "Annotations and links…",
                "v" => "Views…",
                "i" => "Inside…",
                "a" => "Around…",
                "g" => "Go to…",
                _ => "More keys…",
            }
            .to_owned()
        };
        rows.entry(key).or_insert(label);
    }
    rows
}

// Operators and counts are editor state, outside GPUI's sequence matcher.
// Resolve their continuations against the mode that will be drawn this frame.
fn modal_choices(editor: &SceneEditor, window: &Window, cx: &App) -> Rows {
    let context = editor.key_context(cx);
    if context.get("mode").is_some_and(|mode| mode == "pending") {
        return Rows::from([("…".into(), "Type a character".into())]);
    }
    let mut stack = window.context_stack();
    let Some(scene) = stack.iter_mut().find(|c| c.contains(crate::editor::CONTEXT)) else { return Rows::new() };
    *scene = context;
    let map = cx.key_bindings();
    let map = map.borrow();
    let bindings = map.bindings().rev().filter(|b| {
        let name = b.action().name();
        name.starts_with("modal::")
            && !name.starts_with("modal::Count")
            && b.predicate().is_none_or(|p| p.eval(&stack))
            && map
                .bindings_for_input(b.keystrokes(), &stack)
                .0
                .first()
                .is_some_and(|winner| winner.action().partial_eq(b.action()))
    });
    choices(bindings.cloned(), 0)
}

pub(super) fn render(app: &LonghandApp, window: &Window, cx: &App) -> Option<impl IntoElement> {
    if cx.global::<Config>().keymap.preset == Preset::Standard {
        return None;
    }
    let editor = editor(app, window, cx);
    let mut title = editor.map(SceneEditor::pending_keys).unwrap_or_default();
    let rows = if let Some(input) = sequence(window) {
        let strokes = input.iter().map(|k| (k.modifiers, k.key.as_str())).collect::<Vec<_>>();
        if !title.is_empty() {
            title.push(' ');
        }
        title.push_str(&format_strokes(&strokes));
        choices(window.possible_bindings_for_input(input), input.len())
    } else {
        modal_choices(editor?, window, cx)
    };
    if rows.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let size = window.viewport_size();
    Some(
        v_flex()
            .debug_selector(|| "key-guide".into())
            .absolute()
            .right_3()
            .bottom_10()
            .w(px(320.))
            .max_w(size.width - px(24.))
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .shadow_md()
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .occlude()
            .p_2()
            .text_sm()
            .child(div().px_1().pb_1().border_b_1().border_color(theme.border).child(title.clone()))
            .child(
                v_flex()
                    .id(SharedString::from(format!("next-keys-{title}")))
                    .max_h(size.height - px(108.))
                    .overflow_y_scroll()
                    .children(rows.into_iter().map(|(key, label)| {
                        h_flex()
                            .flex_none()
                            .px_1()
                            .py_0p5()
                            .child(div().min_w(px(40.)).pr_2().flex_none().child(key))
                            .child(div().truncate().child(label))
                    })),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::{Config, Preset, choices};
    use gpui::{AppContext as _, TestAppContext, VisualTestContext};

    fn check(cx: &mut TestAppContext, preset: Preset, leader: &str) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            let mut config = Config::default();
            config.keymap.preset = preset;
            config.keymap.leader = leader.to_owned();
            crate::app::init_with(config, None, cx);
        });
        let dir = tempfile::tempdir().unwrap();
        let project = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap();
        let (_, cx) = cx.add_window_view(|window, cx| {
            let app = cx.new(|cx| crate::app::LonghandApp::new(Some(project.root().to_owned()), window, cx));
            gpui_kit::base::Root::new(app, window, cx)
        });
        cx.run_until_parked();
        let rows = |cx: &mut VisualTestContext| {
            cx.update(|window, _| {
                let keys = window.pending_input_keystrokes().unwrap();
                choices(window.possible_bindings_for_input(keys), keys.len())
            })
        };
        cx.simulate_keystrokes(leader);
        cx.run_until_parked();
        assert!(cx.debug_bounds("key-guide").is_some());
        cx.background_executor.advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        assert_eq!(rows(cx)["f"], crate::commands::title("picker::Scenes"));
        cx.simulate_keystrokes("v");
        assert_eq!(rows(cx)["t"], crate::commands::title("workspace::OpenTimeline"));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("key-guide").is_none());
        for prefix in ["g", "f", if preset == Preset::Vim { "d" } else { "m" }] {
            cx.simulate_keystrokes(prefix);
            assert!(cx.debug_bounds("key-guide").is_some(), "{prefix}");
            cx.simulate_keystrokes("escape");
            assert!(cx.debug_bounds("key-guide").is_none(), "{prefix}");
        }
        cx.simulate_keystrokes("g g");
        assert!(cx.debug_bounds("key-guide").is_none());
        cx.simulate_keystrokes("i");
        cx.simulate_keystrokes(leader);
        cx.run_until_parked();
        assert!(cx.debug_bounds("key-guide").is_none());
    }

    #[gpui::test]
    fn helix_leader_guide(cx: &mut TestAppContext) {
        check(cx, Preset::Helix, "space");
    }

    #[gpui::test]
    fn vim_leader_guide(cx: &mut TestAppContext) {
        check(cx, Preset::Vim, ",");
    }
}
