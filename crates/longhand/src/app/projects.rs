//! Opening and closing projects from the menus and the welcome screen:
//! Open Recent, Close Project, and About Longhand
//! (`docs/design/ui/menus.md#smaller-additions`).

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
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
        let projects = recent_projects::list(cx);
        let items = projects
            .iter()
            .map(|path| PickerItem::new(recent_projects::name(path)).detail(recent_projects::display_path(path)))
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Open a recent project…",
            items,
            move |ix, window, cx| {
                let Some(path) = projects.get(ix).cloned() else { return };
                this.update(cx, |this, cx| this.open_path(&path, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    /// The welcome screen's list of recent projects; a click opens one.
    pub(super) fn render_recent(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let projects = recent_projects::list(cx);
        if projects.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let (muted, hover) = (theme.muted_foreground, theme.list_hover);
        let rows = projects.into_iter().enumerate().map(move |(ix, path)| {
            let shown = recent_projects::display_path(&path);
            let tip = crate::keys::tip(format!("Open {shown}"));
            h_flex()
                .id(("recent-project", ix))
                .gap_2()
                .px_2()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .tooltip(tip)
                .child(div().flex_none().child(recent_projects::name(&path)))
                .child(div().min_w_0().truncate().text_sm().text_color(muted).child(shown))
                .on_click(move |_, window, cx| {
                    window.dispatch_action(OpenRecentProject { path: path.clone() }.boxed_clone(), cx);
                })
        });
        Some(
            v_flex()
                .w(px(480.))
                .max_w_full()
                .gap_0p5()
                .child(div().px_2().text_sm().text_color(muted).child("Recent projects"))
                .children(rows),
        )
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
