//! A calendar's TOML in the code editor (`docs/design.md` §8, "In the app
//! (milestone 6)", "Record sheets"), with what's wrong or a preview beside
//! it ([`preview`]). Saved only while it's a valid calendar, as typed
//! (comments and layout stay). The built-in Gregorian calendar, which has
//! no file, is shown read-only.
//!
//! Keyboard: `calendar_editor::GoToProblem` puts the cursor where the
//! parser found the problem.

use std::collections::BTreeMap;

use gpui_kit::component::input::{Editor, EditorState, InputEvent};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::Calendar;
use longhand_core::story::calendar::CALENDARS_DIR;
use longhand_core::{Project, Slug};

use super::StoryEvent;

mod preview;

pub use preview::{Preview, Problem};

pub const CONTEXT: &str = "CalendarEditor";

/// Width of the preview beside the text.
const PANEL_WIDTH: f32 = 340.;

actions!(
    calendar_editor,
    [
        /// Put the cursor where the calendar's problem is.
        GoToProblem,
    ]
);

pub struct CalendarEditor {
    id: Slug,
    state: Entity<EditorState>,
    /// The built-in Gregorian, which has no file.
    read_only: bool,
    /// The project's other calendars, to place this one on the tick line.
    others: BTreeMap<Slug, Calendar>,
    /// The project's default calendar (`longhand.toml`).
    default: Option<Slug>,
    preview: Result<Preview, Problem>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<StoryEvent> for CalendarEditor {}

impl CalendarEditor {
    /// `text` is the calendar file's text; for the built-in Gregorian (no
    /// file), its built-in text, shown read-only.
    pub fn new(id: Slug, text: String, project: &Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let read_only = project.calendar_text(&id).is_none();
        let state = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language("toml")
                .line_number(true)
                .folding(false)
                .soft_wrap(true)
                .default_value(text);
            // The `Editor` element sets it on every render too.
            state.set_readonly(read_only, cx);
            state
        });
        let subscriptions = vec![cx.subscribe(&state, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.text_changed(cx);
            }
        })];
        let mut this = Self {
            id,
            state,
            read_only,
            others: BTreeMap::new(),
            default: None,
            preview: Err(Problem { message: String::new(), span: None, line: None }),
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.take_project(project);
        this.update_preview(cx);
        this
    }

    pub fn id(&self) -> &Slug {
        &self.id
    }

    /// The text as edited.
    pub fn text(&self, cx: &App) -> String {
        self.state.read(cx).value().to_string()
    }

    /// Whether the text can be saved: a project calendar whose text parses
    /// and is valid.
    pub fn can_save(&self, _cx: &App) -> bool {
        !self.read_only && self.preview.is_ok()
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// The preview, or what's wrong.
    pub fn preview(&self) -> &Result<Preview, Problem> {
        &self.preview
    }

    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        self.take_project(project);
        self.update_preview(cx);
    }

    fn take_project(&mut self, project: &Project) {
        self.others = (project.calendars().iter())
            .filter(|(id, _)| **id != self.id && project.calendar_text(id).is_some())
            .map(|(id, calendar)| (id.clone(), calendar.clone()))
            .collect();
        self.default = project.manifest.timeline.calendar.clone();
    }

    fn update_preview(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        self.preview = preview::preview(&self.id, &text, &self.others, self.default.as_ref());
        cx.notify();
    }

    fn text_changed(&mut self, cx: &mut Context<Self>) {
        self.update_preview(cx);
        if !self.read_only {
            cx.emit(StoryEvent::Changed);
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |state, cx| state.focus(window, cx));
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx) || self.state.read(cx).focus_handle(cx).contains_focused(window, cx)
    }

    fn on_go_to_problem(&mut self, _: &GoToProblem, window: &mut Window, cx: &mut Context<Self>) {
        let Err(Problem { span: Some(span), .. }) = &self.preview else { return };
        let at = span.start..span.start;
        self.state.update(cx, |state, cx| {
            state.set_selected_range(at, cx);
            state.focus(window, cx);
        });
    }

    // ---- Rendering ------------------------------------------------------

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let default = self.default.as_ref().map_or(self.id.as_str() == "gregorian", |d| d == &self.id);
        let note = if self.read_only {
            Some(format!(
                "Built in, so read-only. A file {CALENDARS_DIR}/{}.toml would replace it (New calendar…, then \
                 Change ID…).",
                self.id
            ))
        } else if self.preview.is_err() {
            Some("Not saved while it has a problem: the file keeps its last valid text.".to_owned())
        } else {
            None
        };
        v_flex()
            .gap_1()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .gap_2()
                    .items_baseline()
                    .child(div().text_xl().font_semibold().child(match &self.preview {
                        Ok(p) => p.name.clone(),
                        Err(_) => self.id.to_string(),
                    }))
                    .child(div().text_xs().text_color(theme.foreground).child("Calendar"))
                    .child(div().text_xs().text_color(muted).child(self.id.to_string()))
                    .when(!self.read_only, |this| {
                        this.child(div().text_xs().text_color(muted).child(format!("{CALENDARS_DIR}/{}.toml", self.id)))
                    })
                    .when(default, |this| this.child(div().text_xs().text_color(muted).child("Default calendar"))),
            )
            .children(note.map(|note| {
                let color = if self.read_only { muted } else { theme.danger };
                div().text_xs().text_color(color).child(note)
            }))
    }

    fn render_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, danger, warning) = (theme.muted_foreground, theme.danger, theme.warning);
        let heading = |text: &'static str| div().pt_2().text_xs().font_semibold().text_color(muted).child(text);
        let body = match &self.preview {
            Err(problem) => v_flex()
                .gap_1()
                .child(heading("WHAT'S WRONG"))
                .children(problem.line.map(|line| div().text_sm().child(format!("Line {line}"))))
                .child(
                    div()
                        .text_sm()
                        .text_color(danger)
                        .font_family(theme.mono_font_family.clone())
                        .child(problem.message.clone()),
                ),
            Ok(preview) => {
                let months = preview.months.iter().enumerate().map(|(n, (name, days, leap))| {
                    h_flex()
                        .gap_2()
                        .text_sm()
                        .child(div().w(px(24.)).text_color(muted).child(format!("{}", n + 1)))
                        .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                        .child(div().child(format!("{days}")))
                        .child(div().w(px(32.)).text_color(muted).child(if *leap > 0 {
                            format!("+{leap}")
                        } else {
                            String::new()
                        }))
                });
                v_flex()
                    .gap_1()
                    .children(preview.warnings.iter().map(|w| div().text_sm().text_color(warning).child(w.clone())))
                    .child(heading("MONTHS"))
                    .children(months)
                    .child(heading("YEAR"))
                    .child(div().text_sm().child(preview.year.clone()))
                    .children(preview.leap.clone().map(|leap| div().text_sm().child(leap)))
                    .child(div().text_sm().child(preview.day.clone()))
                    .children(
                        preview
                            .weekdays
                            .clone()
                            .map(|w| v_flex().child(heading("WEEK")).child(div().text_sm().child(w))),
                    )
                    .child(heading("ON THE TIME LINE"))
                    .children(preview.placement.iter().map(|p| div().text_sm().child(p.clone())))
            }
        };
        div()
            .id("calendar-preview")
            .w(px(PANEL_WIDTH))
            .flex_none()
            .h_full()
            .border_l_1()
            .border_color(theme.border)
            .child(div().px_3().pb_3().child(body))
            .overflow_y_scrollbar()
    }
}

impl Focusable for CalendarEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CalendarEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mono = cx.theme().mono_font_family.clone();
        let editor = Editor::new(&self.state)
            .readonly(self.read_only)
            .appearance(false)
            .bordered(false)
            .h_full()
            .font_family(mono)
            .text_sm();
        v_flex()
            .id("calendar-editor")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(Self::on_go_to_problem))
            .child(self.render_header(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(div().flex_1().min_w_0().h_full().child(editor))
                    .child(self.render_panel(cx)),
            )
    }
}

#[cfg(test)]
mod tests;
