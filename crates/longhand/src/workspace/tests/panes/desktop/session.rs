//! Reproducible mixed-input sessions with an independent model of both scenes.

use std::fs::File;
use std::io::Write as _;
use std::time::Duration;

use gpui::{MouseButton, TestAppContext, px, size};
use serde::{Deserialize, Serialize};

use super::{Novel, draw, setup};
use super::super::scene;
use crate::env_keys::Step as Input;

mod watchdog;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
enum Action {
    Type(char),
    Switch,
    Click,
    Binder,
    Inspector,
    CancelPicker,
    Resize(u16),
    Undo,
}

#[derive(Clone, Deserialize, Serialize)]
struct Step {
    action: Action,
    advance_ms: u64,
}

#[derive(Default)]
struct Model {
    right: bool,
    left_text: String,
    right_text: String,
    can_undo: bool,
}

impl Model {
    fn choose(&self, seed: &mut u64) -> Step {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let action = match (*seed >> 32) % 12 {
            0 | 1 => Action::Switch,
            2 => Action::Click,
            3 => Action::Binder,
            4 => Action::Inspector,
            5 => Action::CancelPicker,
            6 => Action::Resize(1400 + u16::try_from(*seed % 240).unwrap()),
            7 if self.can_undo => Action::Undo,
            _ => Action::Type(char::from(b'a' + u8::try_from(*seed % 26).unwrap())),
        };
        Step { action, advance_ms: if matches!(action, Action::Type(_)) { 1400 } else { 60 } }
    }

    fn dispatch(&mut self, novel: &mut Novel<'_>, step: &Step) {
        let text = if self.right { &mut self.right_text } else { &mut self.left_text };
        self.can_undo = matches!(step.action, Action::Type(_));
        match step.action {
            Action::Type(ch) => {
                novel.keys("ctrl-end");
                novel.type_text(&ch.to_string());
                text.push(ch);
            }
            Action::Undo => {
                novel.keys("ctrl-z");
                text.pop().unwrap();
            }
            Action::Switch => {
                novel.keys("f6");
                self.right = !self.right;
            }
            Action::Click => {
                let pane = if self.right { "pane-left" } else { "pane-right" };
                let at = novel.cx.debug_bounds(pane).unwrap().center();
                novel.cx.update(|window, cx| Input::Click(at, MouseButton::Left).run(&mut None, window, cx));
                self.right = !self.right;
            }
            Action::Binder => novel.keys("ctrl-alt-b"),
            Action::Inspector => novel.keys("ctrl-alt-i"),
            Action::CancelPicker => {
                novel.keys("ctrl-shift-e");
                draw(novel);
                novel.keys("escape");
            }
            Action::Resize(width) => novel.cx.simulate_resize(size(px(f32::from(width)), px(900.))),
        }
        novel.cx.executor().advance_clock(Duration::from_millis(step.advance_ms));
        draw(novel);
        assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(scene("harbour")), self.right));
        let (active, other) = if self.right { (&self.right_text, &self.left_text) } else { (&self.left_text, &self.right_text) };
        assert_eq!(&super::super::super::editor_text(&novel.workspace, novel.cx), active);
        assert_eq!(&novel.text_beside(), other);
        novel.workspace.update_in(novel.cx, |ws, window, cx| {
            assert!(ws.document_editor().unwrap().read(cx).text_focused(window, cx));
        });
    }
}

fn memory() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status.lines().find_map(|line| line.strip_prefix("VmRSS:"))?.split_whitespace().next()?.parse().ok()
}

fn checkpoint(novel: &mut Novel<'_>, model: &Model, file: &mut File, index: usize, transitions: usize) {
    novel.save();
    let project = longhand_core::Project::open(&novel.root).unwrap();
    for (id, text) in [("untitled-scene", &model.left_text), ("harbour", &model.right_text)] {
        let slug = longhand_core::Slug::new(id).unwrap();
        assert_eq!(project.document(&slug).unwrap().prose(), text);
    }
    // Reopen in a separate window, so the writer's undo history survives.
    let probe = novel.cx.add_window(|window, cx| {
        crate::workspace::Workspace::with_ui_state(project, crate::ui_state::UiStateStore::none(), window, cx)
    });
    novel.cx.run_until_parked();
    probe.update(novel.cx, |ws, window, cx| {
        assert_eq!(ws.document_editor().unwrap().read(cx).text(cx), model.left_text);
        ws.shutdown(cx);
        window.remove_window();
    }).unwrap();
    novel.cx.run_until_parked();
    let windows = novel.cx.windows().len();
    let sample = serde_json::json!({"step": index, "transitions": transitions, "windows": windows, "rss_kib": memory()});
    writeln!(file, "{sample}").unwrap();
    eprintln!("{sample}");
    assert_eq!(windows, 1);
}

fn run(cx: &mut TestAppContext, mut seed: u64, count: usize, replay: Option<Vec<Step>>, trace: &std::path::Path) {
    eprintln!("Session trace in {}", trace.display());
    let mut log = File::create(trace.join("steps.jsonl")).unwrap();
    let mut checkpoints = File::create(trace.join("checkpoints.jsonl")).unwrap();
    writeln!(checkpoints, "{}", serde_json::json!({"seed": seed, "fixture":"two-scenes", "keymap":"standard", "size":[1600,900]})).unwrap();
    let mut novel = setup(cx);
    novel.beside(scene("harbour"));
    draw(&mut novel);
    let mut model = Model { right: true, ..Default::default() };
    let mut replay = replay.map(Vec::into_iter);
    let mut transitions = 0;
    for index in 0..count {
        let step = match &mut replay {
            Some(steps) => steps.next().unwrap(),
            None => model.choose(&mut seed),
        };
        writeln!(log, "{}", serde_json::to_string(&step).unwrap()).unwrap();
        model.dispatch(&mut novel, &step);
        transitions += usize::from(matches!(step.action, Action::Click | Action::Switch));
        if index % 20 == 19 {
            checkpoint(&mut novel, &model, &mut checkpoints, index + 1, transitions);
        }
    }
    if count == 0 || count % 20 != 0 {
        checkpoint(&mut novel, &model, &mut checkpoints, count, transitions);
    }
    if replay.is_none() {
        assert!(transitions > count / 10);
    }
    std::fs::write(trace.join("complete"), count.to_string()).unwrap();
}

#[gpui::test]
fn mixed_input_preserves_both_scenes(cx: &mut TestAppContext) {
    let trace = tempfile::tempdir().unwrap().keep();
    run(cx, 1729, 100, None, &trace);
    std::fs::remove_dir_all(trace).unwrap();
}

#[gpui::test]
fn short_replay_checks_persisted_text(cx: &mut TestAppContext) {
    let trace = tempfile::tempdir().unwrap();
    let steps = vec![Step { action: Action::Type('a'), advance_ms: 0 }];
    run(cx, 0, steps.len(), Some(steps), trace.path());
    let log = std::fs::read_to_string(trace.path().join("checkpoints.jsonl")).unwrap();
    let last: serde_json::Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
    assert_eq!(last.get("step"), Some(&serde_json::json!(1)));
}

#[gpui::test]
#[ignore = "isolated worker for the session watchdog"]
fn worker(cx: &mut TestAppContext) {
    let Some(trace) = std::env::var_os("LONGHAND_SESSION_OUTPUT") else { return };
    let trace = std::path::PathBuf::from(trace);
    if let Some(path) = std::env::var_os("LONGHAND_SESSION_TRACE") {
        let steps: Vec<Step> = std::fs::read_to_string(path).unwrap().lines()
            .map(|line| serde_json::from_str(line).unwrap()).collect();
        run(cx, 0, steps.len(), Some(steps), &trace);
    } else {
        let seed = std::env::var("LONGHAND_SESSION_SEED").map_or(1729, |s| s.parse().unwrap());
        run(cx, seed, 10_000, None, &trace);
    }
}
