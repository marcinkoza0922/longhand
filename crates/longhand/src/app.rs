//! The window's root view: a welcome screen until a project is open, then the
//! workspace.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Project;

use crate::config::{self, Config, ConfigDir, Preset};
use crate::keymap;
use crate::workspace::Workspace;

actions!(
    longhand,
    [
        NewProject,
        OpenProject,
        Quit,
        /// Standard keys: Ctrl-chords, no modes.
        UseStandardKeymap,
        /// Helix-style modal editing.
        UseHelixKeymap,
        /// Vim-style modal editing.
        UseVimKeymap,
        /// Read the keymap files and config again.
        ReloadKeymaps,
    ]
);

/// Set up the app with the writer's configuration from `~/.config/longhand`.
pub fn init(cx: &mut App) {
    let dir = config::config_dir();
    let (config, problem) = config::load(dir.as_deref());
    if let Some(problem) = problem {
        eprintln!("longhand: config: {problem}");
    }
    init_with(config, dir, cx);
}

/// Set up the app with the given configuration, read from `config_dir`.
/// Tests pass the defaults and no directory, so the developer's own config
/// can't leak in and nothing is written.
pub fn init_with(config: Config, config_dir: Option<PathBuf>, cx: &mut App) {
    cx.set_global(config);
    let user_keymap = config_dir.as_ref().map(|d| d.join("keymap.toml"));
    cx.set_global(ConfigDir(config_dir.clone()));
    crate::theme::init(config_dir.as_deref(), cx);
    cx.on_action(|_: &UseStandardKeymap, cx| use_preset(Preset::Standard, cx));
    cx.on_action(|_: &UseHelixKeymap, cx| use_preset(Preset::Helix, cx));
    cx.on_action(|_: &UseVimKeymap, cx| use_preset(Preset::Vim, cx));
    cx.on_action(|_: &ReloadKeymaps, cx| {
        if let Some(dir) = cx.global::<ConfigDir>().0.clone() {
            match config::load(Some(&dir)) {
                (config, None) => cx.set_global(config),
                (_, Some(problem)) => eprintln!("longhand: config: {problem}"),
            }
        }
        keymap::reload(cx);
        crate::theme::reload(cx);
        cx.refresh_windows();
    });
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    keymap::init(user_keymap, cx);
}

/// Switch keymap preset now and remember it in `config.toml`.
fn use_preset(preset: Preset, cx: &mut App) {
    cx.global_mut::<Config>().keymap.preset = preset;
    keymap::reload(cx);
    if let Some(dir) = cx.global::<ConfigDir>().0.clone()
        && let Err(e) = config::save_preset(&dir, preset)
    {
        eprintln!("longhand: config: {e}");
    }
    cx.refresh_windows();
}

enum Screen {
    Welcome,
    Workspace(Entity<Workspace>),
}

pub struct LonghandApp {
    screen: Screen,
    error: Option<SharedString>,
    focus: FocusHandle,
    /// Follows the system's light or dark appearance (`[theme]`).
    _appearance: Subscription,
}

impl LonghandApp {
    pub fn new(path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The window knows the appearance better than the app does on Linux.
        crate::theme::appearance_changed(window.appearance(), cx);
        let appearance =
            cx.observe_window_appearance(window, |_, window, cx| crate::theme::appearance_changed(window.appearance(), cx));
        let mut this = Self { screen: Screen::Welcome, error: None, focus: cx.focus_handle(), _appearance: appearance };
        match path {
            Some(path) => this.open_path(&path, window, cx),
            None => this.focus.focus(window, cx),
        }
        this
    }

    fn open_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        match Project::open(path) {
            Ok(project) => self.show_project(project, window, cx),
            Err(e) => self.show_error(e.to_string(), cx),
        }
    }

    fn create_project(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let title = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into());
        match Project::create(path, title) {
            Ok(project) => self.show_project(project, window, cx),
            Err(e) => self.show_error(e.to_string(), cx),
        }
    }

    fn show_project(&mut self, project: Project, window: &mut Window, cx: &mut Context<Self>) {
        // Opening a second project replaces the first; save what's pending.
        if let Screen::Workspace(old) = &self.screen {
            old.update(cx, |ws, cx| ws.shutdown(cx));
        }
        window.set_window_title(&format!("{} — Longhand", project.title()));
        let workspace = cx.new(|cx| Workspace::new(project, window, cx));
        self.screen = Screen::Workspace(workspace);
        self.error = None;
        cx.notify();
    }

    fn show_error(&mut self, message: String, cx: &mut Context<Self>) {
        self.error = Some(message.into());
        cx.notify();
    }

    fn on_open_project(&mut self, _: &OpenProject, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open project".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            this.update_in(cx, |this, window, cx| this.open_path(&path, window, cx)).ok();
        })
        .detach();
    }

    fn on_new_project(&mut self, _: &NewProject, window: &mut Window, cx: &mut Context<Self>) {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        let path = cx.prompt_for_new_path(&home, Some("My Novel"));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = path.await else { return };
            this.update_in(cx, |this, window, cx| this.create_project(&path, window, cx)).ok();
        })
        .detach();
    }

    fn render_welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_4()
            .child(div().text_2xl().font_semibold().child("Longhand"))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child("Open a project folder, or create a new one."),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("new-project")
                            .primary()
                            .label("New project…")
                            .tooltip(crate::keys::tooltip("Create a project in a new folder", &NewProject, cx))
                            .on_click(|_, window, cx| window.dispatch_action(NewProject.boxed_clone(), cx)),
                    )
                    .child(
                        Button::new("open-project")
                            .label("Open project…")
                            .tooltip(crate::keys::tooltip("Open an existing project folder", &OpenProject, cx))
                            .on_click(|_, window, cx| window.dispatch_action(OpenProject.boxed_clone(), cx)),
                    ),
            )
            .children(self.error.clone().map(|e| div().max_w(px(640.)).text_color(theme.danger).child(e)))
    }
}

impl Render for LonghandApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.screen {
            Screen::Welcome => self.render_welcome(cx).into_any_element(),
            Screen::Workspace(ws) => ws.clone().into_any_element(),
        };
        div()
            .id("longhand")
            .track_focus(&self.focus)
            .key_context("Longhand")
            .on_action(cx.listener(Self::on_open_project))
            .on_action(cx.listener(Self::on_new_project))
            .on_action(|_: &crate::theme::Themes, window, cx| crate::theme::open_picker(window, cx))
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(body)
    }
}
