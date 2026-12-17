//! Build the editable part of a sheet without replacing its prose or undo history.

use super::*;
use longhand_core::Project;

impl EntitySheet {
    pub fn sync_links(&mut self, values: &longhand_core::fields::Values, cx: &mut Context<Self>) {
        for field in &self.fields {
            let key = &field.def.key;
            if matches!(field.def.kind, FieldKind::Scene | FieldKind::Section)
                && let Some(value) = values.get(key)
                && self.meta.extra.get(key) != Some(value)
            {
                self.meta.extra.insert(key.clone(), value.clone());
                cx.notify();
            }
        }
    }

    pub fn update_targets(&mut self, project: &Project, cx: &mut Context<Self>) {
        for f in &mut self.fields {
            if matches!(f.def.kind, FieldKind::Scene | FieldKind::Section) {
                let mut choices = f.def.field("").choices(project);
                for (id, title) in &mut choices {
                    if title.trim().is_empty() {
                        title.clone_from(id);
                    }
                }
                if f.targets != choices {
                    f.targets = choices;
                    cx.notify();
                }
            }
        }
    }

    pub fn set_schema(
        &mut self,
        ty: EntityType,
        project: &Project,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ty = Some(ty);
        self.build_form(window, cx);
        self.update_targets(project, cx);
        cx.notify();
    }

    pub(super) fn build_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut subscriptions = Vec::new();
        // A type file may name a reserved key (`name`) as a field; the
        // header edits those, so they get no row.
        let defs: Vec<FieldDef> = self
            .ty
            .iter()
            .flat_map(|t| t.fields.iter())
            .filter(|f| !RESERVED_KEYS.contains(&f.key.as_str()))
            .cloned()
            .collect();
        let mut fields = Vec::with_capacity(defs.len());
        for (ix, def) in defs.into_iter().enumerate() {
            let (field, subscription) = self.build_field(ix, def, window, cx);
            fields.push(field);
            subscriptions.extend(subscription);
        }
        let (meta, ty) = (&self.meta, &self.ty);
        let group = Self::group_choices(meta, ty.as_ref()).map(|choices| {
            let select = choice_state(choices, meta.group.clone(), window, cx);
            subscriptions.push(cx.subscribe(
                &select,
                |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
                    let SelectEvent::Confirm(value) = event;
                    this.pick_group(value.clone().flatten(), cx);
                },
            ));
            select
        });
        let others = fields::other_fields(meta, ty.as_ref())
            .into_iter()
            .map(|(key, text)| (fields::humanize(&key), text))
            .collect();
        self.group = group;
        self.group_changed = false;
        self.others = others;
        self.fields = fields;
        self.form_subscriptions = subscriptions;
        // Show why a stored number won't parse, without changing it.
        for field in &mut self.fields {
            if field.def.kind == FieldKind::Number
                && let Control::Line(input) = &field.control
            {
                let text = input.read(cx).value();
                field.error = fields::number(&field.def, &text).err().map(Into::into);
            }
        }
    }

    pub(super) fn build_list_item(
        &mut self,
        ix: usize,
        initial: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ListItem {
        let uid = self.next_uid;
        self.next_uid += 1;
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
        let subscription = cx.subscribe_in(&input, window, move |this, input, event: &InputEvent, window, cx| {
            match event {
                InputEvent::Change => this.list_edited(ix, cx),
                InputEvent::PressEnter { .. } => {
                    if !input.read(cx).value().trim().is_empty() {
                        this.add_list_item_after(ix, uid, window, cx);
                    }
                }
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
            }
            if this.fields.get(ix).is_some_and(|f| f.def.key == "aliases") {
                this.name_input(event, cx);
            }
        });
        ListItem { uid, input, _subscription: subscription }
    }

    fn build_field(
        &mut self,
        ix: usize,
        def: FieldDef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Field, Option<Subscription>) {
        let value = fields::get(&self.meta, &def.key);
        let mut date_base = None;
        let placeholder: SharedString = match def.kind {
            FieldKind::Number => "Number".into(),
            FieldKind::Date => "Date".into(),
            FieldKind::Text | FieldKind::Longtext => {
                if def.help.is_empty() {
                    "None".into()
                } else {
                    def.help.clone().into()
                }
            }
            FieldKind::List
            | FieldKind::Enum
            | FieldKind::Ref
            | FieldKind::Bool
            | FieldKind::Scene
            | FieldKind::Section => "".into(),
        };
        let line = |text: String, window: &mut Window, cx: &mut Context<Self>| {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder.clone())
                    .default_value(text)
            });
            let subscription = cx.subscribe(&input, move |this, _, event: &InputEvent, cx| match event {
                InputEvent::Change => this.field_edited(ix, cx),
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
                InputEvent::PressEnter { .. } => {}
            });
            (Control::Line(input), Some(subscription))
        };
        let (control, subscription) = match def.kind {
            FieldKind::Text | FieldKind::Number => line(
                value.as_ref().map(fields::scalar_text).unwrap_or_default(),
                window,
                cx,
            ),
            FieldKind::List => {
                let items = fields::list_items(value.as_ref())
                    .into_iter()
                    .map(|text| self.build_list_item(ix, text, window, cx))
                    .collect();
                (Control::List(items), None)
            }
            FieldKind::Date => {
                date_base = fields::date_base(value.as_ref());
                line(
                    value.as_ref().map(fields::date_text).unwrap_or_default(),
                    window,
                    cx,
                )
            }
            FieldKind::Longtext => {
                let text = value.as_ref().map(fields::scalar_text).unwrap_or_default();
                let input = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .auto_grow(1, 10)
                        .placeholder(placeholder.clone())
                        .default_value(text)
                });
                let subscription = cx.subscribe(&input, move |this, _, event: &InputEvent, cx| match event {
                    InputEvent::Change => this.field_edited(ix, cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                    InputEvent::PressEnter { .. } => {}
                });
                (Control::Long(input), Some(subscription))
            }
            FieldKind::Enum if def.multiple => (Control::Ref, None),
            FieldKind::Bool => (Control::Bool, None),
            FieldKind::Enum => {
                let current = value
                    .as_ref()
                    .map(fields::scalar_text)
                    .filter(|s| !s.is_empty());
                let mut choices = vec![Choice::new("None", None)];
                choices.extend(
                    def.options
                        .iter()
                        .map(|o| Choice::new(o.clone(), Some(o.clone()))),
                );
                // A value the type doesn't offer stays selectable, so it isn't lost.
                if let Some(current) = current
                    .as_ref()
                    .filter(|c| !choices.iter().any(|o| o.value.as_ref() == Some(c)))
                {
                    choices.push(Choice::new(
                        format!("{current} (not an option)"),
                        Some(current.clone()),
                    ));
                }
                let select = choice_state(choices, current, window, cx);
                let subscription = cx.subscribe(
                    &select,
                    move |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
                        let SelectEvent::Confirm(value) = event;
                        let value = value.clone().flatten().map(Value::String);
                        let Some(key) = this.fields.get(ix).map(|f| f.def.key.clone()) else {
                            return;
                        };
                        this.apply(&key, value, cx);
                    },
                );
                (Control::Choice(select), Some(subscription))
            }
            FieldKind::Ref | FieldKind::Scene | FieldKind::Section => (Control::Ref, None),
        };
        let targets = if def.kind == FieldKind::Enum && def.multiple {
            def.options.iter().map(|o| (o.clone(), o.clone())).collect()
        } else {
            Vec::new()
        };
        (
            Field {
                def,
                control,
                error: None,
                date_base,
                targets,
            },
            subscription,
        )
    }
}
