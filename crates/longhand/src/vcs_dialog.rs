//! The Version control settings dialog
//! (`docs/design/version-control/milestone-9.md#remotes`): the remote, pushing
//! after each commit, and the size limits on what is committed.
//!
//! Without `git`, the remote's fields are disabled and the dialog says why;
//! the limits work either way.

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::manifest::Versioning;

/// What the dialog starts from.
pub struct VcsInit {
    /// `git` can be run.
    pub git: bool,
    pub remote: Option<String>,
    pub versioning: Versioning,
}

/// What the writer chose.
#[derive(Debug, Clone, PartialEq)]
pub struct VcsChoice {
    /// `None` without git: leave the remote as it is.
    pub remote: Option<Option<String>>,
    pub versioning: Versioning,
}

pub struct VcsDialog {
    git: bool,
    remote: Entity<InputState>,
    auto_push: bool,
    max_file: Entity<InputState>,
    max_binaries: Entity<InputState>,
    versioning: Versioning,
    focus: FocusHandle,
}

impl VcsDialog {
    pub fn new(init: VcsInit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let remote = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("git@github.com:me/novel.git")
                .default_value(init.remote.unwrap_or_default())
        });
        let number = |value: f64, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).default_value(format_mb(value)))
        };
        let max_file = number(init.versioning.max_file_mb, window, cx);
        let max_binaries = number(init.versioning.max_binaries_mb, window, cx);
        Self {
            git: init.git,
            remote,
            auto_push: init.versioning.auto_push,
            max_file,
            max_binaries,
            versioning: init.versioning,
            focus: cx.focus_handle(),
        }
    }

    /// Where the keyboard starts: the remote, or the first limit without git.
    pub fn first_field(&self, cx: &App) -> FocusHandle {
        if self.git { self.remote.focus_handle(cx) } else { self.max_file.focus_handle(cx) }
    }

    /// The choices, or what's wrong with them.
    pub fn choice(&self, cx: &App) -> Result<VcsChoice, String> {
        let limit = |input: &Entity<InputState>, what: &str| -> Result<f64, String> {
            let text = input.read(cx).value();
            match text.trim().parse::<f64>() {
                Ok(mb) if mb.is_finite() && mb > 0. => Ok(mb),
                Ok(_) | Err(_) => Err(format!("{what} must be a number of megabytes above 0, not “{}”.", text.trim())),
            }
        };
        let versioning = Versioning {
            max_file_mb: limit(&self.max_file, "The largest file")?,
            max_binaries_mb: limit(&self.max_binaries, "All binary files")?,
            auto_push: self.auto_push,
            ..self.versioning.clone()
        };
        let remote = self.git.then(|| {
            let url = self.remote.read(cx).value().trim().to_owned();
            (!url.is_empty()).then_some(url)
        });
        Ok(VcsChoice { remote, versioning })
    }
}

/// `10` rather than `10.0`.
fn format_mb(mb: f64) -> String {
    let text = format!("{mb}");
    text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
}

impl Focusable for VcsDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for VcsDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, warning) = (theme.muted_foreground, theme.warning);
        let heading = |text: &'static str| div().text_xs().font_semibold().text_color(muted).child(text.to_uppercase());
        let note = |text: &'static str| div().text_xs().text_color(muted).child(text);
        let row = |label: &'static str, input: &Entity<InputState>| {
            h_flex()
                .gap_2()
                .child(div().w(px(160.)).flex_none().text_sm().child(label))
                .child(div().w(px(90.)).child(Input::new(input).small()))
                .child(div().text_sm().text_color(muted).child("MB"))
        };
        let remote = v_flex()
            .gap_1p5()
            .child(heading("Remote"))
            .child(Input::new(&self.remote).small().disabled(!self.git))
            .child(if self.git {
                note("Where Push sends the project: an SSH or HTTPS URL, or a folder. Empty for none. It is the \
                      repository's origin, so git sees it too.")
            } else {
                div()
                    .text_xs()
                    .text_color(warning)
                    .child("Remotes need git, which isn't installed. Install git to push the project to a remote.")
            })
            .child(
                Checkbox::new("vcs-auto-push")
                    .label("Push after each commit")
                    .checked(self.auto_push)
                    .disabled(!self.git)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.auto_push = *checked;
                        cx.notify();
                    })),
            );
        let limits = v_flex()
            .gap_1p5()
            .child(heading("Size limits"))
            .child(row("Largest file", &self.max_file))
            .child(row("All binary files", &self.max_binaries))
            .child(note(
                "Files over a limit are held back from commits until you choose what to do with them (Large files…), \
                 because a large file stays in the history for good once committed.",
            ));
        v_flex().id("vcs-dialog").track_focus(&self.focus).gap_4().child(remote).child(limits)
    }
}
