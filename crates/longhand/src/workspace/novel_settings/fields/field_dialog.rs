//! Modal form view (`FieldEditor`) for adding or editing one custom field.

use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent};
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::fields::{Field, FieldKind};

use crate::sheet::{Choice, ChoiceState, choice_state, form_row, tab_moves_focus};
use crate::workspace::Workspace;

pub(super) struct FieldEditor {
    workspace: WeakEntity<Workspace>,
    pub(super) original: Option<Field>,
    target: String,
    pub(super) dialog: Option<DialogId>,
    kind: Entity<ChoiceState>,
    name: Entity<InputState>,
    key: Entity<InputState>,
    help: Entity<InputState>,
    options: Entity<InputState>,
    min: Entity<InputState>,
    max: Entity<InputState>,
    codex: Entity<ChoiceState>,
    level: Entity<ChoiceState>,
    multiple: bool,
    sample: Entity<InputState>,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl FieldEditor {
    pub(super) fn new(
        workspace: WeakEntity<Workspace>,
        target: String,
        original: Option<Field>,
        mut types: Vec<Choice>,
        mut levels: Vec<Choice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let f = original.clone().unwrap_or_else(|| Field::new(&target, "", "", FieldKind::Text));
        if let Some(to) = &f.to {
            let choices = if f.kind == FieldKind::Section { &mut levels } else { &mut types };
            if !choices.iter().any(|c| c.value.as_deref() == Some(to.as_str())) {
                choices.push(Choice::new(format!("{to} (missing)"), Some(to.to_string())));
            }
        }
        let selected = |kind| (kind == f.kind).then(|| f.to.as_ref().map(Slug::to_string)).flatten();
        let kinds = FieldKind::ALL.map(|k| Choice::new(k.label(), Some(k.label().into()))).to_vec();
        let kind = choice_state(kinds, Some(f.kind.label().into()), window, cx);
        let codex = choice_state(types, selected(FieldKind::Ref), window, cx);
        let level = choice_state(levels, selected(FieldKind::Section), window, cx);
        let mut subscriptions = Vec::new();
        for choice in [&kind, &codex, &level] {
            subscriptions.push(cx.subscribe(choice, |this: &mut Self, _, _: &SelectEvent<Vec<Choice>>, cx| {
                this.error = None;
                cx.notify();
            }));
        }
        let mut input = |initial: String, placeholder| {
            let input = cx.new(|cx| InputState::new(window, cx).default_value(initial).placeholder(placeholder));
            subscriptions.push(cx.subscribe(&input, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.error = None;
                    cx.notify();
                }
            }));
            input
        };
        let name = input(f.name, "Field name");
        Self {
            workspace,
            original,
            target,
            dialog: None,
            kind,
            codex,
            level,
            multiple: f.multiple,
            name,
            key: input(f.key, "Leave empty to use the name"),
            help: input(f.help, "Optional instructions"),
            options: input(f.options.join(", "), "Separate choices with commas"),
            min: input(f.min.map(|v| v.to_string()).unwrap_or_default(), "Minimum"),
            max: input(f.max.map(|v| v.to_string()).unwrap_or_default(), "Maximum"),
            sample: input(String::new(), "Try an answer here"),
            error: None,
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }

    pub(super) fn set_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }

    fn kind(&self, cx: &App) -> FieldKind {
        let label = self.kind.read(cx).selected_value().and_then(Option::as_deref);
        FieldKind::ALL.into_iter().find(|k| Some(k.label()) == label).unwrap_or(FieldKind::Text)
    }

    pub(super) fn value(&self, cx: &App) -> Result<Field, String> {
        let kind = self.kind(cx);
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
        let name = text(&self.name);
        let mut key = text(&self.key);
        if key.is_empty() {
            key = Slug::from_title(&name).map(|s| s.as_str().replace('-', "_")).unwrap_or_default();
        }
        let mut field = Field::new(&self.target, key, name, kind);
        if let Some(old) = &self.original {
            field.extra.clone_from(&old.extra);
        }
        field.help = text(&self.help);
        field.multiple = self.multiple && kind.supports_multiple();
        if kind == FieldKind::Enum {
            field.options = text(&self.options)
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
        }
        if kind == FieldKind::Number {
            let bound = |s: String| {
                (!s.is_empty())
                    .then(|| s.parse::<f64>())
                    .transpose()
                    .map_err(|_| format!("“{s}” isn't a number"))
            };
            field.min = bound(text(&self.min))?;
            field.max = bound(text(&self.max))?;
        }
        if matches!(kind, FieldKind::Section | FieldKind::Ref) {
            let choice = if kind == FieldKind::Ref { &self.codex } else { &self.level };
            field.to = choice.read(cx).selected_value().cloned().flatten().and_then(|id| Slug::new(id).ok());
        }
        Ok(field)
    }
}

impl Render for FieldEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = self.kind(cx);
        let row = |label, input| form_row(label, cx).child(div().flex_1().min_w_0().child(Input::new(input).small()));
        let mut form = v_flex()
            .w_full()
            .gap_2()
            .child(row("Name", &self.name))
            .child(
                form_row("Key", cx)
                    .child(div().flex_1().min_w_0().child(Input::new(&self.key).small().disabled(self.original.is_some()))),
            )
            .child(form_row("Kind", cx).child(div().flex_1().min_w_0().child(Select::new(&self.kind).small())))
            .child(row("Help", &self.help));
        match kind {
            FieldKind::Number => form = form.child(row("Minimum", &self.min)).child(row("Maximum", &self.max)),
            FieldKind::Enum => form = form.child(row("Choices", &self.options)),
            FieldKind::Ref => {
                form = form.child(form_row("Type", cx).child(div().flex_1().min_w_0().child(Select::new(&self.codex).small())));
            }
            FieldKind::Section => {
                form = form
                    .child(form_row("Level", cx).child(div().flex_1().min_w_0().child(Select::new(&self.level).small())));
            }
            FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::List
            | FieldKind::Date
            | FieldKind::Bool
            | FieldKind::Scene => {}
        }
        form = form.when(kind.supports_multiple(), |form| {
            form.child(
                form_row("Multiple", cx).child(
                    Button::new("allow-many")
                        .small()
                        .outline()
                        .selected(self.multiple)
                        .label(if self.multiple { "Yes" } else { "No" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.multiple = !this.multiple;
                            this.error = None;
                            cx.notify();
                        })),
                ),
            )
        });
        let test_result = self.workspace.upgrade().map(|ws| {
            let p = &ws.read(cx).project;
            let input = self.sample.read(cx).value();
            self.value(cx).and_then(|f| {
                if input.is_empty() {
                    let options = f.choices(p);
                    if !options.is_empty() {
                        let ids = options.into_iter().take(4).map(|(v, _)| v).collect::<Vec<_>>().join(", ");
                        return Ok(format!("Try one of these values — {ids}"));
                    }
                    return Ok("A preview only. This answer won't be saved.".to_owned());
                }
                f.parse(p, &input).map(|v| f.display(p, &v)).map_err(|e| e.to_string())
            })
        });
        let error = self.error.clone().map(|e| {
            div()
                .mt_1()
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().danger)
                .text_sm()
                .text_color(cx.theme().danger)
                .child(e)
        });
        let form = form
            .child(row("Test value", &self.sample))
            .children(test_result.map(|res| {
                div()
                    .text_xs()
                    .text_color(if res.is_ok() { cx.theme().muted_foreground } else { cx.theme().warning })
                    .child(res.unwrap_or_else(|e| e))
            }))
            .children(error);
        tab_moves_focus(div().id("field-editor").child(form))
    }
}
