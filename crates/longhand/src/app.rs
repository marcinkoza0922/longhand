//! The window's root view: a welcome screen until a project is open, then the
//! workspace.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Project;
use longhand_core::export::archive;

use crate::config::{self, Config, ConfigDir, Preset};
use crate::keymap;
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

mod leave;
mod menu_bar;
mod projects;
mod scrivener;
mod welcome_manual;
mod welcome_settings;

actions!(
    longhand,
    [
        NewProject,
        OpenProject,
        /// Unpack a `.longhand` project archive into a folder and open it.
        OpenArchive,
        /// Make a new project from a Scrivener project (`.scriv`).
        ImportScrivener,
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
    if let Some(problem) = &problem {
        eprintln!("longhand: config: {problem}");
    }
    cx.set_global(crate::recent_projects::RecentProjects::load(crate::recent_projects::default_file()));
    init_with(config, dir, cx);
    cx.set_global(WatchFiles);
    crate::settings::start(problem, cx);
}

/// Files on disk are watched for changes (`config.toml`, a project's
/// folder): set by the app, not in tests, whose deterministic executor
/// fails when a watcher's thread wakes.
pub struct WatchFiles;

impl Global for WatchFiles {}

/// Set up the app with the given configuration, read from `config_dir`.
/// Tests pass the defaults and no directory, so the developer's own config
/// can't leak in and nothing is written.
pub fn init_with(config: Config, config_dir: Option<PathBuf>, cx: &mut App) {
    cx.set_global(config);
    let user_keymap = config_dir.as_ref().map(|d| d.join("keymap.toml"));
    cx.set_global(ConfigDir(config_dir.clone()));
    crate::theme::init(config_dir.as_deref(), cx);
    // Tests keep no recent projects on disk.
    if !cx.has_global::<crate::recent_projects::RecentProjects>() {
        cx.set_global(crate::recent_projects::RecentProjects::default());
    }
    crate::menus::init(cx);
    crate::settings::init(cx);
    cx.on_action(|_: &UseStandardKeymap, cx| use_preset(Preset::Standard, cx));
    cx.on_action(|_: &UseHelixKeymap, cx| use_preset(Preset::Helix, cx));
    cx.on_action(|_: &UseVimKeymap, cx| use_preset(Preset::Vim, cx));
    cx.on_action(|_: &ReloadKeymaps, cx| {
        if let Some(dir) = cx.global::<ConfigDir>().0.clone() {
            let problem = match config::load(Some(&dir)) {
                (config, None) => {
                    cx.set_global(config);
                    None
                }
                (_, Some(problem)) => {
                    eprintln!("longhand: config: {problem}");
                    Some(problem)
                }
            };
            crate::settings::set_problem(problem, cx);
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

/// Commands outside `longhand::` that work on the welcome screen too, for
/// its palette.
const WELCOME_COMMANDS: &[&str] = &[
    "picker::Themes",
    "workspace::OpenSettings",
    "workspace::Help",
    "workspace::OpenManual",
    "picker::Manual",
    "workspace::KeyboardReference",
];

/// The welcome screen's key context, for the keys that only apply there
/// (the command palette, Search the manual, Escape out of the manual).
pub const WELCOME_CONTEXT: &str = "Welcome";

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
    /// On the welcome screen, a report that isn't an error ("Reading
    /// Harbour.scriv…").
    info: Option<SharedString>,
    /// The Scrivener preview, while it's open.
    scrivener_preview: Option<WeakEntity<crate::import::ScrivenerPreview>>,
    /// Settings, shown in place of the welcome content (`welcome_settings`).
    settings: Option<(Entity<crate::settings::SettingsView>, Subscription)>,
    /// The manual, shown in place of the welcome content, over Settings if
    /// it was opened from there (`welcome_manual`).
    manual: Option<Entity<crate::manual::view::ManualView>>,
    /// Where an opened project's UI state is kept: in the writer's state
    /// folder, or nowhere in tests.
    ui_state: fn(uuid::Uuid) -> UiStateStore,
    focus: FocusHandle,
    /// The menu bar above the screen (`menu_bar`).
    menu_bar: Entity<AppMenuBar>,
    /// Alt is down, and nothing else has been pressed since.
    lone_alt: bool,
    /// Follows the system's light or dark appearance (`[theme]`).
    _appearance: Subscription,
    /// Rebuilds the menus when what they are built from changes.
    _menus: Vec<Subscription>,
}

impl LonghandApp {
    pub fn new(path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The window knows the appearance better than the app does on Linux.
        crate::theme::appearance_changed(window.appearance(), cx);
        let appearance =
            cx.observe_window_appearance(window, |_, window, cx| crate::theme::appearance_changed(window.appearance(), cx));
        Self::ask_before_closing(window, cx);
        let mut menus = Self::observe_menus(cx);
        // Alt held while switching windows isn't Alt alone, and its release
        // may never arrive: stop underlining the menus' letters.
        menus.push(cx.observe_window_activation(window, |this, _, cx| {
            this.not_lone_alt();
            this.menu_bar.update(cx, |bar, cx| bar.set_alt_held(false, cx));
        }));
        let mut this = Self {
            screen: Screen::Welcome,
            error: None,
            info: None,
            scrivener_preview: None,
            settings: None,
            manual: None,
            ui_state: UiStateStore::for_project,
            focus: cx.focus_handle(),
            menu_bar: AppMenuBar::new(cx),
            lone_alt: false,
            _appearance: appearance,
            _menus: menus,
        };
        this.rebuild_menus(cx);
        match path.or_else(|| projects::launch_project(cx)) {
            Some(path) => this.open_path(&path, window, cx),
            None => {
                this.focus.focus(window, cx);
                crate::env_keys::press(window, cx);
            }
        }
        this.import_from_env(window, cx);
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
        if !self.save_to_leave(cx) {
            let show = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| this.show_project(project, window, cx);
            return self.ask_to_leave(show, window, cx);
        }
        if let Screen::Workspace(old) = &self.screen {
            old.update(cx, |ws, cx| ws.shutdown(cx));
        }
        window.set_window_title(&format!("{} — Longhand", project.title()));
        crate::recent_projects::add(project.root(), cx);
        let store = (self.ui_state)(project.manifest.id);
        let workspace = cx.new(|cx| Workspace::new(project, store, window, cx));
        self.screen = Screen::Workspace(workspace);
        self.settings = None;
        self.manual = None;
        self.error = None;
        self.info = None;
        self.rebuild_menus(cx);
        cx.notify();
    }

    /// On the welcome screen, or in the open project's status bar.
    fn show_error(&mut self, message: String, cx: &mut Context<Self>) {
        match &self.screen {
            Screen::Workspace(workspace) => workspace.update(cx, |ws, cx| ws.report(message.into(), cx)),
            Screen::Welcome => {
                self.error = Some(message.into());
                self.info = None;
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

    // ---- The welcome screen's palette ---------------------------------------

    /// The command palette on the welcome screen: the commands that work
    /// there. In a project, the workspace's palette has every command.
    fn on_commands(&mut self, _: &crate::picker::Commands, window: &mut Window, cx: &mut Context<Self>) {
        let commands: Vec<_> = crate::commands::all(cx)
            .into_iter()
            .filter(|c| c.name.starts_with("longhand::") || WELCOME_COMMANDS.contains(&c.name))
            // Not Close Project, with no project to close.
            .filter(|c| window.is_action_available(c.action.as_ref(), cx))
            .collect();
        let focus = self.focus.clone();
        let items = commands
            .iter()
            .map(|c| {
                let binding = window.highest_precedence_binding_for_action_in(c.action.as_ref(), &focus);
                crate::picker::PickerItem::new(c.title.clone())
                    .keys(binding.as_ref().map(crate::picker::format_binding))
                    .aliases(c.aliases)
                    .keywords(c.keywords.iter().copied())
            })
            .collect();
        crate::picker::Picker::open(
            "Run a command…",
            items,
            move |ix, window, cx| {
                if let Some(command) = commands.get(ix) {
                    window.dispatch_action(command.action.boxed_clone(), cx);
                }
            },
            window,
            cx,
        );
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
                    )
                    .child(
                        Button::new("import-scrivener")
                            .ghost()
                            .label("Import Scrivener project…")
                            .tooltip(crate::keys::tooltip(
                                "Make a new project from a Scrivener project (.scriv)",
                                &ImportScrivener,
                                cx,
                            ))
                            .on_click(|_, window, cx| window.dispatch_action(ImportScrivener.boxed_clone(), cx)),
                    ),
            )
            .children(self.render_recent(cx))
            .child(div().text_sm().text_color(theme.muted_foreground).child(welcome_hint(cx)))
            .children(self.info.clone().map(|i| div().max_w(px(640.)).text_color(theme.muted_foreground).child(i)))
            .children(self.error.clone().map(|e| div().max_w(px(640.)).text_color(theme.danger).child(e)))
    }
}

impl Render for LonghandApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.screen {
            Screen::Welcome => match (&self.manual, &self.settings) {
                (Some(manual), settings) => welcome_manual::render(manual, settings.is_some(), cx),
                (None, Some((settings, _))) => welcome_settings::render(settings, cx),
                (None, None) => self.render_welcome(cx).into_any_element(),
            },
            Screen::Workspace(ws) => ws.clone().into_any_element(),
        };
        let mut context = KeyContext::default();
        context.add("Longhand");
        if matches!(self.screen, Screen::Welcome) {
            context.add(WELCOME_CONTEXT);
        }
        let project = matches!(self.screen, Screen::Workspace(_));
        div()
            .id("longhand")
            .track_focus(&self.focus)
            .key_context(context)
            .on_action(cx.listener(Self::on_focus_menu_bar))
            .on_action(cx.listener(Self::on_open_menu))
            .on_action(cx.listener(Self::on_open_recent))
            .on_action(cx.listener(Self::on_open_recent_project))
            .on_action(cx.listener(Self::on_about))
            .on_action(cx.listener(Self::on_quit))
            .when(project, |root| root.on_action(cx.listener(Self::on_close_project)))
            .when(!project, |root| {
                root.on_action(cx.listener(Self::on_welcome_help))
                    .on_action(cx.listener(Self::on_welcome_open_manual))
                    .on_action(cx.listener(Self::on_welcome_keyboard_reference))
                    .on_action(cx.listener(Self::on_welcome_pick_manual))
            })
            .when(self.manual.is_some(), |root| root.on_action(cx.listener(Self::on_close_manual)))
            .on_modifiers_changed(cx.listener(Self::on_modifiers_changed))
            .capture_key_down(cx.listener(|this, _: &KeyDownEvent, _, _| this.not_lone_alt()))
            .capture_any_mouse_down(cx.listener(|this, _: &MouseDownEvent, _, _| this.not_lone_alt()))
            .on_action(cx.listener(Self::on_open_project))
            .on_action(cx.listener(Self::on_open_archive))
            .on_action(cx.listener(Self::on_import_scrivener))
            .on_action(cx.listener(Self::on_commands))
            .on_action(cx.listener(Self::on_new_project))
            .on_action(cx.listener(Self::on_open_settings))
            .on_action(|_: &crate::theme::Themes, window, cx| crate::theme::open_picker(window, cx))
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .children(self.render_menu_bar(cx))
            .child(v_flex().flex_1().min_h_0().w_full().child(body))
    }
}

/// Under the welcome screen's buttons: where to find help and every command,
/// with the active keymap's keys.
fn welcome_hint(cx: &App) -> String {
    let help = crate::keys::keys(&crate::workspace::Help, cx).unwrap_or_else(|| "F1".into());
    let commands = crate::keys::keys(&crate::picker::Commands, cx).unwrap_or_else(|| "Ctrl+Shift+P".into());
    format!("{help} opens the manual · {commands} lists every command")
}

/// A `.longhand` project archive, to unpack rather than open.
fn is_archive(path: &Path) -> bool {
    path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case(archive::EXTENSION))
}

#[cfg(test)]
mod tests;
