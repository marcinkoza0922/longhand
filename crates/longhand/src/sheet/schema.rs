//! Build the editable part of a sheet without replacing its prose or undo history.

use super::*;
use gpui_kit::component::input::InputEditsEvent;
use longhand_core::Project;

impl EntitySheet {
    pub fn sync_links(&mut self, values: &longhand_core::fields::Values, cx: &mut Context<Self>) {
        for field in &self.fields {
            let key = &field.def.key;
            if matches!(field.def.kind, FieldKind::Scene | FieldKind::Section | FieldKind::Thread)
                && let Some(value) = values.get(key)
                && self.meta.extra.get(key) != Some(value)
            {
                self.meta.extra.insert(key.clone(), value.clone());
                self.refs_dirty = true;
                cx.notify();
            }
        }
    }

    pub fn update_targets(&mut self, project: &Project, cx: &mut Context<Self>) {
        if self.note.is_none() && project.entity_type(&self.meta.kind).is_some() {
            let label = Some(project.entity_type_breadcrumb(&self.meta.kind));
            if self.type_label != label {
                self.type_label = label;
                cx.notify();
            }
            let hidden_keys: Vec<String> = project
                .entity_type_resolved_fields(&self.meta.kind)
                .into_iter()
                .filter(|f| f.hidden)
                .map(|f| f.def.key)
                .collect();
            if self.hidden_keys != hidden_keys {
                self.hidden_keys = hidden_keys;
                self.others = fields::other_fields_excluding(&self.meta, self.ty.as_ref(), &self.hidden_keys)
                    .into_iter()
                    .map(|(key, text)| (fields::humanize(&key), text))
                    .collect();
                cx.notify();
            }
        }
        let mut events: Vec<(String, String)> = project
            .records::<longhand_core::story::Event>()
            .values()
            .map(|e| {
                let title = if e.title.trim().is_empty() { e.id.to_string() } else { e.title.clone() };
                (e.id.to_string(), title)
            })
            .collect();
        events.sort_by_key(|(_, title)| title.to_lowercase());
        let mut scenes: Vec<(String, String)> = Vec::new();
        for id in project.reading_order() {
            if let Some(scene) = project.document(&id) {
                let title = if scene.meta().title.trim().is_empty() { id.to_string() } else { scene.meta().title.clone() };
                scenes.push((id.to_string(), title));
            }
        }
        for (id, scene) in project.documents() {
            if !scenes.iter().any(|(s, _)| s == id.as_str()) {
                let title = if scene.meta().title.trim().is_empty() { id.to_string() } else { scene.meta().title.clone() };
                scenes.push((id.to_string(), title));
            }
        }
        let next_story = changes::StoryChoices { events, scenes };
        if self.story != next_story {
            self.story = next_story;
            cx.notify();
        }
        for f in &mut self.fields {
            if matches!(f.def.kind, FieldKind::Scene | FieldKind::Section | FieldKind::Thread) {
                let mut choices = f.def.field("").choices(project);
                for (id, title) in &mut choices {
                    if title.trim().is_empty() {
                        title.clone_from(id);
                    }
                }
                if f.targets != choices {
                    f.targets = choices;
                    self.refs_dirty = true;
                    cx.notify();
                }
            }
        }
    }

    /// Populate the inline type/subtype switcher when the entry's type belongs
    /// to a hierarchy (has a parent or subtypes).
    pub fn set_type_family(&mut self, project: &Project, window: &mut Window, cx: &mut Context<Self>) {
        if self.note.is_some() || project.entity_type(&self.meta.kind).is_none() {
            self.type_picker = None;
            return;
        }
        self.type_label = Some(project.entity_type_breadcrumb(&self.meta.kind));
        let family = project.entity_type_family(&self.meta.kind);
        if family.len() <= 1 {
            self.type_picker = None;
            return;
        }
        let choices: Vec<Choice> = family
            .into_iter()
            .map(|id| Choice::new(project.entity_type_breadcrumb(&id), Some(id.to_string())))
            .collect();
        let select = choice_state(choices, Some(self.meta.kind.to_string()), window, cx);
        let sub = cx.subscribe(&select, |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
            let SelectEvent::Confirm(value) = event;
            if let Some(id) = value.as_ref().and_then(|v| v.as_deref()).and_then(|s| Slug::new(s).ok())
                && id != this.meta.kind
            {
                cx.emit(EntitySheetEvent::ChangeType(id));
            }
        });
        self.form_subscriptions.push(sub);
        self.type_picker = Some(select);
        cx.notify();
    }

    pub fn set_schema(
        &mut self,
        ty: EntityType,
        project: &Project,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ty = Some(ty);
        self.hidden_keys = if self.note.is_none() {
            project
                .entity_type_resolved_fields(&self.meta.kind)
                .into_iter()
                .filter(|f| f.hidden)
                .map(|f| f.def.key)
                .collect()
        } else {
            Vec::new()
        };
        self.build_form(window, cx);
        self.update_targets(project, cx);
        self.set_type_family(project, window, cx);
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
        let (meta, ty, hidden) = (&self.meta, &self.ty, &self.hidden_keys);
        let others = fields::other_fields_excluding(meta, ty.as_ref(), hidden)
            .into_iter()
            .map(|(key, text)| (fields::humanize(&key), text))
            .collect();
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
        });
        ListItem { uid, input, _subscription: subscription }
    }

    fn build_field(
        &mut self,
        ix: usize,
        def: FieldDef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Field, Vec<Subscription>) {
        let value = fields::get(&self.meta, &def.key);
        let mut date_base = None;
        let mut date_calendar = None;
        let placeholder: SharedString = match def.kind {
            FieldKind::Number => "Number".into(),
            FieldKind::Quantity => match def.dimension.as_deref() {
                Some("length") => "e.g. 12 km".into(),
                Some("mass") => "e.g. 5 kg".into(),
                Some("speed") => "e.g. 14 kn".into(),
                Some("acceleration") => "e.g. 1 g".into(),
                Some(d) if d.starts_with("currency") => "e.g. 50 gp".into(),
                _ => "e.g. 12 km".into(),
            },
            FieldKind::Date => "Date".into(),
            FieldKind::Time => "Date, range, or relative time".into(),
            FieldKind::Text | FieldKind::Longtext => {
                if def.key == "summary" {
                    "Add a brief summary…".into()
                } else {
                    "None".into()
                }
            }
            FieldKind::List
            | FieldKind::Enum
            | FieldKind::Ref
            | FieldKind::Bool
            | FieldKind::Scene
            | FieldKind::Section
            | FieldKind::Thread
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => "".into(),
        };
        let line = |text: String, window: &mut Window, cx: &mut Context<Self>| {
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder.clone())
                    .default_value(text)
            });
            let subscription = cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, window, cx| {
                match event {
                    InputEvent::Change => this.field_edited(ix, window, cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                    InputEvent::PressEnter { .. } => {}
                }
            });
            let key = def.key.clone();
            let edits = cx.subscribe(&input, move |sheet, _, event: &InputEditsEvent, cx| {
                sheet.body.update(cx, |editor, _| editor.edit_field_decisions(&key, event));
            });
            (Control::Line(input), vec![subscription, edits])
        };
        let (control, subscriptions) = match def.kind {
            FieldKind::Text | FieldKind::Number => line(
                value.as_ref().map(fields::scalar_text).unwrap_or_default(),
                window,
                cx,
            ),
            FieldKind::Quantity => line(
                value.as_ref().map(fields::quantity_text).unwrap_or_default(),
                window,
                cx,
            ),
            FieldKind::List => {
                let items = fields::list_items(value.as_ref())
                    .into_iter()
                    .map(|text| self.build_list_item(ix, text, window, cx))
                    .collect();
                (Control::List(items), Vec::new())
            }
            FieldKind::Date => {
                date_base = fields::date_base(value.as_ref());
                let stored_cal = dates::calendar(date_base.as_ref());
                let (ctrl, mut subs) = line(
                    value.as_ref().map(fields::date_text).unwrap_or_default(),
                    window,
                    cx,
                );
                if self.cards.calendars.show_calendar_choice(stored_cal.as_ref()) {
                    let choices = dates::calendar_choices(&self.cards.calendars, stored_cal.as_ref());
                    let selected = stored_cal
                        .unwrap_or_else(|| self.cards.calendars.preferred_date_calendar().clone())
                        .to_string();
                    let select = choice_state(choices, Some(selected), window, cx);
                    let cal_sub = cx.subscribe(&select, move |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
                        let SelectEvent::Confirm(value) = event;
                        this.calendar_changed(ix, value.clone().flatten(), cx);
                    });
                    date_calendar = Some(select);
                    subs.push(cal_sub);
                }
                (ctrl, subs)
            }
            FieldKind::Time => {
                let is_document = |id: &str| self.story.scenes.iter().any(|(s, _)| s == id);
                let text = value
                    .as_ref()
                    .and_then(|v| serde_json::from_value::<longhand_core::story::TimeSpec>(v.clone()).ok())
                    .map(|spec| crate::story::time_text::format(&spec, is_document))
                    .unwrap_or_default();
                line(text, window, cx)
            }
            FieldKind::Longtext => {
                let text = value.as_ref().map(fields::scalar_text).unwrap_or_default();
                let input = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .auto_grow(1, 10)
                        .placeholder(placeholder.clone())
                        .default_value(text)
                });
                let subscription = cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => this.field_edited(ix, window, cx),
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                    InputEvent::PressEnter { .. } => {}
                });
                let key = def.key.clone();
                let edits = cx.subscribe(&input, move |sheet, _, event: &InputEditsEvent, cx| {
                    sheet.body.update(cx, |editor, _| editor.edit_field_decisions(&key, event));
                });
                (Control::Long(input), vec![subscription, edits])
            }
            FieldKind::Enum if def.multiple => (Control::Ref, Vec::new()),
            FieldKind::Bool => (Control::Bool, Vec::new()),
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
                    let label = if def.allow_custom {
                        current.clone()
                    } else {
                        format!("{current} (not an option)")
                    };
                    choices.push(Choice::new(label, Some(current.clone())));
                }
                if def.allow_custom {
                    choices.push(Choice::new("Custom…", Some("__custom__".into())));
                }
                let select = choice_state(choices, current, window, cx);
                let subscription = cx.subscribe_in(
                    &select,
                    window,
                    move |this, _, event: &SelectEvent<Vec<Choice>>, window, cx| {
                        let SelectEvent::Confirm(value) = event;
                        if value.as_ref().and_then(|v| v.as_deref()) == Some("__custom__") {
                            this.start_custom_enum(ix, window, cx);
                            return;
                        }
                        let value = value.clone().flatten().map(Value::String);
                        let Some(key) = this.fields.get(ix).map(|f| f.def.key.clone()) else {
                            return;
                        };
                        this.apply(&key, value, cx);
                    },
                );
                (Control::Choice(select), vec![subscription])
            }
            FieldKind::Ref | FieldKind::Scene | FieldKind::Section | FieldKind::Thread if !def.multiple => {
                let current = value.as_ref().map(fields::scalar_text).filter(|s| !s.is_empty());
                let (select, subscription) = self.build_ref_select(ix, &def, &[], current.as_deref(), window, cx);
                (Control::RefSelect(select), vec![subscription])
            }
            FieldKind::Ref
            | FieldKind::Scene
            | FieldKind::Section
            | FieldKind::Thread
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => (Control::Ref, Vec::new()),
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
                date_calendar,
                targets,
            },
            subscriptions,
        )
    }

    pub(super) fn start_custom_enum(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get_mut(ix) else { return };
        let initial = fields::get(&self.meta, &field.def.key).map(|v| fields::scalar_text(&v)).unwrap_or_default();
        let placeholder: SharedString = format!("Custom {}", field.def.label().to_lowercase()).into();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(initial));
        let sub = cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => this.field_edited(ix, window, cx),
            InputEvent::Focus | InputEvent::Blur | InputEvent::PressEnter { .. } => cx.notify(),
        });
        input.update(cx, |i, cx| i.focus(window, cx));
        field.control = Control::Line(input);
        self.form_subscriptions.push(sub);
        cx.notify();
    }
}
