//! Problems dialog from the status bar: configuration (`config.toml` and
//! keymaps) and unreadable project files.

use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, WindowExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::Workspace;

impl Workspace {
    /// The list of problems the status bar counts: in `config.toml` and the
    /// keymaps, and files in the project that can't be read. It follows
    /// fixes while open (Reload keymaps, a file read again).
    pub(in crate::workspace) fn open_problems(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, cx| {
            let files: Vec<(SharedString, SharedString)> = workspace
                .upgrade()
                .map(|ws| {
                    let ws = ws.read(cx);
                    let root = ws.project.root();
                    (ws.project.problems.iter())
                        .map(|p| {
                            let path = p.path.strip_prefix(root).unwrap_or(&p.path);
                            (path.display().to_string().into(), p.message.clone().into())
                        })
                        .collect()
                })
                .unwrap_or_default();
            let config = config_problems(cx);
            let config_file_broken = cx.try_global::<crate::keymap::Keymaps>().is_some_and(|k| k.config_problem.is_some());
            let reload = crate::keys::tooltip("Read config.toml and the keymaps again", &crate::app::ReloadKeymaps, cx);
            let settings = crate::keys::tooltip("Settings show what's wrong, and can start over", &crate::settings::OpenSettings, cx);
            dialog
                .title("Problems")
                .w(px(640.))
                .child(render_problems(&config, &files, cx))
                .footer(
                    DialogFooter::new()
                        .when(files.iter().any(|(path, _)| path.as_ref() == "AGENTS.md"), |this| {
                            this.child(
                                Button::new("problems-agents")
                                    .label("Agent instructions…")
                                    .tooltip("Inspect the markers and retry refresh")
                                    .on_click(|_, window, cx| {
                                        window.close_dialog(cx);
                                        window.dispatch_action(super::super::editorial::OpenAgentInstructions.boxed_clone(), cx);
                                    }),
                            )
                        })
                        .when(config_file_broken, |this| {
                            this.child(
                                Button::new("problems-settings")
                                    .label("Open Settings")
                                    .tooltip(settings)
                                    .on_click(|_, window, cx| {
                                        window.close_dialog(cx);
                                        window.dispatch_action(crate::settings::OpenSettings.boxed_clone(), cx);
                                    }),
                            )
                        })
                        .when(!config.is_empty(), |this| {
                            this.child(
                                Button::new("problems-reload")
                                    .label("Reload keymaps")
                                    .tooltip(reload)
                                    .on_click(|_, window, cx| {
                                        window.dispatch_action(crate::app::ReloadKeymaps.boxed_clone(), cx);
                                    }),
                            )
                        })
                        .child(DialogClose::new().trigger(|button| button.label("Close"))),
                )
        });
    }
}

/// What is wrong with `config.toml` and the keymap files, as last read:
/// where (the file) and what.
pub(in crate::workspace) fn config_problems(cx: &App) -> Vec<(SharedString, SharedString)> {
    let Some(keymaps) = cx.try_global::<crate::keymap::Keymaps>() else { return Vec::new() };
    // Each reads "file: what".
    (keymaps.config_problem.iter().chain(&keymaps.problems))
        .map(|p| match p.split_once(": ") {
            Some((file, message)) => (file.to_owned().into(), message.to_owned().into()),
            None => (SharedString::from("config"), p.clone().into()),
        })
        .collect()
}

/// The problems dialog's body: a group for configuration, a group for the
/// project's files, each problem with its file.
fn render_problems(
    config: &[(SharedString, SharedString)],
    files: &[(SharedString, SharedString)],
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let group = |title: &'static str, note: &'static str, rows: &[(SharedString, SharedString)]| {
        v_flex()
            .gap_1()
            .child(div().font_semibold().child(title))
            .child(div().text_sm().text_color(muted).child(note))
            .children(rows.iter().map(|(file, message)| {
                v_flex()
                    .py_1()
                    .child(div().text_sm().text_color(muted).child(file.clone()))
                    .child(div().text_sm().child(message.clone()))
            }))
    };
    v_flex()
        .debug_selector(|| "problems-list".into())
        .gap_4()
        .when(config.is_empty() && files.is_empty(), |this| this.child("No problems."))
        .when(!config.is_empty(), |this| {
            this.child(group(
                "Configuration",
                "A problem in config.toml is shown in Settings too. A keymap line that can't be used is skipped; the rest applies.",
                config,
            ))
        })
        .when(!files.is_empty(), |this| {
            this.child(group(
                "Project files",
                "Longhand leaves these files as they are. Fix one with another program and Longhand reads it again.",
                files,
            ))
        })
}
