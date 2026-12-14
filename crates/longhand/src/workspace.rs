//! The project workspace: binder, editor and status bar.

use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::tree::{TreeState, tree};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::{Project, Slug};

use crate::binder::{self, BinderRef};
use crate::editor::{SceneEditor, SceneEditorEvent, ViewMode};

/// How long typing must pause before the scene is written to disk.
const AUTOSAVE_DELAY: Duration = Duration::from_millis(800);

actions!(workspace, [NewScene, NewChapter, Save, ToggleBinder, CycleEditorView, FocusBinder, FocusEditor]);

const CONTEXT: &str = "Workspace";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-n", NewScene, Some(CONTEXT)),
        KeyBinding::new("ctrl-alt-n", NewChapter, Some(CONTEXT)),
        KeyBinding::new("ctrl-s", Save, Some(CONTEXT)),
        KeyBinding::new("ctrl-b", ToggleBinder, Some(CONTEXT)),
        KeyBinding::new("ctrl-e", CycleEditorView, Some(CONTEXT)),
        KeyBinding::new("ctrl-1", FocusBinder, Some(CONTEXT)),
        KeyBinding::new("ctrl-2", FocusEditor, Some(CONTEXT)),
    ]);
}

enum SaveState {
    Saved,
    Pending,
    Failed(SharedString),
}

struct OpenScene {
    id: Slug,
    editor: Entity<SceneEditor>,
    _subscription: Subscription,
}

pub struct Workspace {
    project: Project,
    binder: Entity<TreeState>,
    open: Option<OpenScene>,
    view_mode: ViewMode,
    show_binder: bool,
    save_state: SaveState,
    pending_save: Option<Task<()>>,
    manuscript_words: usize,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub fn new(project: Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        for problem in &project.problems {
            eprintln!("longhand: {}: {}", problem.path.display(), problem.message);
        }
        let binder = cx.new(|cx| TreeState::new(cx).items(binder::items(&project)));
        let subscriptions = vec![
            cx.observe_in(&binder, window, Self::on_binder_changed),
            cx.on_app_quit(|this, cx| {
                this.save_now(cx);
                async {}
            }),
        ];
        let first_scene = project.structure.scenes().next().cloned();
        let mut this = Self {
            manuscript_words: project.manuscript_word_count(),
            project,
            binder,
            open: None,
            view_mode: ViewMode::Source,
            show_binder: true,
            save_state: SaveState::Saved,
            pending_save: None,
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        match first_scene {
            Some(id) => this.open_scene(id, true, window, cx),
            None => this.focus.focus(window, cx),
        }
        this
    }

    // ---- Scenes ---------------------------------------------------------

    fn open_scene(&mut self, id: Slug, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.as_ref().is_some_and(|open| open.id == id) {
            return;
        }
        self.save_now(cx);
        let Some(scene) = self.project.scene(&id) else { return };
        let view_mode = self.view_mode;
        let editor = cx.new(|cx| SceneEditor::new(scene.prose(), view_mode, window, cx));
        let subscription = cx.subscribe_in(&editor, window, |this, _, event, window, cx| match event {
            SceneEditorEvent::Changed => this.schedule_save(window, cx),
        });
        if focus {
            editor.update(cx, |editor, cx| editor.focus(window, cx));
        }
        self.open = Some(OpenScene { id: id.clone(), editor, _subscription: subscription });
        self.select_in_binder(&BinderRef::Scene(id), cx);
        cx.notify();
    }

    fn schedule_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_state = SaveState::Pending;
        self.pending_save = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(AUTOSAVE_DELAY).await;
            this.update(cx, |this, cx| this.save_now(cx)).ok();
        }));
        cx.notify();
    }

    /// Write the open scene to disk if it changed.
    pub fn save_now(&mut self, cx: &mut Context<Self>) {
        self.pending_save = None;
        let Some(open) = &self.open else { return };
        let text = open.editor.read(cx).text(cx);
        match self.project.save_scene_prose(&open.id, &text) {
            Ok(()) => {
                self.save_state = SaveState::Saved;
                self.manuscript_words = self.project.manuscript_word_count();
            }
            Err(e) => self.save_state = SaveState::Failed(e.to_string().into()),
        }
        cx.notify();
    }

    // ---- Binder ---------------------------------------------------------

    fn on_binder_changed(&mut self, tree: Entity<TreeState>, window: &mut Window, cx: &mut Context<Self>) {
        let selected = tree.read(cx).selected_item().and_then(|item| BinderRef::parse(&item.id));
        if let Some(BinderRef::Scene(id)) = selected {
            self.open_scene(id, false, window, cx);
        }
    }

    fn refresh_binder(&mut self, cx: &mut Context<Self>) {
        let items = binder::items(&self.project);
        self.binder.update(cx, |tree, cx| tree.set_items(items, cx));
        if let Some(open) = &self.open {
            self.select_in_binder(&BinderRef::Scene(open.id.clone()), cx);
        }
    }

    fn select_in_binder(&self, item: &BinderRef, cx: &mut Context<Self>) {
        let id = item.id();
        self.binder.update(cx, |tree, cx| {
            let ix = tree.index_of(&id);
            if ix != tree.selected_index() {
                tree.set_selected_index(ix, cx);
            }
            if let Some(ix) = ix {
                tree.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
        });
    }

    // ---- Actions --------------------------------------------------------

    fn on_new_scene(&mut self, _: &NewScene, window: &mut Window, cx: &mut Context<Self>) {
        let chapter = self
            .open
            .as_ref()
            .and_then(|open| self.project.structure.chapter_of(&open.id))
            .or(self.project.structure.chapters.last())
            .map(|c| c.id.clone());
        let chapter = match chapter {
            Some(chapter) => chapter,
            None => match self.project.create_chapter("Chapter 1") {
                Ok(id) => id,
                Err(e) => return self.report(e, cx),
            },
        };
        match self.project.create_scene(&chapter, "Untitled scene") {
            Ok(id) => {
                self.refresh_binder(cx);
                self.open_scene(id, true, window, cx);
            }
            Err(e) => self.report(e, cx),
        }
    }

    fn on_new_chapter(&mut self, _: &NewChapter, window: &mut Window, cx: &mut Context<Self>) {
        let title = format!("Chapter {}", self.project.structure.chapters.len() + 1);
        let created = self
            .project
            .create_chapter(&title)
            .and_then(|chapter| self.project.create_scene(&chapter, "Untitled scene"));
        match created {
            Ok(scene) => {
                self.refresh_binder(cx);
                self.open_scene(scene, true, window, cx);
            }
            Err(e) => self.report(e, cx),
        }
    }

    fn on_save(&mut self, _: &Save, _: &mut Window, cx: &mut Context<Self>) {
        self.save_now(cx);
    }

    fn on_toggle_binder(&mut self, _: &ToggleBinder, _: &mut Window, cx: &mut Context<Self>) {
        self.show_binder = !self.show_binder;
        cx.notify();
    }

    fn on_cycle_view(&mut self, _: &CycleEditorView, _: &mut Window, cx: &mut Context<Self>) {
        self.view_mode = self.view_mode.next();
        if let Some(open) = &self.open {
            let mode = self.view_mode;
            open.editor.update(cx, |editor, cx| editor.set_view(mode, cx));
        }
        cx.notify();
    }

    fn on_focus_binder(&mut self, _: &FocusBinder, window: &mut Window, cx: &mut Context<Self>) {
        self.show_binder = true;
        self.binder.update(cx, |tree, cx| tree.focus(window, cx));
        cx.notify();
    }

    fn on_focus_editor(&mut self, _: &FocusEditor, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.open {
            open.editor.update(cx, |editor, cx| editor.focus(window, cx));
        }
    }

    fn report(&mut self, error: longhand_core::Error, cx: &mut Context<Self>) {
        self.save_state = SaveState::Failed(error.to_string().into());
        cx.notify();
    }

    // ---- Rendering ------------------------------------------------------

    fn render_binder(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .size_full()
            .bg(theme.sidebar)
            .text_color(theme.sidebar_foreground)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .child(
                h_flex()
                    .px_3()
                    .py_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(self.project.title().to_uppercase()),
            )
            .child(
                tree(&self.binder, |ix, entry, selected, _, _| {
                    let item = entry.item();
                    let chevron = if entry.is_folder() {
                        let icon = if entry.is_expanded() { IconName::ChevronDown } else { IconName::ChevronRight };
                        Icon::new(icon).xsmall().into_any_element()
                    } else {
                        div().w_3().into_any_element()
                    };
                    ListItem::new(ix).selected(selected).py_0p5().child(
                        h_flex()
                            .gap_1()
                            .pl(px(entry.depth() as f32 * 14.))
                            .child(chevron)
                            .child(div().text_sm().truncate().child(item.label.clone())),
                    )
                })
                .flex_1(),
            )
    }

    fn render_editor(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.open {
            Some(open) => open.editor.clone().into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("Select a scene in the binder, or press Ctrl+N to create one.")
                .into_any_element(),
        }
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let scene = self.open.as_ref().and_then(|open| {
            let title = self.project.scene(&open.id)?.meta().title.clone();
            Some((title, open.editor.read(cx).words()))
        });
        let (save_label, save_color) = match &self.save_state {
            SaveState::Saved => (SharedString::from("Saved"), theme.muted_foreground),
            SaveState::Pending => ("Unsaved changes".into(), theme.muted_foreground),
            SaveState::Failed(e) => (format!("Error: {e}").into(), theme.danger),
        };
        let problems = self.project.problems.len();

        h_flex()
            .h(px(26.))
            .px_3()
            .gap_4()
            .flex_none()
            .bg(theme.status_bar)
            .border_t_1()
            .border_color(theme.status_bar_border)
            .text_xs()
            .text_color(theme.muted_foreground)
            .children(scene.map(|(title, words)| {
                h_flex().gap_4().child(div().text_color(theme.foreground).child(title)).child(format!("{words} words"))
            }))
            .child(format!("Manuscript: {} words", self.manuscript_words))
            .child(div().flex_1())
            .when(problems > 0, |this| {
                this.child(
                    div()
                        .text_color(theme.warning)
                        .child(format!("{problems} file problem{} (see terminal)", if problems == 1 { "" } else { "s" })),
                )
            })
            .child(
                Button::new("view-mode")
                    .ghost()
                    .xsmall()
                    .label(self.view_mode.label())
                    .tooltip_with_action("Switch editor view", &CycleEditorView, Some(CONTEXT))
                    .on_click(|_, window, cx| window.dispatch_action(CycleEditorView.boxed_clone(), cx)),
            )
            .child(div().text_color(save_color).child(save_label))
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main = if self.show_binder {
            h_resizable("workspace")
                .child(resizable_panel().size(px(260.)).size_range(px(160.)..px(520.)).child(self.render_binder(cx)))
                .child(resizable_panel().child(self.render_editor(cx)))
                .into_any_element()
        } else {
            self.render_editor(cx)
        };
        v_flex()
            .id("workspace")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_new_scene))
            .on_action(cx.listener(Self::on_new_chapter))
            .on_action(cx.listener(Self::on_save))
            .on_action(cx.listener(Self::on_toggle_binder))
            .on_action(cx.listener(Self::on_cycle_view))
            .on_action(cx.listener(Self::on_focus_binder))
            .on_action(cx.listener(Self::on_focus_editor))
            .size_full()
            .child(div().flex_1().min_h_0().child(main))
            .child(self.render_status_bar(cx))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use gpui::{Entity, TestAppContext, VisualTestContext};
    use longhand_core::Project;

    // Not `use super::*`: that would import GPUI's `test` attribute through
    // `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
    use super::{AUTOSAVE_DELAY, SaveState, Workspace};

    fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::init(cx);
        });
        let dir = tempfile::tempdir().unwrap();
        let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let root = project.root().to_path_buf();
        let (workspace, cx) = cx.add_window_view(|window, cx| Workspace::new(project, window, cx));
        cx.run_until_parked();
        (dir, root, workspace, cx)
    }

    #[gpui::test]
    fn typing_autosaves_after_a_pause(cx: &mut TestAppContext) {
        let (_dir, root, workspace, cx) = setup(cx);
        let scene = root.join("manuscript/scenes/untitled-scene.md");

        cx.simulate_input("The ship came in.");
        cx.run_until_parked();
        assert!(!fs::read_to_string(&scene).unwrap().contains("The ship"), "saved before the pause");
        workspace.read_with(cx, |ws, _| assert!(matches!(ws.save_state, SaveState::Pending)));

        cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
        cx.run_until_parked();
        let text = fs::read_to_string(&scene).unwrap();
        assert!(text.starts_with("---\nid: untitled-scene\n"), "frontmatter kept: {text}");
        assert!(text.ends_with("\nThe ship came in."), "prose saved: {text}");
        workspace.read_with(cx, |ws, _| {
            assert!(matches!(ws.save_state, SaveState::Saved));
            assert_eq!(ws.manuscript_words, 4);
        });
    }

    #[gpui::test]
    fn new_scene_shortcut_creates_and_opens_a_scene(cx: &mut TestAppContext) {
        let (_dir, root, workspace, cx) = setup(cx);
        cx.simulate_keystrokes("ctrl-n");
        cx.run_until_parked();
        assert!(root.join("manuscript/scenes/untitled-scene-2.md").is_file());
        workspace.read_with(cx, |ws, cx| {
            assert_eq!(ws.open.as_ref().unwrap().id.as_str(), "untitled-scene-2");
            assert_eq!(ws.project.structure.chapters[0].scenes.len(), 2);
            let selected = ws.binder.read(cx).selected_item().map(|i| i.id.clone());
            assert_eq!(selected.as_deref(), Some("scene:untitled-scene-2"));
        });

        // Typing goes to the new scene.
        cx.simulate_input("Second.");
        cx.simulate_keystrokes("ctrl-s");
        cx.run_until_parked();
        let text = fs::read_to_string(root.join("manuscript/scenes/untitled-scene-2.md")).unwrap();
        assert!(text.ends_with("\nSecond."), "{text}");
    }
}
