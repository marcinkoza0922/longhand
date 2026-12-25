//! Planning field edits. Every editor retains its original target, schema and
//! value, so a stale dialog cannot replace a concurrent change.

use gpui_kit::*;
use longhand_core::fields::{Field, FieldKind};
use serde_json::Value;

use super::Workspace;
use crate::binder::BinderRef;
use crate::inspector::FieldRow;
use crate::picker::{Picker, PickerItem};

struct Edit {
    target: BinderRef,
    field: Field,
    before: Option<Value>,
}

impl Workspace {
    pub(super) fn filter_field(&mut self, _id: &str, _window: &mut Window, cx: &mut Context<Self>) {
        self.report("Custom manuscript fields have been removed.".into(), cx);
    }

    pub(super) fn has_section_fields(&self) -> bool {
        false
    }

    pub(super) fn field_rows(&self) -> Vec<FieldRow> {
        vec![]
    }

    fn field_edit(&self, _target: BinderRef, _key: &str) -> Option<Edit> {
        None
    }

    fn save_field(&mut self, _edit: &Edit, _value: Option<Value>, _cx: &mut Context<Self>) -> Result<(), String> {
        Err("Custom manuscript fields have been removed.".into())
    }

    pub(super) fn set_bool_field(&mut self, target: BinderRef, key: &str, value: bool, cx: &mut Context<Self>) {
        if let Some(edit) = self.field_edit(target, key)
            && let Err(e) = self.save_field(&edit, Some(Value::Bool(value)), cx)
        {
            self.report(e.into(), cx);
        }
    }

    pub(super) fn clear_field(&mut self, target: BinderRef, key: &str, cx: &mut Context<Self>) {
        if let Some(edit) = self.field_edit(target, key)
            && let Err(e) = self.save_field(&edit, None, cx) {
            self.report(e.into(), cx);
        }
    }

    pub(super) fn edit_field(&mut self, target: BinderRef, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.field_edit(target, key) else {
            return self.report("This field no longer exists. Check Manuscript settings › Schemas.".into(), cx);
        };
        let field = &edit.field;
        let title = field.name.clone();
        match field.kind {
            FieldKind::Bool | FieldKind::Enum | FieldKind::Ref | FieldKind::Scene | FieldKind::Section | FieldKind::Thread => {
                self.pick_field(edit, window, cx);
            }
            FieldKind::Date | FieldKind::Time => {
                let time = edit.before.clone().and_then(|v| serde_json::from_value(v).ok());
                let mut init = self.date_panel_init(time, None);
                init.only_date = field.kind == FieldKind::Date;
                let this = cx.entity().downgrade();
                self.open_date_panel(title, init, window, cx, move |time, _, cx| {
                    this.update(cx, |this, cx| {
                        let result = serde_json::to_value(time).map_err(|e| e.to_string())
                            .and_then(|v| this.save_field(&edit, Some(v), cx));
                        if let Err(e) = result { this.report(e.into(), cx); }
                    }).ok(); // window closed
                });
            }
            FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => {}
            FieldKind::Text | FieldKind::Longtext | FieldKind::List | FieldKind::Number | FieldKind::Quantity => {
                let long = field.kind == FieldKind::Longtext;
                let mut hint = field.help.clone();
                if field.kind == FieldKind::List {
                    hint.push_str(" Separate items with commas. Leave blank for an empty list.");
                }
                if let Some(min) = field.min { hint.push_str(&format!(" Minimum {min}.")); }
                if let Some(max) = field.max { hint.push_str(&format!(" Maximum {max}.")); }
                let initial = edit.before.as_ref().map(Field::input).unwrap_or_default();
                let submit = move |this: &mut Self, text: String, _: &mut Window, cx: &mut Context<Self>| {
                    let value = if text.trim().is_empty() && !edit.field.is_list() {
                        None
                    } else {
                        Some(edit.field.parse(&this.project, &text).map_err(|e| e.to_string())?)
                    };
                    this.save_field(&edit, value, cx)
                };
                if long {
                    self.prompt_text(title, hint, initial, "Save", submit, window, cx);
                } else {
                    self.prompt(title, hint, initial, "Save", submit, window, cx);
                }
            }
        }
    }

    fn pick_field(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        let field = &edit.field;
        let mut rows = Vec::new();
        let mut values = Vec::new();
        let selected = edit.before.as_ref().and_then(Value::as_array).cloned().unwrap_or_default();
        for (key, label) in field.choices(&self.project) {
            let mut value = if field.kind == FieldKind::Bool { Value::Bool(key == "true") } else { Value::from(key.clone()) };
            let mut detail = if label == key { String::new() } else { key };
            if field.is_list() {
                let mut items = selected.clone();
                if items.contains(&value) {
                    items.retain(|item| item != &value);
                    detail = format!("Remove · {detail}");
                } else {
                    items.push(value);
                    detail = format!("Add · {detail}");
                }
                value = Value::Array(items);
            }
            rows.push(PickerItem::new(label).detail(detail));
            values.push(Some(value));
        }
        if field.is_list() {
            rows.push(PickerItem::new("Empty list"));
            values.push(Some(Value::Array(vec![])));
        }
        rows.push(PickerItem::new("Clear").detail("Leave unanswered"));
        values.push(None);
        let this = cx.entity().downgrade();
        Picker::open(field.name.clone(), rows, move |ix, _, cx| {
            let Some(value) = values.get(ix) else { return };
            this.update(cx, |this, cx| {
                if let Err(e) = this.save_field(&edit, value.clone(), cx) { this.report(e.into(), cx); }
            }).ok(); // window closed
        }, window, cx);
    }
}
