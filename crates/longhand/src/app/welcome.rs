//! The welcome screen (`docs/design/ui/README.md#the-welcome-screen`): what
//! Longhand shows until a project is open. Ways to start on the left, the
//! projects opened last in the middle, each with its words and when it was
//! open, and where to find help on the right, with keys.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::Timestamp;
use jiff::tz::TimeZone;

use super::sample::OpenSampleNovel;
use super::{LonghandApp, NewProject, OpenArchive, OpenProject, QuickStartProject};
use crate::assets::APP_ICON;
use crate::config::{Config, Launch};
use crate::recent_projects::{self, OpenRecentProject, Recent};
use crate::settings::{ConfigSource, OpenSettings, SettingsSource as _};
use crate::workspace::{Help, KeyboardReference, format_count};

actions!(
    longhand,
    [
        /// Empty the list of recent projects. The projects themselves stay.
        ClearRecentProjects,
    ]
);

/// In a narrower window the three columns are under each other.
const COLUMNS_FROM: Pixels = px(960.);
const ACTIONS_WIDTH: Pixels = px(210.);
const HELP_WIDTH: Pixels = px(220.);
const RECENT_WIDTH: Pixels = px(480.);

impl LonghandApp {
    pub(super) fn render_welcome(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = window.viewport_size().width >= COLUMNS_FROM;
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let body = div()
            .flex()
            .gap_8()
            .when(!columns, |this| this.flex_col().w(RECENT_WIDTH).max_w_full())
            .child(render_actions(&self.start_writing, cx).when(columns, |this| this.w(ACTIONS_WIDTH)))
            .child(render_recent(cx).when(columns, |this| this.w(RECENT_WIDTH)))
            .child(render_help(cx).when(columns, |this| this.w(HELP_WIDTH)));
        // Centred, and scrolled in a window too small for it.
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                v_flex()
                    .m_auto()
                    .max_w_full()
                    .p_6()
                    .gap_8()
                    .items_center()
                    .child(render_heading(cx))
                    .children(self.info.clone().map(|i| div().max_w(px(640.)).text_color(muted).child(i)))
                    .children(self.error.clone().map(|e| div().max_w(px(640.)).text_color(danger).child(e)))
                    .child(body)
                    .child(self.render_launch(cx)),
            )
            .overflow_y_scrollbar()
            .id("welcome")
    }

    /// Whether this screen shows when Longhand starts: `[startup] launch`.
    fn render_launch(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shown = cx.global::<Config>().startup.launch == Launch::Welcome;
        div().debug_selector(|| "welcome-launch".into()).child(
            Checkbox::new("welcome-launch")
                .label("Show this screen when Longhand starts")
                .tooltip("Otherwise Longhand opens the project you had open last")
                .checked(shown)
                .on_change(cx.listener(|this, shown: &bool, _, cx| this.set_launch(*shown, cx))),
        )
    }

    fn set_launch(&mut self, welcome: bool, cx: &mut Context<Self>) {
        // The default isn't written down, as in Settings.
        let value = (!welcome).then(|| toml::Value::from("last-project"));
        if let Err(e) = ConfigSource.write("startup.launch", value, cx) {
            self.show_error(e, cx);
        }
        cx.notify();
    }

    pub(super) fn on_clear_recent(&mut self, _: &ClearRecentProjects, _: &mut Window, cx: &mut Context<Self>) {
        recent_projects::clear(cx);
        cx.notify();
    }
}

fn render_heading(cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    h_flex()
        .gap_5()
        .child(
            div()
                .flex_none()
                .size(px(72.))
                .rounded_xl()
                .bg(theme.primary)
                .text_color(theme.primary_foreground)
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::empty().path(APP_ICON).size(px(40.))),
        )
        .child(
            v_flex()
                .gap_0p5()
                .child(div().text_2xl().font_semibold().child("Welcome to Longhand"))
                .child(div().text_color(theme.muted_foreground).child("Write a novel: scenes, chapters and a Codex"))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(format!("Version {}", crate::about::version())),
                ),
        )
}

/// Ways to start: buttons that run commands.
fn render_actions(start: &FocusHandle, cx: &mut Context<LonghandApp>) -> Div {
    let button = |id: &'static str, label: &'static str, tip: &str, action: &dyn Action| {
        let run = action.boxed_clone();
        Button::new(id)
            .debug_selector(move || id.to_owned())
            .label(label)
            .tooltip(crate::keys::tooltip(tip, action, cx))
            .on_click(move |_, window, cx| window.dispatch_action(run.boxed_clone(), cx))
    };
    v_flex()
        .flex_none()
        .gap_2()
        .child(h_flex().h(px(22.)).font_semibold().child("New project"))
        .child(
            button(
                "quick-start-project",
                "Start writing…",
                "Create a blank novel and open the first scene",
                &QuickStartProject,
            )
            .track_focus(start)
            .primary(),
        )
        .child(button(
            "new-project",
            "Customize project…",
            "Choose a name, location, structure and starting Codex",
            &NewProject,
        ))
        .child(
            Button::new("welcome-import")
                .debug_selector(|| "welcome-import".into())
                .label("Import…")
                .tooltip("Start a project from a manuscript or Scrivener project")
                .on_click(cx.listener(|this, _, window, cx| this.show_import_options(window, cx))),
        )
        .child(div().mt_3().font_semibold().child("Open"))
        .child(button("open-project", "Open project…", "Choose a .longhand project folder", &OpenProject))
        .child(button(
            "open-archive",
            "Open project archive…",
            "Unpack a .longhand.zip file into a folder and open it",
            &OpenArchive,
        ))
        .child(div().debug_selector(|| "open-sample".into()).child(
            button(
                "open-sample",
                "Open the sample novel",
                "A novel under way, to look around in and change as you like",
                &OpenSampleNovel,
            )
            .w_full(),
        ))
}

/// The projects opened last, in a box; a click opens one.
fn render_recent(cx: &App) -> Div {
    let theme = cx.theme();
    let projects = recent_projects::entries(cx);
    let empty = projects.is_empty();
    let heading = h_flex().h(px(22.)).justify_between().child(div().font_semibold().child("Recent projects")).when(
        !empty,
        |this| {
            this.child(
                div().debug_selector(|| "clear-recent".into()).child(
                    Button::new("clear-recent")
                        .ghost()
                        .xsmall()
                        .label("Clear list")
                        .tooltip("Forget these projects. Their folders stay where they are")
                        .on_click(|_, window, cx| window.dispatch_action(ClearRecentProjects.boxed_clone(), cx)),
                ),
            )
        },
    );
    let list = v_flex().min_h(px(220.)).max_h(px(380.)).p_1().pr_3();
    let list = if empty {
        list.items_center()
            .justify_center()
            .gap_1()
            .text_color(theme.muted_foreground)
            .child("No recent projects")
    } else {
        let now = Timestamp::now();
        let tz = TimeZone::system();
        list.children(projects.into_iter().enumerate().map(|(ix, recent)| render_project(ix, recent, now, &tz, cx)))
    };
    let list = div()
        .border_1()
        .border_color(theme.border)
        .rounded_lg()
        .overflow_hidden()
        .child(list.overflow_y_scrollbar().id("recent-projects"));
    v_flex().min_w_0().gap_2().child(heading).child(list)
}

/// One recent project: its title, words and when it was open last, over
/// where it is.
fn render_project(ix: usize, recent: Recent, now: Timestamp, tz: &TimeZone, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let (muted, hover, ring) = (theme.muted_foreground, theme.list_hover, theme.ring);
    let shown = recent_projects::display_path(&recent.path);
    let words = recent.words.map(|n| format!("{} {}", format_count(n), if n == 1 { "word" } else { "words" }));
    let opened = recent.opened().map(|then| recent_projects::when(then, now, tz));
    let details = words.into_iter().chain(opened).collect::<Vec<_>>().join(" · ");
    let name = recent.name();
    let path = recent.path;
    v_flex()
        .id(("recent-project", ix))
        .debug_selector(move || format!("recent-project-{ix}"))
        .flex_none()
        .px_2()
        .py_1p5()
        .rounded_md()
        // Transparent until the keyboard is on it, so the row doesn't move.
        .border_1()
        .border_color(transparent_black())
        .tab_index(0)
        .focus_visible(move |style| style.border_color(ring))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .tooltip(crate::keys::tip(format!("Open {shown}")))
        .child(
            h_flex()
                .gap_3()
                .child(div().flex_1().min_w_0().truncate().font_medium().child(name))
                .child(div().flex_none().text_xs().text_color(muted).child(details)),
        )
        .child(div().truncate().text_xs().text_color(muted).child(shown))
        .on_click(move |_, window, cx| {
            window.dispatch_action(OpenRecentProject { path: path.clone() }.boxed_clone(), cx)
        })
}

/// Where to find help, and every command: quiet desktop actions, each with
/// its key in the active keymap.
fn render_help(cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    let item = |id: &'static str, label: &'static str, action: &dyn Action| {
        let run = action.boxed_clone();
        h_flex()
            .justify_between()
            .items_center()
            .gap_2()
            .child(
                Button::new(id)
                    .debug_selector(move || id.to_owned())
                    .ghost()
                    .small()
                    .compact()
                    .label(label)
                    .on_click(move |_, window, cx| window.dispatch_action(run.boxed_clone(), cx)),
            )
            .children(
                crate::keys::keys(action, cx).map(|keys| div().flex_none().text_xs().text_color(muted).child(keys)),
            )
    };
    v_flex()
        .flex_none()
        .gap_1()
        .child(h_flex().h(px(22.)).mb_1().child(div().font_semibold().child("Help")))
        .child(item("help-start", "Getting started", &Help))
        .child(item("help-search", "Search the manual…", &crate::picker::Manual))
        .child(item("help-keyboard", "Keyboard reference", &KeyboardReference))
        .child(item("help-commands", "Command palette…", &crate::picker::Commands))
        .child(item("welcome-theme", "Choose theme…", &crate::theme::Themes))
        .child(item("help-settings", "Settings…", &OpenSettings))
        .child(item("help-about", "About Longhand…", &crate::about::About))
}

#[cfg(test)]
mod tests;
