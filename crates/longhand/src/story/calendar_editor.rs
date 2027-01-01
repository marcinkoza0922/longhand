//! The graphical & TOML calendar editor (`docs/design/ui/views/record-sheets.md`):
//! edit a fictional calendar's day length, weeks, months, leap rule, syncing,
//! and important dates/festivals visually — or browse and sync real-world
//! historical/lunar calendars — with an interactive Date Converter & preview
//! sidebar and a TOML source mode.
//!
//! Saved only while valid. The built-in Gregorian calendar, which has no file
//! yet, opens read-only with a button to create an editable project copy.

use std::collections::BTreeMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState, InputEvent};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::Calendar;
use longhand_core::story::calendar::CALENDARS_DIR;
use longhand_core::{Project, Slug};

use super::StoryEvent;

mod actions;
mod converter;
mod preview;
mod render_holidays;
mod render_visual;
mod visual;
mod visual_build;

pub use preview::{Preview, Problem};

use converter::DateConverter;
use visual::VisualState;

pub const CONTEXT: &str = "CalendarEditor";

/// The converter and a form with room for the month controls, in rem.
const PANEL_WIDTH: f32 = 21.;
const FORM_WIDTH: f32 = 35.;

actions!(
    calendar_editor,
    [
        /// Put the cursor where the calendar's problem is (switches to TOML mode).
        GoToProblem,
    ]
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    Visual,
    Toml,
}

pub struct CalendarEditor {
    id: Slug,
    pub(crate) reflow: crate::page::reflow::Reflow,
    width: Pixels,
    mode: EditorMode,
    state: Entity<EditorState>,
    visual: VisualState,
    converter: DateConverter,
    /// Guards against circular updates between `visual` and `state`.
    syncing: bool,
    /// The built-in Gregorian, which has no file yet.
    read_only: bool,
    /// The project's other calendars, to place and sync this one.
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
        let parsed = Calendar::parse(&text).ok().map(|mut c| {
            c.id = Some(id.clone());
            c
        });
        let mode = if parsed.is_some() { EditorMode::Visual } else { EditorMode::Toml };
        let fallback = parsed.clone().unwrap_or_else(|| project.calendars().default_calendar().clone());
        let state = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language("toml")
                .line_number(true)
                .folding(false)
                .soft_wrap(true)
                .default_value(text);
            state.set_readonly(read_only, cx);
            state
        });
        let subscriptions = vec![cx.subscribe(&state, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) && !this.syncing {
                this.toml_changed(cx);
            }
        })];

        let others: BTreeMap<Slug, Calendar> = (project.calendars().iter())
            .filter(|(other_id, _)| **other_id != id && project.calendar_text(other_id).is_some())
            .map(|(other_id, calendar)| (other_id.clone(), calendar.clone()))
            .collect();
        let visual = VisualState::from_calendar(&fallback, &others, &id, window, cx);
        let converter = DateConverter::new(fallback.effective_system(), window, cx);

        let mut this = Self {
            id,
            reflow: Default::default(),
            width: window.viewport_size().width,
            mode,
            state,
            visual,
            converter,
            syncing: false,
            read_only,
            others,
            default: project.manifest.timeline.calendar.clone(),
            preview: Err(Problem { message: String::new(), span: None, line: None }),
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.update_preview(cx);
        this
    }

    pub fn id(&self) -> &Slug {
        &self.id
    }

    pub fn mode(&self) -> EditorMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: EditorMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == mode {
            return;
        }
        if mode == EditorMode::Visual {
            let text = self.text(cx);
            if let Ok(mut cal) = Calendar::parse(&text) {
                cal.id = Some(self.id.clone());
                self.visual = VisualState::from_calendar(&cal, &self.others, &self.id, window, cx);
            } else {
                // Keep in TOML mode while invalid so the writer can fix the syntax error.
                return;
            }
        }
        self.mode = mode;
        cx.notify();
    }

    /// The text as edited (always up to date in both Visual and TOML modes).
    pub fn text(&self, cx: &App) -> String {
        self.state.read(cx).value().to_string()
    }

    /// Whether the text can be saved: a project calendar whose text parses
    /// and is valid.
    pub fn can_save(&self, _cx: &App) -> bool {
        !self.read_only && self.preview.is_ok() && self.visual.form_error.is_none()
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// The preview, or what's wrong.
    pub fn preview(&self) -> &Result<Preview, Problem> {
        &self.preview
    }

    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        self.others = (project.calendars().iter())
            .filter(|(id, _)| **id != self.id && project.calendar_text(id).is_some())
            .map(|(id, calendar)| (id.clone(), calendar.clone()))
            .collect();
        self.default = project.manifest.timeline.calendar.clone();
        self.update_preview(cx);
    }

    pub(super) fn update_preview(&mut self, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let year = self.converter.parsed_year(cx);
        self.preview = preview::preview_for_year(&self.id, &text, &self.others, self.default.as_ref(), year);
        cx.notify();
    }

    fn toml_changed(&mut self, cx: &mut Context<Self>) {
        self.visual.form_error = None;
        self.update_preview(cx);
        if !self.read_only {
            cx.emit(StoryEvent::Changed);
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        match self.mode {
            EditorMode::Visual if self.read_only => self.focus.focus(window, cx),
            EditorMode::Visual if self.visual.system.is_real_world() => {
                self.visual.epoch_label.update(cx, |s, cx| s.focus(window, cx));
            }
            EditorMode::Visual => self.visual.name.update(cx, |s, cx| s.focus(window, cx)),
            EditorMode::Toml => self.state.update(cx, |state, cx| state.focus(window, cx)),
        }
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
            || self.state.read(cx).focus_handle(cx).contains_focused(window, cx)
            || self.visual.name.read(cx).focus_handle(cx).contains_focused(window, cx)
    }

    fn on_go_to_problem(&mut self, _: &GoToProblem, window: &mut Window, cx: &mut Context<Self>) {
        let Err(Problem { span: Some(span), .. }) = &self.preview else { return };
        self.mode = EditorMode::Toml;
        let at = span.start..span.start;
        self.state.update(cx, |state, cx| {
            state.set_selected_range(at, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    // ---- Rendering ------------------------------------------------------

    fn render_header(&self, stacked: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let is_default = self.default.as_ref().map_or(self.id.as_str() == "gregorian", |d| d == &self.id);
        let kind_label = self.visual.system.kind_label();
        let note = if self.read_only {
            Some("Built in, so read-only. Create an editable copy to customize holidays or settings.".to_owned())
        } else if self.preview.is_err() || self.visual.form_error.is_some() {
            Some("Not saved while it has a problem: the file keeps its last valid text.".to_owned())
        } else {
            None
        };
        let can_switch_visual = self.preview.is_ok();
        let id_for_default = self.id.clone();
        let id_for_copy = self.id.clone();
        v_flex()
            .flex_none()
            .gap_1()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .items_center()
                    .child(div().text_xl().font_semibold().max_w_full().truncate().child(match &self.preview {
                        Ok(p) => p.name.clone(),
                        Err(_) => self.id.to_string(),
                    }))
                    .child(div().text_xs().text_color(theme.foreground).child(format!("Calendar · {kind_label}")))
                    .when(!self.read_only && !stacked, |this| {
                        this.child(div().text_xs().text_color(muted).child(format!("{CALENDARS_DIR}/{}.toml", self.id)))
                    })
                    .when(is_default, |this| this.child(div().text_xs().text_color(muted).child("Default calendar")))
                    .child(div().flex_1())
                    .when(self.read_only, |row| {
                        row.child(
                            Button::new("cal-make-editable")
                                .outline()
                                .xsmall()
                                .label("Make editable copy")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(StoryEvent::CustomizeBuiltinCalendar(id_for_copy.clone()));
                                })),
                        )
                    })
                    .when(!is_default, |row| {
                        row.child(
                            Button::new("cal-set-default")
                                .outline()
                                .xsmall()
                                .label("Set as default")
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(StoryEvent::SetDefaultCalendar(id_for_default.clone()));
                                })),
                        )
                    })
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new("cal-mode-visual")
                                    .xsmall()
                                    .when(self.mode == EditorMode::Visual, Button::primary)
                                    .when(self.mode != EditorMode::Visual, Button::outline)
                                    .disabled(!can_switch_visual)
                                    .label("Visual")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.set_mode(EditorMode::Visual, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("cal-mode-toml")
                                    .xsmall()
                                    .when(self.mode == EditorMode::Toml, Button::primary)
                                    .when(self.mode != EditorMode::Toml, Button::outline)
                                    .label("TOML")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.set_mode(EditorMode::Toml, window, cx);
                                    })),
                            ),
                    ),
            )
            .children(note.map(|note| {
                let color = if self.read_only { muted } else { theme.danger };
                div().text_xs().text_color(color).child(note)
            }))
    }

    fn render_panel(&self, stacked: bool, cx: &mut Context<Self>) -> impl IntoElement {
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
                let months_heading = if preview.system.is_real_world() {
                    format!("MONTHS ({})", preview.sample_year)
                } else {
                    "MONTHS".to_owned()
                };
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
                    .pt_2()
                    .child(self.converter.render(&self.id, preview, cx))
                    .children(preview.warnings.iter().map(|w| div().pt_1().text_sm().text_color(warning).child(w.clone())))
                    .child(div().pt_2().text_xs().font_semibold().text_color(muted).child(months_heading))
                    .children(months)
                    .child(heading("YEAR"))
                    .child(div().text_sm().child(preview.year.clone()))
                    .children(preview.year_subtitle.clone().map(|s| div().text_xs().text_color(muted).child(s)))
                    .children(preview.leap.clone().map(|leap| div().text_sm().child(leap)))
                    .child(div().text_sm().child(preview.day.clone()))
                    .children(
                        preview
                            .weekdays
                            .clone()
                            .map(|w| v_flex().child(heading("WEEK")).child(div().text_sm().child(w))),
                    )
                    .child(heading("ON THE TIMELINE"))
                    .children(preview.placement.iter().map(|p| div().text_sm().child(p.clone())))
            }
        };
        div()
            .debug_selector(|| "calendar-preview".into())
            .flex_none()
            .map(|panel| if stacked {
                panel.w_full().h(relative(0.34)).border_t_1()
            } else {
                panel.w(rems(PANEL_WIDTH)).h_full().border_l_1()
            })
            .border_color(theme.border)
            .child(div().id("calendar-preview").size_full().px_3().pb_3().child(body).overflow_y_scrollbar())
    }
}

impl Focusable for CalendarEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CalendarEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.reflow.managed() {
            self.width = self.reflow.width;
        }
        let stacked = self.width < window.rem_size() * (PANEL_WIDTH + FORM_WIDTH);
        let main = match self.mode {
            EditorMode::Visual => self.render_visual(cx).into_any_element(),
            EditorMode::Toml => {
                let mono = cx.theme().mono_font_family.clone();
                let editor = Editor::new(&self.state)
                    .readonly(self.read_only)
                    .appearance(false)
                    .bordered(false)
                    .h_full()
                    .font_family(mono)
                    .text_sm();
                div().flex_1().min_w_0().min_h_0().child(editor).into_any_element()
            }
        };
        v_flex()
            .id("calendar-editor")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(Self::on_go_to_problem))
            .when(!self.reflow.managed(), |d| d.child(crate::page::measure_width(self.width, cx, |this, width| this.width = width)))
            .child(self.reflow.bar(self.render_header(stacked, cx)))
            .child(
                div().flex().when(stacked, |row| row.flex_col())
                    .flex_1()
                    .min_h_0()
                    .child(main)
                    .child(self.render_panel(stacked, cx)),
            )
    }
}

#[cfg(test)]
mod tests;
