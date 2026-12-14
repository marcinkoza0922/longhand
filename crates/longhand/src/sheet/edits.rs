//! Edits on an entity sheet: the name, the fields, references picked and
//! removed, and moving focus between the fields and the prose.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::FieldKind;
use serde_json::Value;

use super::{Control, EntitySheet, EntitySheetEvent, FocusFields, FocusProse, fields};
use crate::picker::{Picker, PickerItem};

impl EntitySheet {
    pub(super) fn name_edited(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        // An empty name can't be saved; keep the last one until there's text.
        if name.is_empty() || name == self.meta.name {
            return;
        }
        self.meta.name = name;
        cx.emit(EntitySheetEvent::Changed);
        cx.notify();
    }

    pub(super) fn field_edited(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get(ix) else { return };
        let text = match &field.control {
            Control::Line(input) => input.read(cx).value().to_string(),
            Control::Long(input) => input.read(cx).value().to_string(),
            Control::Choice(_) | Control::Ref => return,
        };
        let value = match field.def.kind {
            FieldKind::Number => fields::parse_number(&text),
            FieldKind::List => Ok(fields::parse_list(&text)),
            FieldKind::Date => Ok(fields::date_value(field.date_base.as_ref(), &text)),
            FieldKind::Text | FieldKind::Longtext | FieldKind::Enum | FieldKind::Ref => Ok(fields::text_value(&text)),
        };
        let key = field.def.key.clone();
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

    /// Set a field, emitting `Changed` if that changed anything.
    pub(super) fn apply(&mut self, key: &str, value: Option<Value>, cx: &mut Context<Self>) {
        let before = fields::get(&self.meta, key);
        fields::set(&mut self.meta, key, value);
        if fields::get(&self.meta, key) != before {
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
        let Some(def) = self.fields.get(ix).map(|f| &f.def) else { return };
        let current = self.ref_ids(ix);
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
            Some(ty) => format!("{}: choose a {}…", fields::humanize(&def.key), ty.to_lowercase()),
            None => format!("{}: choose an entity…", fields::humanize(&def.key)),
        };
        let multiple = def.multiple;
        let this = cx.entity().downgrade();
        Picker::open(
            placeholder,
            items,
            move |picked, _, cx| {
                let Some(target) = targets.get(picked).cloned() else { return };
                this.update(cx, |sheet, cx| {
                    let ids = match (target, multiple) {
                        (Some(id), true) => {
                            let mut ids = sheet.ref_ids(ix);
                            ids.push(id);
                            ids
                        }
                        (target, _) => target.into_iter().collect(),
                    };
                    sheet.set_refs(ix, ids, cx);
                })
                .ok();
            },
            window,
            cx,
        );
    }

    /// The display name of a type, from any card of that type.
    pub(super) fn type_name(&self, ty: &Slug) -> Option<String> {
        self.cards.values().find(|c| &c.type_id == ty).map(|c| c.type_name.clone())
    }

    pub(super) fn open_entity(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Ok(id) = Slug::new(id) {
            cx.emit(EntitySheetEvent::OpenEntity(id));
        }
    }

    pub(super) fn on_focus_fields(&mut self, _: &FocusFields, window: &mut Window, cx: &mut Context<Self>) {
        self.form_open = true;
        self.focus_fields(window, cx);
        cx.notify();
    }

    pub(super) fn on_focus_prose(&mut self, _: &FocusProse, window: &mut Window, cx: &mut Context<Self>) {
        self.form_open = false;
        self.focus(window, cx);
        cx.notify();
    }
}
