//! The window's root view: a welcome screen until a project is open, then the
//! workspace.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Project;
use longhand_core::export::archive;

use crate::config::{self, Config, ConfigDir, Preset};
use crate::keymap;
use crate::workspace::Workspace;

actions!(
    longhand,
    [
        NewProject,
        OpenProject,
        /// Unpack a `.longhand` project archive into a folder and open it.
        OpenArchive,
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
        if is_archive(path) {
            return self.unpack(path.to_path_buf(), window, cx);
        }
        match Project::open(path) {
            Ok(project) => self.show_project(project, window, cx),
            Err(e) => self.show_error(e.to_string(), cx),
        }
    }

    /// Ask where to unpack a project archive (beside it, in a folder named
    /// after it, by default), unpack it off the UI thread and open it.
    fn unpack(&mut self, archive: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let suggested = archive::default_destination(&archive);
        let folder = suggested.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let name = suggested.file_name().map(|n| n.to_string_lossy().into_owned());
        let dest = cx.prompt_for_new_path(&folder, name.as_deref());
        cx.spawn_in(window, async move |this, cx| {
            let dest = match dest.await {
                Ok(Ok(Some(dest))) => dest,
                Ok(Err(e)) => {
                    this.update(cx, |this, cx| this.show_error(format!("Couldn't ask where to unpack: {e}"), cx)).ok();
                    return;
                }
                _ => return,
            };
            let file = archive.file_name().map_or_else(|| archive.display().to_string(), |n| n.to_string_lossy().into_owned());
            let task = cx.background_spawn(async move { archive::unpack(&archive, &dest) });
            let result = task.await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(root) => this.open_path(&root, window, cx),
                Err(e) => this.show_error(format!("Couldn't unpack {file}: {e}"), cx),
            })
            .ok();
        })
        .detach();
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

    /// On the welcome screen, or in the open project's status bar.
    fn show_error(&mut self, message: String, cx: &mut Context<Self>) {
        match &self.screen {
            Screen::Workspace(workspace) => workspace.update(cx, |ws, cx| ws.report(message.into(), cx)),
            Screen::Welcome => {
                self.error = Some(message.into());
                cx.notify();
            }
        }
    }

    fn on_open_project(&mut self, _: &OpenProject, window: &mut Window, cx: &mut Context<Self>) {
        // An archive too, where the system's dialog can offer files and
        // folders at once (not the Linux portal's: Open project archive…).
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: cx.can_select_mixed_files_and_dirs(),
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

    fn on_open_archive(&mut self, _: &OpenArchive, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open project archive".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            this.update_in(cx, |this, window, cx| {
                if is_archive(&path) {
                    this.unpack(path, window, cx);
                } else {
                    let name = path.file_name().unwrap_or_default().display().to_string();
                    this.show_error(format!("{name} isn't a project archive (a .longhand file)."), cx);
                }
            })
            .ok();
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
                    )
                    .child(
                        Button::new("open-archive")
                            .ghost()
                            .label("Open project archive…")
                            .tooltip(crate::keys::tooltip("Unpack a .longhand file into a folder and open it", &OpenArchive, cx))
                            .on_click(|_, window, cx| window.dispatch_action(OpenArchive.boxed_clone(), cx)),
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
            .on_action(cx.listener(Self::on_open_archive))
            .on_action(cx.listener(Self::on_new_project))
            .on_action(|_: &crate::theme::Themes, window, cx| crate::theme::open_picker(window, cx))
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(body)
    }
}

/// A `.longhand` project archive, to unpack rather than open.
fn is_archive(path: &Path) -> bool {
    path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case(archive::EXTENSION))
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::{LonghandApp, Screen, is_archive};

    #[test]
    fn archives_are_longhand_files() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("Harbour.longhand");
        std::fs::write(&archive, "PK").unwrap();
        assert!(is_archive(&archive));
        let upper = dir.path().join("Harbour.LONGHAND");
        std::fs::write(&upper, "PK").unwrap();
        assert!(is_archive(&upper));
        // A folder named so is a project folder, and other files aren't archives.
        let folder = dir.path().join("Odd.longhand");
        std::fs::create_dir(&folder).unwrap();
        assert!(!is_archive(&folder));
        assert!(!is_archive(&dir.path().join("Missing.longhand")));
        let toml = dir.path().join("longhand.toml");
        std::fs::write(&toml, "").unwrap();
        assert!(!is_archive(&toml));
    }

    #[gpui::test]
    fn opening_an_archive_asks_where_to_unpack_it(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::init_with(crate::config::Config::default(), None, cx);
        });
        let dir = tempfile::tempdir().unwrap();
        // Not a real archive: unpacking it fails, before archives are built
        // and after.
        let archive = dir.path().join("Harbour.longhand");
        std::fs::write(&archive, "not a zip file").unwrap();
        let (app, cx) = cx.add_window_view({
            let archive = archive.clone();
            move |window, cx| LonghandApp::new(Some(archive), window, cx)
        });
        cx.run_until_parked();
        assert!(cx.did_prompt_for_new_path(), "asks where to unpack it");
        let mut folder = None;
        cx.simulate_new_path_selection(|dir| {
            folder = Some(dir.to_path_buf());
            Some(dir.join("Harbour"))
        });
        cx.run_until_parked();
        assert_eq!(folder.as_deref(), Some(dir.path()), "beside the archive");
        app.read_with(cx, |app, _| {
            assert!(matches!(app.screen, Screen::Welcome));
            let error = app.error.as_deref().unwrap_or_default();
            assert!(error.starts_with("Couldn't unpack Harbour.longhand: "), "{error}");
        });
    }
}
