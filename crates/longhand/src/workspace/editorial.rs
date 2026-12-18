//! The Editorial binder section and Revise commands. Keep the document
//! open on failed saves and keep the generated region read-only.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::editorial::{Guide, copy_style_sheet};
use longhand_core::generated;

use super::Workspace;
use crate::binder::Editorial;

mod document;
pub(super) use document::{Dirty, EditorialDoc};

actions!(workspace, [OpenStyleSheet, OpenStandingInstructions, OpenAgentInstructions]);

impl Workspace {
    pub(super) fn editorial_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(
            cx.listener(|ws, _: &OpenStyleSheet, w, cx| ws.open_editorial(Editorial::Guide(Guide::Style), true, w, cx)),
        )
        .on_action(cx.listener(|ws, _: &OpenStandingInstructions, w, cx| {
            ws.open_editorial(Editorial::Guide(Guide::Standing), true, w, cx)
        }))
        .on_action(cx.listener(|ws, _: &OpenAgentInstructions, w, cx| {
            ws.open_editorial(Editorial::Guide(Guide::Agents), true, w, cx)
        }))
        .on_action(cx.listener(|ws, _: &super::checks::OpenEditorialChecks, w, cx| {
            ws.open_editorial(Editorial::Checks, true, w, cx)
        }))
        .on_action(
            cx.listener(|ws, _: &super::rules::OpenRules, w, cx| ws.open_editorial(Editorial::Rules, true, w, cx)),
        )
    }

    fn share_style_sheet(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_for_file("Style sheet.md".into(), "md", window, cx, move |ws, path, _, cx| {
            ws.before_writing_to(&path, cx)();
            match copy_style_sheet(ws.project.root(), &path, &text) {
                Ok(()) => ws.report_info("Style sheet copied".into(), Some(path.display().to_string().into()), cx),
                Err(e) => ws.report_error(e, cx),
            }
        });
    }
}

pub(super) struct GuideEditor {
    guide: Guide,
    source: Option<longhand_core::Slug>,
    root: PathBuf,
    workspace: WeakEntity<Workspace>,
    before: Option<String>,
    input: Entity<TextareaState>,
    managed: Option<Entity<TextareaState>>,
    tail: Option<Entity<TextareaState>>,
    preview: Option<Entity<TextViewState>>,
    blocked: bool,
    message: String,
    focus: FocusHandle,
}

impl GuideEditor {
    fn new(
        guide: Guide,
        root: PathBuf,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut message = String::new();
        let before = guide.read(&root).unwrap_or_else(|e| {
            message = e.to_string();
            None
        });
        let text = before.as_deref().unwrap_or_default();
        let mut head = text;
        let mut managed = None;
        let mut tail = None;
        if guide == Guide::Agents && message.is_empty() {
            match generated::regions(text) {
                Ok((prefix, block, suffix)) => {
                    head = prefix;
                    managed = Some(cx.new(|cx| TextareaState::new(window, cx).rows(8).default_value(block.to_owned())));
                    tail = Some(Self::field(suffix, window, cx));
                }
                Err(error) => message = error,
            }
        }
        let input = Self::field(head, window, cx);
        Self {
            guide,
            source: None,
            root,
            workspace,
            before,
            input,
            managed,
            tail,
            preview: None,
            blocked: !message.is_empty(),
            message,
            focus: cx.focus_handle(),
        }
    }

    fn field(text: &str, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextareaState> {
        let field = cx.new(|cx| TextareaState::new(window, cx).rows(6).default_value(text.to_owned()));
        cx.subscribe(&field, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.message.clear();
                cx.emit(Dirty(this.changed(cx)));
                cx.notify();
            }
            if let InputEvent::PressEnter { secondary: true, .. } = event {
                this.save(cx);
            }
        })
        .detach();
        field
    }

    fn text(&self, cx: &App) -> String {
        let mut text = self.input.read(cx).value().to_string();
        if let (Some(original), Some(tail)) = (&self.before, &self.tail)
            && let Ok((_, block, _)) = generated::regions(original)
        {
            text.push_str(block);
            text.push_str(&tail.read(cx).value());
        }
        text
    }

    fn changed(&self, cx: &App) -> bool {
        self.text(cx) != self.before.as_deref().unwrap_or_default()
    }

    fn save(&mut self, cx: &mut Context<Self>) -> bool {
        if self.blocked {
            return false;
        }
        let text = self.text(cx);
        match self.guide.save(&self.root, self.before.as_deref(), &text) {
            Ok(()) => {
                self.before = Some(text);
                self.message.clear();
                cx.emit(Dirty(false));
                // A project close may already be underway.
                self.workspace
                    .update(cx, |ws, cx| {
                        ws.schedule_commit(cx);
                        ws.search_changed(cx);
                        ws.report_info(format!("Saved {}", self.guide.path()).into(), None, cx);
                    })
                    .ok();
                cx.notify();
                true
            }
            Err(e) => {
                self.message = format!("{e}. Copy your edits before closing and reopening.");
                cx.notify();
                false
            }
        }
    }

    fn retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.text(cx) != self.before.as_deref().unwrap_or_default() {
            self.message = "Copy or save your edits before refreshing.".into();
            cx.notify();
            return;
        }
        let result = self.workspace.update(cx, |ws, cx| {
            let changed = ws.project.refresh_guidance()?;
            if changed {
                ws.schedule_commit(cx);
            }
            cx.notify();
            longhand_core::Result::<()>::Ok(())
        });
        match result {
            Ok(Ok(())) => {
                *self = Self::new(self.guide, self.root.clone(), self.workspace.clone(), window, cx);
                if !self.blocked {
                    self.message = "Agent instructions are up to date.".into();
                }
            }
            Ok(Err(error)) => self.message = error.to_string(),
            Err(_) => return, // Closed.
        }
        cx.notify();
    }

    fn show_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview.take().is_none() {
            let text = self.text(cx);
            self.preview = Some(cx.new(|cx| TextViewState::markdown(&text, cx)));
            self.focus.focus(window, cx);
        } else {
            self.input.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    fn body(&self, cx: &App) -> AnyElement {
        if let Some(state) = &self.preview {
            return div()
                .h_full()
                .pr_3()
                .child(TextView::new(state).on_link_click(|_, _, _, _| {}))
                .overflow_y_scrollbar()
                .id("guide-preview-text")
                .into_any_element();
        }
        if let (Some(block), Some(tail)) = (&self.managed, &self.tail) {
            return v_flex()
                .h_full()
                .gap_1()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Your instructions before the generated section")
                .child(
                    div().flex_1().min_h_0().child(Textarea::new(&self.input).h_full().aria_label("Before Longhand")),
                )
                .child("Longhand manages this section. Use Editorial to change guidance and available checks.")
                .child(div().h(relative(0.46)).min_h_0().child(Textarea::new(block).h_full().readonly(true)))
                .child("Your instructions after the generated section")
                .child(div().flex_1().min_h_0().child(Textarea::new(tail).h_full().aria_label("After Longhand")))
                .into_any_element();
        }
        Textarea::new(&self.input).h_full().readonly(self.blocked).aria_label(self.guide.path()).into_any_element()
    }
}

impl Focusable for GuideEditor {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.preview.is_some() { self.focus.clone() } else { self.input.read(cx).focus_handle(cx) }
    }
}

impl Render for GuideEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let help = match self.guide {
            Guide::Style => {
                "Use Markdown for spellings, conventions and exceptions. Language settings control the checker."
            }
            Guide::Standing => {
                "Write Markdown instructions for every task. The project’s MCP server shares these with agents."
            }
            Guide::Agents => "Only your text above and below Longhand’s markers is editable.",
        };
        let bar = h_flex()
            .flex_wrap()
            .gap_2()
            .child(
                div().debug_selector(|| "guide-preview".into()).child(
                    Button::new("preview")
                        .small()
                        .outline()
                        .label(if self.preview.is_none() { "Preview" } else { "Edit" })
                        .on_click(cx.listener(|this, _, window, cx| this.show_preview(window, cx))),
                ),
            )
            .when(self.guide == Guide::Style, |bar| {
                bar.child(div().debug_selector(|| "guide-copy".into()).child(
                    Button::new("guide-copy").small().outline().label("Save a copy…").disabled(self.blocked).on_click(
                        cx.listener(|this, _, window, cx| {
                            let text = this.text(cx);
                            // The window may have closed.
                            this.workspace.update(cx, |ws, cx| ws.share_style_sheet(text, window, cx)).ok();
                        }),
                    ),
                ))
                .child(
                    div().debug_selector(|| "guide-rule".into()).child(
                        Button::new("guide-rule")
                            .small()
                            .ghost()
                            .label("New rule…")
                            .tooltip("Use the selected words as the pattern for a new rule")
                            .disabled(self.blocked || self.preview.is_some())
                            .on_click(cx.listener(|this, _, window, cx| {
                                let selected = this.input.read(cx).selected_value().trim().to_owned();
                                if selected.is_empty() {
                                    this.message = "Select a word or phrase in the style sheet first.".into();
                                    cx.notify();
                                    return;
                                }
                                // Keep this draft in its pane while working on the rule.
                                this.workspace
                                    .update(cx, |ws, cx| ws.rule_from_style(selected, this.source.clone(), window, cx))
                                    .ok();
                            })),
                    ),
                )
                .child(
                    Button::new("guide-settings").small().ghost().label("Language settings…").on_click(cx.listener(
                        |this, _, window, cx| {
                            // The window may have closed.
                            this.workspace
                                .update(cx, |ws, cx| ws.open_novel_settings(Some("Language"), None, window, cx))
                                .ok();
                        },
                    )),
                )
            })
            .when(self.guide == Guide::Agents, |bar| {
                bar.child(
                    Button::new("guide-refresh")
                        .small()
                        .outline()
                        .label("Retry refresh")
                        .on_click(cx.listener(|this, _, window, cx| this.retry(window, cx))),
                )
            })
            .child(div().flex_1())
            .child(
                div().debug_selector(|| "guide-save".into()).child(
                    Button::new("save")
                        .small()
                        .primary()
                        .label("Save")
                        .tooltip(crate::keys::tooltip("Save", &super::Save, cx))
                        .disabled(self.blocked)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save(cx);
                        })),
                ),
            );
        let state = if self.blocked {
            "Read only"
        } else if self.changed(cx) {
            "Unsaved"
        } else if self.before.is_none() {
            "New"
        } else {
            "Saved"
        };
        v_flex()
            .track_focus(&self.focus)
            .size_full()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.guide.path())
                    .child(div().flex_1())
                    .child(state),
            )
            .child(div().text_sm().child(help))
            .child(div().flex_1().min_h_0().child(self.body(cx)))
            .when(!self.message.is_empty(), |panel| {
                panel.child(
                    div()
                        .max_h(px(80.))
                        .pr_3()
                        .text_sm()
                        .debug_selector(|| "guide-message".into())
                        .child(self.message.clone())
                        .overflow_y_scrollbar()
                        .id("guide-message"),
                )
            })
            .child(bar)
    }
}
