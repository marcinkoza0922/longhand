//! The Editorial binder section and Revise commands. Keep the document
//! open on failed saves and keep the generated region read-only.

use std::cell::Cell;
use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::editorial::{Guide, copy_style_sheet};
use longhand_core::generated;

use super::Workspace;

actions!(workspace, [OpenStyleSheet, OpenStandingInstructions, OpenAgentInstructions]);

impl Workspace {
    pub(super) fn editorial_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|ws, _: &OpenStyleSheet, w, cx| ws.open_guide(Guide::Style, w, cx)))
            .on_action(cx.listener(|ws, _: &OpenStandingInstructions, w, cx| ws.open_guide(Guide::Standing, w, cx)))
            .on_action(cx.listener(|ws, _: &OpenAgentInstructions, w, cx| ws.open_guide(Guide::Agents, w, cx)))
            .on_action(cx.listener(|ws, _: &super::checks::OpenEditorialChecks, w, cx| ws.open_checks(w, cx)))
            .on_action(cx.listener(|ws, _: &super::rules::OpenRules, w, cx| ws.open_rules(None, w, cx)))
    }

    pub(super) fn open_editorial_row(&mut self, row: &str, window: &mut Window, cx: &mut Context<Self>) {
        match row {
            "editorial:style" => self.open_guide(Guide::Style, window, cx),
            "editorial:standing" => self.open_guide(Guide::Standing, window, cx),
            "editorial:agents" => self.open_guide(Guide::Agents, window, cx),
            "editorial:checks" => self.open_checks(window, cx),
            "editorial:rules" => self.open_rules(None, window, cx),
            _ => {}
        }
    }

    fn open_guide(&mut self, guide: Guide, window: &mut Window, cx: &mut Context<Self>) {
        let title = match guide {
            Guide::Style => "Style sheet",
            Guide::Standing => "Standing instructions",
            Guide::Agents => "Agent instructions",
        };
        let workspace = cx.entity().downgrade();
        let root = self.project.root().to_owned();
        let editor = cx.new(|cx| GuideEditor::new(guide, root, workspace, window, cx));
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                editor.read(cx).input.read(cx).focus_handle(cx).focus(window, cx);
            }
            let size = window.viewport_size();
            let cancel = editor.clone();
            dialog.title(format!("{title}  ·  {}", guide.path()))
                .w((size.width - px(52.)).min(px(850.)))
                .overlay_closable(false)
                .close_button(false)
                .on_ok(|_, _, cx| { cx.propagate(); false })
                .on_cancel(move |_, _, cx| cancel.update(cx, |editor, cx| editor.can_close(cx)))
                .child(div().h(size.height * 0.63).child(editor.clone()))
        });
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

struct GuideEditor {
    guide: Guide,
    root: PathBuf,
    workspace: WeakEntity<Workspace>,
    before: Option<String>,
    input: Entity<TextareaState>,
    managed: Option<Entity<TextareaState>>,
    tail: Option<Entity<TextareaState>>,
    preview: Option<Entity<TextViewState>>,
    blocked: bool,
    message: String,
    discard: Option<String>,
}

impl GuideEditor {
    fn new(guide: Guide, root: PathBuf, workspace: WeakEntity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
            guide, root, workspace, before, input, managed, tail,
            preview: None, blocked: !message.is_empty(), message, discard: None,
        }
    }

    fn field(text: &str, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextareaState> {
        let field = cx.new(|cx| TextareaState::new(window, cx).rows(6).default_value(text.to_owned()));
        cx.subscribe_in(&field, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { secondary: true, .. } = event {
                this.save(window, cx);
            }
        }).detach();
        field
    }

    fn text(&self, cx: &App) -> String {
        let mut text = self.input.read(cx).value().to_string();
        if let (Some(original), Some(tail)) = (&self.before, &self.tail)
            && let Ok((_, block, _)) = generated::regions(original) {
            text.push_str(block);
            text.push_str(&tail.read(cx).value());
        }
        text
    }

    fn can_close(&mut self, cx: &mut Context<Self>) -> bool {
        let text = self.text(cx);
        if text == self.before.as_deref().unwrap_or_default() || self.discard.as_ref() == Some(&text) {
            return true;
        }
        self.discard = Some(text);
        self.message = "Unsaved changes. Close again to discard, or save to keep your edits.".into();
        cx.notify();
        false
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.blocked {
            return;
        }
        match self.guide.save(&self.root, self.before.as_deref(), &self.text(cx)) {
            Ok(()) => {
                window.close_dialog(cx);
                // The window may have closed.
                self.workspace.update(cx, |ws, cx| {
                    ws.schedule_commit(cx);
                    ws.report_info(format!("Saved {}", self.guide.path()).into(), None, cx);
                }).ok();
            }
            Err(e) => {
                self.message = format!("{e}. Copy your edits before closing and reopening.");
                cx.notify();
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
        } else {
            self.input.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    fn body(&self, cx: &App) -> AnyElement {
        if let Some(state) = &self.preview {
            return div().id("guide-preview-text").h_full().overflow_y_scroll()
                .child(TextView::new(state).on_link_click(|_, _, _, _| {}))
                .into_any_element();
        }
        if let (Some(block), Some(tail)) = (&self.managed, &self.tail) {
            return v_flex().h_full().gap_1().text_xs().text_color(cx.theme().muted_foreground)
                .child("Your instructions before the generated section")
                .child(div().flex_1().min_h_0().child(Textarea::new(&self.input).h_full().aria_label("Before Longhand")))
                .child("Longhand manages this section. Use Editorial to change guidance and available checks.")
                .child(div().h(relative(0.46)).min_h_0().child(Textarea::new(block).h_full().readonly(true)))
                .child("Your instructions after the generated section")
                .child(div().flex_1().min_h_0().child(Textarea::new(tail).h_full().aria_label("After Longhand")))
                .into_any_element();
        }
        Textarea::new(&self.input).h_full().readonly(self.blocked).aria_label(self.guide.path()).into_any_element()
    }
}

impl Render for GuideEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let help = match self.guide {
            Guide::Style => "Use Markdown for spellings, conventions and exceptions. Language settings control the checker.",
            Guide::Standing => "Write Markdown instructions for every task. The project’s MCP server shares these with agents.",
            Guide::Agents => "Only your text above and below Longhand’s markers is editable.",
        };
        let bar = h_flex().flex_wrap().gap_2()
            .child(div().debug_selector(|| "guide-preview".into()).child(
                Button::new("preview").small().outline()
                    .label(if self.preview.is_none() { "Preview" } else { "Edit" })
                    .on_click(cx.listener(|this, _, window, cx| this.show_preview(window, cx)))))
            .when(self.guide == Guide::Style, |bar| {
                bar.child(div().debug_selector(|| "guide-copy".into()).child(Button::new("guide-copy").small().outline().label("Save a copy of the style sheet…")
                    .disabled(self.blocked)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let text = this.text(cx);
                        // The window may have closed.
                        this.workspace.update(cx, |ws, cx| ws.share_style_sheet(text, window, cx)).ok();
                    }))))
                    .child(div().debug_selector(|| "guide-rule".into()).child(
                        Button::new("guide-rule").small().ghost().label("New rule…")
                            .tooltip("Use the selected words as the pattern for a new rule")
                            .disabled(self.blocked || self.preview.is_some())
                            .on_click(cx.listener(|this, _, window, cx| {
                                let selected = this.input.read(cx).selected_value().trim().to_owned();
                                if selected.is_empty() {
                                    this.message = "Select a word or phrase in the style sheet first.".into();
                                    cx.notify();
                                    return;
                                }
                                // A nested dialog keeps unsaved changes to the style sheet intact.
                                this.workspace.update(cx, |ws, cx| ws.open_rules(Some(selected), window, cx)).ok();
                            }))))
                    .child(Button::new("guide-settings").small().ghost().label("Language settings…")
                        .on_click(cx.listener(|this, _, window, cx| {
                            // The window may have closed.
                            this.workspace.update(cx, |ws, cx| ws.open_novel_settings(Some("Language"), None, window, cx)).ok();
                        })))
            })
            .when(self.guide == Guide::Agents, |bar| {
                bar.child(Button::new("guide-refresh").small().outline().label("Retry refresh")
                    .on_click(cx.listener(|this, _, window, cx| this.retry(window, cx))))
            })
            .child(div().flex_1())
            .child(Button::new("guide-close").small().ghost().label("Close")
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.can_close(cx) {
                        window.close_dialog(cx);
                    }
                })))
            .child(div().debug_selector(|| "guide-save".into()).child(
                Button::new("save").small().primary().label("Save").tooltip("Ctrl+Enter")
                    .disabled(self.blocked)
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))));
        v_flex().size_full().gap_2()
            .child(div().text_sm().child(help))
            .child(div().flex_1().min_h_0().child(self.body(cx)))
            .when(!self.message.is_empty(), |panel| {
                panel.child(div().id("guide-message").max_h(px(80.)).overflow_y_scroll().text_sm()
                    .debug_selector(|| "guide-message".into()).child(self.message.clone()))
            })
            .child(bar)
    }
}
