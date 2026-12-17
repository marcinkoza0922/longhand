//! Write one rule from a template or edit the original TOML, preserving
//! comments, unknown fields and previously recorded exceptions.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::rules::{self, Kind, Rule, Rules, Scope};

use super::{Panel, Tab, Workspace};

fn template(before: &str, kind: Kind, pattern: &str) -> Result<String, String> {
    let rules = Rules::parse(before).map_err(|e| e.to_string())?;
    let mut rule = Rule::literal(pattern, &rules);
    rule.kind = kind;
    match kind {
        Kind::Spelling => {
            rule.name = "Preferred spelling".into();
            rule.preferred = Some("harbourmaster".into());
        }
        Kind::Regex => rule.whole_word = false,
        Kind::Repetition => {
            rule.max_occurrences = Some(2);
            rule.window_words = Some(250);
        }
        Kind::Literal => {}
    }
    Rules::with_rule(before, &rule).map_err(|e| e.to_string())
}

impl Panel {
    pub(super) fn new(
        root: PathBuf,
        workspace: WeakEntity<Workspace>,
        scope: Scope,
        seed: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut message = String::new();
        let before = rules::read(&root).unwrap_or_else(|e| {
            message = e.to_string();
            None
        });
        let blocked = !message.is_empty();
        let mut text = before.clone().unwrap_or_default();
        if let Some(pattern) = &seed
            && !blocked
        {
            match template(&text, Kind::Literal, pattern) {
                Ok(updated) => text = updated,
                Err(e) => message = e,
            }
        }
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(10)
                .placeholder("Add a rule above or run a check with no rules for word and sentence counts.")
                .default_value(text)
        });
        cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
            if let InputEvent::PressEnter { secondary: true, .. } = event {
                this.run(window, cx);
            }
        })
        .detach();
        Self {
            workspace,
            root,
            input,
            before,
            blocked,
            nested: seed.is_some(),
            discard: None,
            scope,
            running: None,
            results: None,
            focus: cx.focus_handle(),
            tab: Tab::Rules,
            selected: 0,
            message,
        }
    }

    fn add(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        let example = match kind {
            Kind::Literal => "for a moment",
            Kind::Spelling => "harbour master",
            Kind::Regex => r"\b[A-Z][a-z]+ly\b",
            Kind::Repetition => "she nodded",
        };
        let old = self.input.read(cx).value();
        match template(&old, kind, example) {
            Ok(text) => {
                let end = text.len();
                self.input.update(cx, |input, cx| {
                    input.set_value(text, window, cx);
                    input.set_selected_range(end..end, cx);
                    input.focus_handle(cx).focus(window, cx);
                });
                self.message = "Change the example, then preview the matches before saving.".into();
            }
            Err(e) => self.message = e,
        }
        cx.notify();
    }

    pub(super) fn changed(&self, cx: &App) -> bool {
        self.input.read(cx).value().as_ref() != self.before.as_deref().unwrap_or_default()
    }

    pub(super) fn can_close(&mut self, cx: &mut Context<Self>) -> bool {
        let current = self.input.read(cx).value().to_string();
        if self.changed(cx) && self.discard.as_ref() != Some(&current) {
            self.discard = Some(current);
            self.message = "Unsaved rules. Save to keep your changes or close again to discard them.".into();
            cx.notify();
            return false;
        }
        true
    }

    pub(super) fn write(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        if self.blocked {
            return false;
        }
        match rules::save(&self.root, self.before.as_deref(), text) {
            Ok(()) => {
                self.before = Some(text.to_owned());
                self.discard = None;
                self.message = "Saved editorial/rules.toml.".into();
                // The project may have closed while writing.
                self.workspace
                    .update(cx, |ws, cx| {
                        ws.schedule_commit(cx);
                        ws.schedule_rules(cx);
                    })
                    .ok();
                true
            }
            Err(e) => {
                self.message = format!("Couldn’t save the rules. {e}");
                false
            }
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value();
        self.write(&text, cx);
        cx.notify();
    }

    fn editor(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut actions = h_flex().gap_2().flex_wrap().child("Add");
        for (kind, label) in [
            (Kind::Literal, "Word or phrase"),
            (Kind::Spelling, "Preferred spelling"),
            (Kind::Regex, "Regular expression"),
            (Kind::Repetition, "Repetition limit"),
        ] {
            actions = actions.child(
                Button::new(label)
                    .small()
                    .outline()
                    .label(label)
                    .disabled(self.blocked)
                    .on_click(cx.listener(move |panel, _, window, cx| panel.add(kind, window, cx))),
            );
        }
        v_flex().size_full().gap_2().text_sm().child(actions)
            .child("Edit editorial/rules.toml here. Keep each id stable. Set enabled to false to pause a rule. Use message for a note and preferred for a suggested form.")
            .child(div().flex_1().min_h_0().child(Textarea::new(&self.input).aria_label("Rules").h_full().readonly(self.blocked)))
            .child(div().text_xs().text_color(cx.theme().muted_foreground)
                .child("Repetition counts from the start of each match in manuscript order. The third use with a limit of two in 250 words triggers a result. Windows span scenes within one book."))
            .into_any_element()
    }

    fn tabs(&self, cx: &mut Context<Self>) -> Div {
        let mut bar = h_flex().gap_1().flex_wrap();
        for (tab, label) in [
            (Tab::Rules, "Rules"),
            (Tab::Matches, "Matches"),
            (Tab::Totals, "Totals"),
            (Tab::Words, "Words"),
            (Tab::Phrases, "Phrases"),
            (Tab::Neighbours, "Repeated neighbours"),
            (Tab::Sentences, "Sentences"),
        ] {
            let button = Button::new(label)
                .small()
                .label(label)
                .when(tab == self.tab, |b| b.primary())
                .when(tab != self.tab, |b| b.ghost())
                .on_click(cx.listener(move |panel, _, window, cx| {
                    if tab == Tab::Rules {
                        panel.input.read(cx).focus_handle(cx).focus(window, cx);
                    } else if !panel
                        .results
                        .as_ref()
                        .is_some_and(|r| r.input == panel.input.read(cx).value().as_ref())
                    {
                        return panel.run(window, cx);
                    } else {
                        panel.focus.focus(window, cx);
                    }
                    panel.tab = tab;
                    panel.selected = 0;
                    cx.notify();
                }));
            bar = bar.child(div().debug_selector(move || format!("rules-{label}")).child(button));
        }
        bar
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let workspace = self.workspace.upgrade();
        let scope = workspace.as_ref().and_then(|ws| {
            let project = &ws.read(cx).project;
            Some(match &self.scope {
                Scope::Scene(id) => format!("Scene · {}", project.scene(id)?.meta().title),
                Scope::Section(id) => {
                    let section = project.structure.section(id)?;
                    format!("{} · {}", project.level_name(section), section.title)
                }
                Scope::Project => "Project · All placed scenes".into(),
            })
        }).unwrap_or_else(|| "Choose scope…".into());
        let live = workspace.is_some_and(|ws| ws.read(cx).check_on_pause());
        let body = if self.tab == Tab::Rules {
            self.editor(cx)
        } else {
            self.results_view(cx)
        };
        v_flex()
            .id("rules-dialog")
            .debug_selector(|| "rules-dialog".into())
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .size_full()
            .gap_2()
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div().debug_selector(|| "rule-scope".into()).child(
                            Button::new("rule-scope")
                                .small()
                                .outline()
                                .label(scope)
                                .tooltip("Choose a scene, section, book or project")
                                .on_click(cx.listener(|p, _, w, cx| p.scopes(w, cx))),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "rule-check".into()).child(
                            Button::new("rule-check")
                                .small()
                                .primary()
                                .label(if self.running.is_some() {
                                    "Checking…"
                                } else {
                                    "Run check"
                                })
                                .tooltip("Preview unsaved rules · Ctrl+Enter")
                                .on_click(cx.listener(|p, _, w, cx| p.run(w, cx))),
                        ),
                    )
                    .child(div().flex_1())
                    .child(
                        div().debug_selector(|| "rule-live".into()).child(
                            Button::new("rule-live")
                                .small()
                                .outline()
                                .label(if live {
                                    "Check scene while typing · On"
                                } else {
                                    "Check scene while typing · Off"
                                })
                                .on_click(cx.listener(|p, _, _, cx| {
                                    // Closed with the workspace.
                                    p.workspace.update(cx, |ws, cx| ws.toggle_on_pause(cx)).ok();
                                    cx.notify();
                                })),
                        ),
                    ),
            )
            .when(self.results.is_some(), |panel| panel.child(self.tabs(cx)))
            .child(div().flex_1().min_h_0().child(body))
            .when(!self.message.is_empty(), |panel| {
                panel.child(
                    div()
                        .id("rules-message")
                        .debug_selector(|| "rules-message".into())
                        .max_h(px(72.))
                        .overflow_y_scroll()
                        .text_sm()
                        .child(self.message.clone()),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(if self.changed(cx) {
                                "Unsaved rule changes"
                            } else {
                                "Checked locally on this device"
                            }),
                    )
                    .child(div().flex_1())
                    .child(
                        div().debug_selector(|| "rule-close".into()).child(
                            Button::new("rule-close")
                                .small()
                                .ghost()
                                .label("Close")
                                .on_click(cx.listener(|p, _, w, cx| {
                                    if p.can_close(cx) {
                                        w.close_dialog(cx);
                                    }
                                })),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "rule-save".into()).child(
                            Button::new("rule-save")
                                .small()
                                .primary()
                                .label("Save rules")
                                .disabled(self.blocked || !self.changed(cx))
                                .on_click(cx.listener(|p, _, _, cx| p.save(cx))),
                        ),
                    ),
            )
    }
}
