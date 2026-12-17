//! Edits on an entity sheet: the name, the fields, references picked and
//! removed, and moving focus between the fields and the prose.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{EntityMeta, EntityType, FieldKind};
use serde_json::Value;

use super::{Choice, Control, EntitySheet, EntitySheetEvent, FocusFields, FocusProse, fields};
use crate::create::Create;
use crate::picker::{Picked, Picker, PickerItem};

impl EntitySheet {
    pub(super) fn name_input(&mut self, event: &component::input::InputEvent, cx: &mut Context<Self>) {
        use component::input::InputEvent;
        if self.note.is_some() {
            return;
        }
        match event {
            InputEvent::Blur | InputEvent::PressEnter { .. } => {
                if std::mem::take(&mut self.editing_names) {
                    cx.emit(EntitySheetEvent::NamesFinished);
                }
            }
            InputEvent::Focus | InputEvent::Change => {}
        }
    }

    pub(super) fn name_edited(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        // An empty name can't be saved; keep the last one until there's text.
        if name.is_empty() || name == self.meta.name {
            return;
        }
        self.meta.name = name;
        self.editing_names = true;
        cx.emit(EntitySheetEvent::Changed);
        cx.notify();
    }

    /// The groups to choose from; `None` if the type has none and the
    /// sheet names none. A group the type doesn't have stays selectable, so
    /// it isn't lost.
    pub(super) fn group_choices(meta: &EntityMeta, ty: Option<&EntityType>) -> Option<Vec<Choice>> {
        let groups = ty.map(|ty| ty.groups.as_slice()).unwrap_or_default();
        if groups.is_empty() && meta.group.is_none() {
            return None;
        }
        let mut choices = vec![Choice::new("No group", None)];
        choices.extend(groups.iter().map(|g| Choice::new(g.name.clone(), Some(g.id.to_string()))));
        if let Some(unknown) = meta.group.as_ref().filter(|id| !groups.iter().any(|g| g.id.as_str() == id.as_str())) {
            choices.push(Choice::new(format!("{unknown} (not a group)"), Some(unknown.clone())));
        }
        Some(choices)
    }

    pub(super) fn pick_group(&mut self, group: Option<String>, cx: &mut Context<Self>) {
        if self.meta.group != group {
            self.meta.group = group;
            cx.emit(EntitySheetEvent::Changed);
            cx.notify();
        }
    }

    /// After the entity was moved to another group outside the sheet.
    pub fn set_group(&mut self, group: Option<String>, cx: &mut Context<Self>) {
        self.meta.group = group;
        self.group_changed = true;
        cx.notify();
    }

    pub(super) fn field_edited(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get(ix) else { return };
        let text = match &field.control {
            Control::Line(input) => input.read(cx).value().to_string(),
            Control::Long(input) => input.read(cx).value().to_string(),
            Control::Choice(_) | Control::Bool | Control::List(_) | Control::Ref => return,
        };
        let (kind, key) = (field.def.kind, field.def.key.clone());
        let value = match kind {
            FieldKind::Number => fields::number(&field.def, &text),
            FieldKind::Date => Ok(self.read_date(ix, &text)),
            FieldKind::Text | FieldKind::Longtext => Ok(fields::text_value(&text)),
            FieldKind::List | FieldKind::Enum | FieldKind::Ref | FieldKind::Bool | FieldKind::Scene | FieldKind::Section => {
                return;
            }
        };
        let (error, value) = match value {
            Ok(value) => (None, Some(value)),
            Err(message) => (Some(message.into()), None),
        };
        if let Some(field) = self.fields.get_mut(ix) {
            field.error = error;
        }
        if let Some(value) = value {
            self.apply(&key, value, cx);
        }
        cx.notify();
    }

    pub(super) fn set_bool(&mut self, ix: usize, checked: bool, cx: &mut Context<Self>) {
        let Some(key) = self.fields.get(ix).map(|f| f.def.key.clone()) else { return };
        self.apply(&key, Some(Value::Bool(checked)), cx);
    }

    pub(super) fn list_edited(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get(ix) else { return };
        let Control::List(items) = &field.control else { return };
        let key = field.def.key.clone();
        let texts: Vec<String> = items.iter().map(|item| item.input.read(cx).value().to_string()).collect();
        let value = fields::list_value(texts.iter().map(String::as_str));
        self.apply(&key, value, cx);
    }

    pub(super) fn add_list_item(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let item = self.build_list_item(ix, String::new(), window, cx);
        item.input.update(cx, |input, cx| input.focus(window, cx));
        if let Some(Control::List(items)) = self.fields.get_mut(ix).map(|f| &mut f.control) {
            items.push(item);
        }
        cx.notify();
    }

    pub(super) fn add_list_item_after(&mut self, ix: usize, after_uid: usize, window: &mut Window, cx: &mut Context<Self>) {
        let item = self.build_list_item(ix, String::new(), window, cx);
        item.input.update(cx, |input, cx| input.focus(window, cx));
        if let Some(Control::List(items)) = self.fields.get_mut(ix).map(|f| &mut f.control) {
            let pos = items.iter().position(|it| it.uid == after_uid).map_or(items.len(), |p| p + 1);
            items.insert(pos, item);
        }
        cx.notify();
    }

    pub(super) fn remove_list_item(&mut self, ix: usize, uid: usize, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get_mut(ix) else { return };
        let is_aliases = field.def.key == "aliases" && self.note.is_none();
        if let Control::List(items) = &mut field.control {
            items.retain(|it| it.uid != uid);
        }
        self.list_edited(ix, cx);
        if is_aliases && std::mem::take(&mut self.editing_names) {
            cx.emit(EntitySheetEvent::NamesFinished);
        }
    }

    /// Set a field, emitting `Changed` if that changed anything.
    pub(super) fn apply(&mut self, key: &str, value: Option<Value>, cx: &mut Context<Self>) {
        let before = fields::get(&self.meta, key);
        fields::set(&mut self.meta, key, value);
        if fields::get(&self.meta, key) != before {
            if key == "aliases" && self.note.is_none() {
                self.editing_names = true;
            }
            cx.emit(EntitySheetEvent::Changed);
        }
        cx.notify();
    }

    pub(super) fn ref_ids(&self, ix: usize) -> Vec<String> {
        let Some(field) = self.fields.get(ix) else { return Vec::new() };
        fields::ref_ids(fields::get(&self.meta, &field.def.key).as_ref())
    }

    /// Set a reference field to `ids` (one at most unless it's `multiple`).
    fn set_refs(&mut self, ix: usize, ids: Vec<String>, cx: &mut Context<Self>) {
        let Some(def) = self.fields.get(ix).map(|f| &f.def) else { return };
        let value = if def.multiple {
            Some(Value::Array(ids.into_iter().map(Value::String).collect()))
        } else {
            ids.into_iter().next().map(Value::String)
        };
        let key = def.key.clone();
        self.apply(&key, value, cx);
    }

    pub(super) fn remove_ref(&mut self, ix: usize, id: &str, cx: &mut Context<Self>) {
        let mut ids = self.ref_ids(ix);
        ids.retain(|i| i != id);
        self.set_refs(ix, ids, cx);
    }

    /// Ask which entity a reference field should point to. For a list of
    /// references the pick is added; for one it replaces, and "None" clears it.
    pub(super) fn pick_ref(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get(ix) else {
            return;
        };
        let def = &field.def;
        let current = self.ref_ids(ix);
        if def.kind != FieldKind::Ref {
            let multiple = def.multiple;
            let mut choices = Vec::new();
            if !multiple {
                choices.push((None, PickerItem::new("None")));
            }
            for (id, label) in &field.targets {
                if multiple && current.contains(id) {
                    continue;
                }
                let mut item = PickerItem::new(label.clone());
                if id != label {
                    item = item.detail(id.clone());
                }
                choices.push((Some(id.clone()), item));
            }
            let (ids, items): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
            let sheet = cx.entity().downgrade();
            Picker::open(
                def.label(),
                items,
                move |index, _, cx| {
                    if let Some(id) = ids.get(index) {
                        sheet.update(cx, |s, cx| s.put_ref(ix, id.clone(), multiple, cx)).ok(); // sheet closed
                    }
                },
                window,
                cx,
            );
            return;
        }
        let mut cards: Vec<_> = self
            .cards
            .values()
            .filter(|card| def.to.as_ref().is_none_or(|to| &card.type_id == to))
            .filter(|card| card.id != self.meta.id)
            .filter(|card| !(def.multiple && current.iter().any(|c| c == card.id.as_str())))
            .collect();
        cards.sort_by_key(|card| card.name.to_lowercase());
        let mut targets: Vec<Option<String>> = Vec::new();
        let mut items = Vec::new();
        if !def.multiple {
            targets.push(None);
            items.push(PickerItem::new("None").detail("No reference"));
        }
        for card in cards {
            targets.push(Some(card.id.to_string()));
            items.push(PickerItem::new(card.name.clone()).detail(card.type_name.clone()));
        }
        let target = def.to.as_ref().and_then(|to| self.type_name(to));
        let placeholder = match target {
            Some(ty) => format!("{}: choose a {}…", def.label(), ty.to_lowercase()),
            None => format!("{}: choose an entry…", def.label()),
        };
        let multiple = def.multiple;
        let (what, create) = self.cards.types.new_entry(def.to.as_ref().map(Slug::as_str));
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            placeholder,
            items,
            create,
            move |picked, _, cx| {
                let set = this.update(cx, |sheet, cx| match picked {
                    Picked::Item(picked) => {
                        let Some(target) = targets.get(picked).cloned() else { return };
                        sheet.put_ref(ix, target, multiple, cx);
                    }
                    Picked::New(name) => {
                        let this = cx.entity().downgrade();
                        cx.emit(EntitySheetEvent::Create(Create::new(what, name, move |id, _, cx| {
                            let set = this.update(cx, |sheet, cx| sheet.put_ref(ix, Some(id.to_string()), multiple, cx));
                            set.ok(); // closed since
                        })));
                    }
                });
                set.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// Point a reference field to an entry: add it to a list, else replace
    /// what is there (`None` clears it).
    fn put_ref(&mut self, ix: usize, target: Option<String>, multiple: bool, cx: &mut Context<Self>) {
        let mut ids = if multiple { self.ref_ids(ix) } else { Vec::new() };
        ids.extend(target);
        self.set_refs(ix, ids, cx);
    }

    /// The display name of a type, from any card of that type.
    pub(super) fn type_name(&self, ty: &Slug) -> Option<String> {
        self.cards.values().find(|c| &c.type_id == ty).map(|c| c.type_name.clone())
    }

    pub(super) fn open_ref(&mut self, ix: usize, id: &str, cx: &mut Context<Self>) {
        use crate::binder::BinderRef;
        let Some(field) = self.fields.get(ix) else {
            return;
        };
        let Ok(target) = Slug::new(id) else { return };
        match field.def.kind {
            FieldKind::Scene => cx.emit(EntitySheetEvent::OpenManuscript(BinderRef::Scene(target))),
            FieldKind::Section => cx.emit(EntitySheetEvent::OpenManuscript(BinderRef::Section(target))),
            FieldKind::Ref => self.open_entity(id, cx),
            FieldKind::Enum
            | FieldKind::List
            | FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Number
            | FieldKind::Date
            | FieldKind::Bool => {}
        }
    }

    pub(super) fn open_entity(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Ok(id) = Slug::new(id) {
            cx.emit(EntitySheetEvent::OpenEntity { id, to_side: false });
        }
    }

    pub(super) fn on_focus_fields(&mut self, _: &FocusFields, window: &mut Window, cx: &mut Context<Self>) {
        self.form_open = true;
        self.fields_collapsed = false;
        self.focus_fields(window, cx);
        cx.notify();
    }

    pub(super) fn on_focus_prose(&mut self, _: &FocusProse, window: &mut Window, cx: &mut Context<Self>) {
        self.form_open = false;
        self.focus(window, cx);
        cx.notify();
    }
}
