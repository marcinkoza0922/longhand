//! Modal form view (`FieldEditor`) for adding or editing one custom field.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::fields::{Field, FieldKind};

use crate::sheet::{Choice, ChoiceState, choice_state, form_row, tab_moves_focus};
use crate::workspace::Workspace;

struct OptionRow {
    uid: usize,
    input: Entity<InputState>,
    _subscription: Subscription,
}

pub(super) struct FieldEditor {
    workspace: WeakEntity<Workspace>,
    pub(super) original: Option<Field>,
    target: String,
    pub(super) dialog: Option<DialogId>,
    kind: Entity<ChoiceState>,
    name: Entity<InputState>,
    key: Entity<InputState>,
    help: Entity<InputState>,
    options: Vec<OptionRow>,
    next_uid: usize,
    min: Entity<InputState>,
    max: Entity<InputState>,
    dimension: Entity<InputState>,
    codex: Entity<ChoiceState>,
    level: Entity<ChoiceState>,
    fact_category: Entity<ChoiceState>,
    allow_custom: bool,
    multiple: bool,
    metadata: bool,
    sample: Entity<InputState>,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl FieldEditor {
    #[expect(clippy::too_many_arguments, reason = "modal editor constructor receives prebuilt option lists")]
    pub(super) fn new(
        workspace: WeakEntity<Workspace>,
        target: String,
        original: Option<Field>,
        mut types: Vec<Choice>,
        mut levels: Vec<Choice>,
        mut fact_categories: Vec<Choice>,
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
        if let Some(cat) = &f.category
            && !fact_categories.iter().any(|c| c.value.as_deref() == Some(cat.as_str()))
        {
            fact_categories.push(Choice::new(longhand_core::story::category_label(cat), Some(cat.clone())));
        }
        let selected = |kind| (kind == f.kind).then(|| f.to.as_ref().map(Slug::to_string)).flatten();
        let kinds: Vec<Choice> = FieldKind::ALL
            .into_iter()
            .filter(|k| {
                !matches!(
                    k,
                    FieldKind::Travel
                        | FieldKind::Appearance
                        | FieldKind::AppearanceTable
                        | FieldKind::Lexicon
                        | FieldKind::Knowledge
                ) || original.as_ref().is_some_and(|o| o.kind == *k)
            })
            .map(|k| Choice::new(k.label(), Some(k.label().into())))
            .collect();
        let kind = choice_state(kinds, Some(f.kind.label().into()), window, cx);
        let codex = choice_state(types, selected(FieldKind::Ref), window, cx);
        let level = choice_state(levels, selected(FieldKind::Section), window, cx);
        let fact_category = choice_state(
            fact_categories,
            (f.kind == FieldKind::Facts).then(|| f.category.clone()).flatten(),
            window,
            cx,
        );
        let mut subscriptions = Vec::new();
        for choice in [&kind, &codex, &level, &fact_category] {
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
        let initial_options = f.options;
        let mut this = Self {
            workspace,
            original,
            target,
            dialog: None,
            kind,
            codex,
            level,
            fact_category,
            allow_custom: f.allow_custom,
            multiple: f.multiple,
            metadata: f.metadata,
            name,
            key: input(f.key, "Leave empty to use the name"),
            help: input(f.help, "Optional instructions"),
            options: Vec::new(),
            next_uid: 0,
            min: input(f.min.map(|v| v.to_string()).unwrap_or_default(), "Minimum"),
            max: input(f.max.map(|v| v.to_string()).unwrap_or_default(), "Maximum"),
            dimension: input(f.dimension.unwrap_or_default(), "length, mass, speed, currency, …"),
            sample: input(String::new(), "Try an answer here"),
            error: None,
            _subscriptions: subscriptions,
        };
        if initial_options.is_empty() {
            let row = this.build_option(String::new(), window, cx);
            this.options.push(row);
        } else {
            for option in initial_options {
                let row = this.build_option(option, window, cx);
                this.options.push(row);
            }
        }
        this
    }

    fn build_option(&mut self, initial: String, window: &mut Window, cx: &mut Context<Self>) -> OptionRow {
        let uid = self.next_uid;
        self.next_uid += 1;
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Choice").default_value(initial));
        let subscription = cx.subscribe_in(&input, window, move |this: &mut Self, input, event: &InputEvent, window, cx| {
            match event {
                InputEvent::Change => {
                    this.error = None;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    if !input.read(cx).value().trim().is_empty() {
                        this.add_option_after(uid, window, cx);
                    }
                }
                InputEvent::Focus | InputEvent::Blur => {}
            }
        });
        OptionRow { uid, input, _subscription: subscription }
    }

    fn add_option(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.build_option(String::new(), window, cx);
        row.input.update(cx, |input, cx| input.focus(window, cx));
        self.options.push(row);
        self.error = None;
        cx.notify();
    }

    fn add_option_after(&mut self, after_uid: usize, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.build_option(String::new(), window, cx);
        row.input.update(cx, |input, cx| input.focus(window, cx));
        let pos = self.options.iter().position(|r| r.uid == after_uid).map_or(self.options.len(), |p| p + 1);
        self.options.insert(pos, row);
        self.error = None;
        cx.notify();
    }

    fn remove_option(&mut self, uid: usize, cx: &mut Context<Self>) {
        self.options.retain(|r| r.uid != uid);
        self.error = None;
        cx.notify();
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
        field.metadata = self.target.starts_with("codex:")
            && !matches!(kind, FieldKind::Facts | FieldKind::Knowledge)
            && self.metadata;
        if kind == FieldKind::Enum {
            field.options = self
                .options
                .iter()
                .map(|row| row.input.read(cx).value().trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect();
            field.allow_custom = self.allow_custom;
        }
        if kind == FieldKind::Quantity {
            let dim = text(&self.dimension);
            field.dimension = (!dim.is_empty()).then_some(dim);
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
        if kind == FieldKind::Facts {
            field.category = self.fact_category.read(cx).selected_value().cloned().flatten();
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
            FieldKind::Quantity => form = form.child(row("Dimension", &self.dimension)),
            FieldKind::Enum => {
                let rows = self.options.iter().map(|row| {
                    let uid = row.uid;
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(div().flex_1().min_w_0().child(Input::new(&row.input).small()))
                        .child(
                            Button::new(("field-option-remove", uid))
                                .debug_selector(move || format!("field-option-remove-{uid}"))
                                .ghost()
                                .xsmall()
                                .tab_stop(false)
                                .icon(IconName::Close)
                                .tooltip("Remove choice")
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.remove_option(uid, cx);
                                })),
                        )
                });
                let choices = v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .children(rows)
                    .child(
                        h_flex().child(
                            Button::new("field-option-add")
                                .debug_selector(|| "field-option-add".into())
                                .ghost()
                                .xsmall()
                                .tab_stop(false)
                                .icon(IconName::Plus)
                                .label("Add choice")
                                .tooltip("Add another choice")
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.add_option(window, cx);
                                })),
                        ),
                    );
                form = form.child(form_row("Choices", cx).child(choices)).child(
                    form_row("Flexibility", cx).child(
                        div().pt(px(4.)).child(
                            Checkbox::new("allow-custom")
                                .debug_selector(|| "allow-custom".into())
                                .checked(self.allow_custom)
                                .label("Allow custom values outside this list")
                                .on_click(cx.listener(|this, on: &bool, _, cx| {
                                    this.allow_custom = *on;
                                    this.error = None;
                                    cx.notify();
                                })),
                        ),
                    ),
                );
            }
            FieldKind::Ref => {
                form = form.child(form_row("Type", cx).child(div().flex_1().min_w_0().child(Select::new(&self.codex).small())));
            }
            FieldKind::Section => {
                form = form
                    .child(form_row("Level", cx).child(div().flex_1().min_w_0().child(Select::new(&self.level).small())));
            }
            FieldKind::Facts => {
                form = form.child(
                    form_row("Category", cx)
                        .child(div().flex_1().min_w_0().child(Select::new(&self.fact_category).small())),
                );
            }
            FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::List
            | FieldKind::Date
            | FieldKind::Time
            | FieldKind::Bool
            | FieldKind::Scene
            | FieldKind::Thread
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => {}
        }
        let show_metadata = self.target.starts_with("codex:")
            && !matches!(
                kind,
                FieldKind::Facts
                    | FieldKind::Knowledge
                    | FieldKind::AppearanceTable
                    | FieldKind::Lexicon
                    | FieldKind::Travel
            );
        form = form.when(show_metadata, |form| {
            form.child(
                form_row("In-world fact", cx).child(
                    div().pt(px(4.)).child(
                        Checkbox::new("field-metadata")
                            .debug_selector(|| "field-metadata".into())
                            .checked(self.metadata)
                            .label("Author metadata (not a canonical in-world fact)")
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.metadata = *on;
                                this.error = None;
                                cx.notify();
                            })),
                    ),
                ),
            )
        });
        form = form.when(kind.supports_multiple(), |form| {
            form.child(
                form_row("Multiple", cx).child(
                    div().pt(px(4.)).child(
                        Checkbox::new("allow-many")
                            .debug_selector(|| "allow-many".into())
                            .checked(self.multiple)
                            .label("Allow more than one value")
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.multiple = *on;
                                this.error = None;
                                cx.notify();
                            })),
                    ),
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
