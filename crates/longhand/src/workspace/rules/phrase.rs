//! Add a phrase without editing TOML. Compose the same file for preview
//! and save, keeping the two fields editable until the writer commits.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::rules::{Kind, Rule, Rules};

use super::{Panel, Tab};
use crate::workspace::editorial::Dirty;

pub(super) struct Phrase {
    pattern: Entity<InputState>,
    preferred: Entity<InputState>,
}

impl Phrase {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Panel>) -> Self {
        let mut field = |placeholder: &'static str| {
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe_in(&field, window, |panel, _, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.emit(Dirty(panel.changed(cx)));
                    cx.notify();
                }
                if let InputEvent::PressEnter { secondary: true, .. } = event {
                    panel.run(window, cx);
                }
            })
            .detach();
            field
        };
        Self { pattern: field("harbour master"), preferred: field("harbourmaster") }
    }

    pub(super) fn has_text(&self, cx: &App) -> bool {
        !self.pattern.read(cx).value().is_empty() || !self.preferred.read(cx).value().is_empty()
    }
}

impl Focusable for Panel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.tab != Tab::Rules {
            self.focus.clone()
        } else if self.advanced {
            self.input.read(cx).focus_handle(cx)
        } else {
            self.phrase.pattern.read(cx).focus_handle(cx)
        }
    }
}

impl Panel {
    pub(super) fn seed(&mut self, phrase: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.phrase.has_text(cx) {
            self.message = "Finish or clear the current phrase before adding another.".into();
        } else if !self.blocked {
            self.advanced = false;
            self.tab = Tab::Rules;
            self.phrase.pattern.update(cx, |i, cx| i.set_value(phrase, window, cx));
            self.phrase.preferred.read(cx).focus_handle(cx).focus(window, cx);
            self.message.clear();
            cx.emit(Dirty(true));
        }
        cx.notify();
    }

    pub(super) fn composed(&self, cx: &App) -> Result<String, String> {
        let text = self.input.read(cx).value().to_string();
        if !self.phrase.has_text(cx) {
            return Ok(text);
        }
        let pattern = self.phrase.pattern.read(cx).value();
        if pattern.trim().is_empty() {
            return Err("Enter a word or phrase to match.".into());
        }
        let rules = Rules::parse(&text).map_err(|e| e.to_string())?;
        let mut rule = Rule::literal(pattern.trim(), &rules);
        let preferred = self.phrase.preferred.read(cx).value();
        if !preferred.trim().is_empty() {
            rule.kind = Kind::Spelling;
            rule.preferred = Some(preferred.trim().to_owned());
        }
        Rules::with_rule(&text, &rule).map_err(|e| e.to_string())
    }

    pub(super) fn apply_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        for field in [&self.phrase.pattern, &self.phrase.preferred] {
            field.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.input.update(cx, |input, cx| input.set_value(text, window, cx));
        cx.emit(Dirty(self.changed(cx)));
    }

    fn toggle_advanced(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.advanced && self.phrase.has_text(cx) {
            match self.composed(cx) {
                Ok(text) => self.apply_text(text, window, cx),
                Err(error) => {
                    self.message = error;
                    return cx.notify();
                }
            }
        }
        self.advanced = !self.advanced;
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn editor(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut actions = h_flex().flex_wrap().gap_2().child(
            div().debug_selector(|| "rule-advanced".into()).child(
                Button::new("rule-advanced")
                    .small()
                    .outline()
                    .label(if self.advanced { "Add a phrase" } else { "Advanced · Edit TOML" })
                    .on_click(cx.listener(|panel, _, window, cx| panel.toggle_advanced(window, cx))),
            ),
        );
        for (kind, label) in [
            (Kind::Literal, "Word or phrase"),
            (Kind::Spelling, "Preferred spelling"),
            (Kind::Regex, "Regular expression"),
            (Kind::Repetition, "Repetition limit"),
        ] {
            if self.advanced {
                actions = actions.child(
                    Button::new(label)
                        .small()
                        .ghost()
                        .label(label)
                        .disabled(self.blocked)
                        .on_click(cx.listener(move |panel, _, window, cx| panel.add(kind, window, cx))),
                );
            }
        }
        let page = v_flex().size_full().gap_2().text_sm().child(actions);
        if self.advanced {
            return page
                .child("Keep IDs stable. Set enabled to false to pause a rule.")
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(Textarea::new(&self.input).aria_label("Rules").h_full().readonly(self.blocked)),
                )
                .child(
                    div().text_xs().text_color(cx.theme().muted_foreground).child(
                        "Repetition counts from each match in manuscript order. Windows span scenes within a book.",
                    ),
                )
                .into_any_element();
        }
        let mut list = v_flex().gap_2().flex_1().min_h_0().pr_3();
        match Rules::parse(&self.input.read(cx).value()) {
            Ok(rules) => {
                if rules.rules.is_empty() {
                    list = list.child("Run a check without rules for word counts and sentence statistics.");
                }
                for rule in rules.rules {
                    let hint = rule.preferred.map_or_else(String::new, |p| format!(" → {p}"));
                    let state = if rule.enabled { "" } else { " (disabled)" };
                    let title = if rule.name == rule.pattern {
                        format!("{}{hint}{state}", rule.name)
                    } else {
                        format!("{} · {}{hint}{state}", rule.name, rule.pattern)
                    };
                    list = list.child(div().truncate().child(title));
                }
            }
            Err(error) => list = list.child(error.to_string()),
        }
        page.child("New word or phrase")
            .child(Input::new(&self.phrase.pattern).aria_label("Word or phrase").disabled(self.blocked))
            .child("Preferred spelling (optional)")
            .child(
                div()
                    .debug_selector(|| "rule-preferred".into())
                    .child(Input::new(&self.phrase.preferred).aria_label("Preferred spelling").disabled(self.blocked)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Matches whole words regardless of case. Choose Run check to preview matches."),
            )
            .child(list.overflow_y_scrollbar().id("phrase-rules"))
            .into_any_element()
    }
}
