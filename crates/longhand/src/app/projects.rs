//! Opening and closing projects from the menus and the welcome screen:
//! Open Recent, Close Project, and About Longhand
//! (`docs/design/ui/menus.md#smaller-additions`).

use gpui_kit::*;

use super::{LonghandApp, Screen};
use crate::config::{Config, Launch};
use crate::picker::{Picker, PickerItem};
use crate::recent_projects::{self, OpenRecent, OpenRecentProject};

actions!(
    longhand,
    [
        /// Save, and go back to the welcome screen.
        CloseProject,
    ]
);

impl LonghandApp {
    pub(super) fn on_close_project(&mut self, _: &CloseProject, window: &mut Window, cx: &mut Context<Self>) {
        if !self.save_to_leave(cx) {
            return self.ask_to_leave(|this, window, cx| this.on_close_project(&CloseProject, window, cx), window, cx);
        }
        self.leave_project(window, cx);
    }

    /// Back to the welcome screen. Edits that can't be saved are dropped.
    pub(super) fn leave_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Workspace(workspace) = &self.screen else { return };
        workspace.update(cx, |ws, cx| ws.shutdown(cx));
        self.screen = Screen::Welcome;
        self.error = None;
        self.info = None;
        window.set_window_title("Longhand");
        self.focus.focus(window, cx);
        self.rebuild_menus(cx);
        cx.notify();
    }

    pub(super) fn on_open_recent_project(
        &mut self,
        action: &OpenRecentProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_path(&action.path, window, cx);
    }

    /// The recent projects in a picker, for the keyboard and the palette.
    pub(super) fn on_open_recent(&mut self, _: &OpenRecent, window: &mut Window, cx: &mut Context<Self>) {
        let projects = recent_projects::entries(cx);
        let items = projects
            .iter()
            .map(|recent| PickerItem::new(recent.name()).detail(recent_projects::display_path(&recent.path)))
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Open a recent project…",
            items,
            move |ix, window, cx| {
                let Some(recent) = projects.get(ix) else { return };
                this.update(cx, |this, cx| this.open_path(&recent.path, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn on_about(&mut self, _: &crate::about::About, window: &mut Window, cx: &mut Context<Self>) {
        crate::about::open(window, cx);
    }
}

/// The project to open when Longhand starts without one: the last one
/// opened, if Settings › Startup asks for it (`[startup] launch`).
pub(super) fn launch_project(cx: &App) -> Option<std::path::PathBuf> {
    match cx.global::<Config>().startup.launch {
        Launch::Welcome => None,
        Launch::LastProject => recent_projects::list(cx).into_iter().next(),
    }
}
