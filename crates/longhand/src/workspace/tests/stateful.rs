//! Independent scene model and replayable GPUI editing histories.

use std::fs;
use std::path::Path;
use std::time::Duration;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::scene::DocumentFile;
use longhand_core::test_support::{Effect, Op, Plan};
use longhand_core::{Project, Slug};
use serde::{Deserialize, Serialize};

use super::{SCENE, init, open_with_root, toolbar::click};
use crate::binder::BinderRef;
use crate::ui_state::UiStateStore;
use crate::workspace::{SaveState, Workspace};

mod failures;
mod reduce;
mod two_panes;

const THEIRS: &str = "<html><head><template id='longhand'>id: untitled-scene\ntitle: Untitled scene\n</template></head><body><p>Theirs.</p></body></html>";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Trace {
    version: u8,
    seed: u64,
    actions: Vec<Action>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
enum Action {
    Type(char),
    Wait(u64),
    Delete,
    Replace,
    Refresh,
    Save,
    Fail,
    Leave,
    Cancel,
    Keep,
    Reload,
    Copy,
    Discard,
    ExistingFolder,
}

#[derive(Debug, PartialEq, Eq, Default)]
enum State {
    #[default]
    Saved,
    Pending,
    Failed,
    Conflict,
}

#[derive(Default)]
struct Model {
    editor: Option<String>,
    loaded: Option<String>,
    disk: Option<String>,
    state: State,
    remaining: Option<u64>,
    missing: bool,
    dialog: bool,
    copy: Option<String>,
    existing: bool,
}

impl Model {
    fn start() -> Self {
        Self {
            editor: Some(String::new()),
            loaded: Some(String::new()),
            disk: Some(String::new()),
            ..Self::default()
        }
    }

    fn save(&mut self) {
        self.remaining = None;
        if self.state == State::Conflict || self.editor.is_none() {
            return;
        }
        if self.disk != self.loaded {
            self.missing = self.disk.is_none();
            self.state = State::Conflict;
        } else {
            self.disk = self.editor.clone();
            self.loaded = self.editor.clone();
            self.state = State::Saved;
        }
    }

    fn apply(&mut self, action: Action) {
        use Action::*;
        match action {
            Type(ch) => {
                self.editor.as_mut().unwrap().push(ch);
                if self.state != State::Conflict {
                    self.state = State::Pending;
                    self.remaining = Some(800);
                }
            }
            Wait(ms) => {
                self.remaining = self.remaining.map(|left| left.saturating_sub(ms));
                if self.remaining == Some(0) {
                    self.save();
                }
            }
            Delete => self.disk = None,
            Replace => self.disk = Some("Theirs.".into()),
            Refresh => {
                if self.loaded != self.disk {
                    self.loaded = self.disk.clone();
                    if self.state == State::Saved {
                        self.editor = self.loaded.clone();
                    } else {
                        self.missing = self.disk.is_none();
                        self.remaining = None;
                        self.state = State::Conflict;
                    }
                }
            }
            Save => {
                self.save();
                self.dialog = self.missing;
            }
            Fail => {
                self.remaining = None;
                self.state = State::Failed;
            }
            Leave => {
                if self.state != State::Failed {
                    self.save();
                }
                self.dialog = self.state != State::Saved;
            }
            Cancel => self.dialog = false,
            Keep => {
                self.disk = self.editor.clone();
                self.loaded = self.disk.clone();
                self.state = State::Saved;
            }
            Reload => {
                self.editor = self.disk.clone();
                self.loaded = self.disk.clone();
                self.state = State::Saved;
            }
            Copy | Discard => {
                if matches!(action, Copy) {
                    self.copy = self.editor.take();
                }
                self.editor = None;
                self.loaded = None;
                self.state = State::Saved;
                self.missing = false;
                self.dialog = false;
            }
            ExistingFolder => self.existing = true,
        }
    }
}

fn scene(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap();
    let file = DocumentFile::parse(path, &text, || panic!("missing metadata")).unwrap();
    assert_eq!(file.meta().title, "Untitled scene");
    file.prose().to_owned()
}

fn drive(action: Action, root: &Path, ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    use Action::*;
    let path = root.join(SCENE);
    match action {
        Type(ch) => cx.simulate_input(&ch.to_string()),
        Wait(ms) => cx.executor().advance_clock(Duration::from_millis(ms)),
        Delete => fs::remove_file(path).unwrap(),
        Replace => fs::write(path, THEIRS).unwrap(),
        Refresh => ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx)),
        Save => cx.simulate_keystrokes("ctrl-s"),
        Fail => {
            let plan = Plan::new(root, SCENE, vec![(Op::Rename, 1, Effect::Fail)]);
            cx.simulate_keystrokes("ctrl-s");
            cx.run_until_parked();
            assert_eq!(plan.calls().last(), Some(&(Op::Cleanup, None)));
        }
        Leave => {
            // Leaving retries the write before presenting the discard prompt.
            let _plan = Plan::new(root, SCENE, vec![(Op::Rename, 1, Effect::Fail)]);
            ws.update_in(cx, |ws, window, cx| {
                ws.open_item(BinderRef::Manual, true, window, cx)
            });
            cx.run_until_parked();
        }
        Cancel => cx.simulate_keystrokes("escape"),
        Keep => ws.update(cx, |ws, cx| ws.keep_open(cx)),
        Reload => ws.update_in(cx, |ws, window, cx| ws.reload_open(window, cx)),
        Copy => click("leave-save", cx),
        Discard => click("leave-discard", cx),
        ExistingFolder => {
            fs::create_dir(root.join("Recovered-old")).unwrap();
            fs::write(root.join("Recovered-old/keep"), "sentinel").unwrap();
        }
    }
    cx.run_until_parked();
}

fn observe(model: &Model, root: &Path, ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    let id = Slug::new("untitled-scene").unwrap();
    ws.read_with(cx, |ws, cx| {
        assert_eq!(
            ws.document_editor().map(|editor| editor.read(cx).text(cx)),
            model.editor,
            "SAVE-019 editor"
        );
        assert_eq!(
            ws.project.document(&id).map(|file| file.prose().to_owned()),
            model.loaded,
            "SAVE-005 model"
        );
        let state = match &ws.pane.save_state {
            SaveState::Saved => State::Saved,
            SaveState::Pending => State::Pending,
            SaveState::Conflict => State::Conflict,
            SaveState::Failed(reason) => {
                assert!(reason.contains("injected write failure"), "{reason}");
                State::Failed
            }
        };
        assert_eq!(state, model.state, "SAVE-005 pane");
        assert_eq!(
            ws.pane.pending_save.is_some(),
            model.remaining.is_some(),
            "SAVE-002 deadline"
        );
        assert_eq!(
            ws.pane.missing.is_some(),
            model.missing,
            "SAVE-019 recovery"
        );
    });
    assert_eq!(
        cx.update(gpui_kit::component::WindowExt::has_active_dialog),
        model.dialog,
        "SAVE-016 navigation"
    );
    if model.dialog && model.missing {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for choice in ["leave-save", "leave-discard", "leave-cancel"] {
            assert!(cx.debug_bounds(choice).is_some(), "{choice}");
        }
    }
    let path = root.join(SCENE);
    assert_eq!(
        path.exists().then(|| scene(&path)),
        model.disk,
        "SAVE-006 disk"
    );
    if model.disk.as_deref() == Some("Theirs.") {
        assert_eq!(fs::read(&path).unwrap(), THEIRS.as_bytes());
    }
    if model.existing {
        assert_eq!(
            fs::read(root.join("Recovered-old/keep")).unwrap(),
            b"sentinel"
        );
    }
    let copies: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("Recovered-")
        })
        .filter(|path| !path.ends_with("Recovered-old"))
        .collect();
    assert_eq!(copies.len(), usize::from(model.copy.is_some()));
    if let Some(copy) = copies.first() {
        assert_eq!(
            Some(scene(&copy.join("untitled-scene.html"))),
            model.copy,
            "SAVE-019 copied prose"
        );
        ws.read_with(cx, |ws, _| {
            assert!(
                ws.notice
                    .as_ref()
                    .unwrap()
                    .contains(&copy.display().to_string())
            )
        });
    }
}

fn run(cx: &mut TestAppContext, trace: &Trace) {
    assert_eq!(trace.version, 1);
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let root = project.root();
    let (ws, view) = open_with_root(cx, root, UiStateStore::none());
    let mut model = Model::start();
    observe(&model, root, &ws, view);
    for (index, action) in trace.actions.iter().copied().enumerate() {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            model.apply(action);
            drive(action, root, &ws, view);
            observe(&model, root, &ws, view);
        }));
        if let Err(error) = result {
            eprintln!(
                "step {index} {action:?} replay {}",
                serde_json::to_string(trace).unwrap()
            );
            std::panic::resume_unwind(error);
        }
    }
}

#[gpui::test]
fn replay(cx: &mut TestAppContext) {
    init(cx);
    let bytes = match std::env::var_os("LONGHAND_SCENE_TRACE") {
        Some(path) => fs::read(path).unwrap(),
        None => br#"{"version":1,"seed":0,"actions":[{"Type":"a"},"Delete",{"Wait":800},"Save","Discard"]}"#.to_vec(),
    };
    let trace: Trace = serde_json::from_slice(&bytes).unwrap();
    assert!(!trace.actions.is_empty(), "expected a nonempty replay");
    if std::env::var_os("LONGHAND_REDUCE_TRACE").is_some() {
        let mut failed = |trace: &Trace| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(cx, trace)))
                .err()
                .map(|error| {
                    if let Some(message) = error.downcast_ref::<String>() {
                        return message.clone();
                    }
                    error.downcast_ref::<&str>().expect("expected a text panic").to_string()
                })
        };
        let first = failed(&trace).expect("trace must reproduce a failed observation");
        let reduced = reduce::reduce(&trace, |candidate| {
            failed(candidate).as_ref() == Some(&first)
        });
        eprintln!(
            "Reduced replay {}",
            serde_json::to_string(&reduced).unwrap()
        );
        run(cx, &reduced);
    } else {
        run(cx, &trace);
    }
}

fn named(cx: &mut TestAppContext, actions: Vec<Action>) {
    run(
        cx,
        &Trace {
            version: 1,
            seed: 0,
            actions,
        },
    );
}

#[gpui::test]
fn basic_transitions(cx: &mut TestAppContext) {
    use Action::*;
    init(cx);
    for actions in [
        vec![Type('a'), Wait(799), Type('b'), Wait(1), Wait(799)],
        vec![Delete, Refresh],
        vec![Type('a'), Fail, Leave, Cancel, Save],
    ] {
        named(cx, actions);
    }
}

#[gpui::test]
fn competing_edits(cx: &mut TestAppContext) {
    use Action::*;
    init(cx);
    for detect in [Refresh, Wait(800)] {
        for resolve in [Keep, Reload] {
            named(cx, vec![Type('a'), Replace, detect, Save, resolve]);
        }
    }
}

#[gpui::test]
fn missing_scenes(cx: &mut TestAppContext) {
    use Action::*;
    init(cx);
    for detect in [Refresh, Wait(800)] {
        for existing in [false, true] {
            let mut actions = vec![
                Type('a'),
                Delete,
                detect,
                Save,
                Cancel,
                Type('b'),
                Wait(800),
            ];
            if existing {
                actions.push(ExistingFolder);
            }
            actions.extend([Save, Copy]);
            named(cx, actions);
        }
    }
}

fn short(cx: &mut TestAppContext, first: Action) {
    use Action::*;
    init(cx);
    for second in [Type('b'), Wait(1), Save] {
        named(cx, vec![first, second, Wait(800)]);
    }
}

#[gpui::test]
fn starting_with_typing(cx: &mut TestAppContext) {
    short(cx, Action::Type('a'));
}

#[gpui::test]
fn starting_with_wait(cx: &mut TestAppContext) {
    short(cx, Action::Wait(799));
}

#[gpui::test]
fn starting_with_save(cx: &mut TestAppContext) {
    short(cx, Action::Save);
}

#[gpui::test]
fn seeded_histories(cx: &mut TestAppContext) {
    use Action::*;
    init(cx);
    for seed in [17_u64, 41, 659] {
        let mut value = seed;
        let mut actions = Vec::new();
        for _ in 0..24 {
            value = value.wrapping_mul(6364136223846793005).wrapping_add(1);
            actions.push(match value >> 62 {
                0 => Wait(799),
                1 => Wait(1),
                2 => Save,
                _ => Type('x'),
            });
        }
        run(
            cx,
            &Trace {
                version: 1,
                seed,
                actions,
            },
        );
    }
}
