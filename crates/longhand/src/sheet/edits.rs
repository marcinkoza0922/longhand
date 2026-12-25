//! Edits on an entity sheet: the name, the fields, references picked and
//! removed, and moving focus between the fields and the prose.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::FieldKind;
use serde_json::Value;

use super::{Control, EntitySheet, EntitySheetEvent, FocusFields, FocusPreviousField, FocusProse, fields};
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
        if self.syncing_name {
            return;
        }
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

    pub(super) fn field_edited(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get(ix) else { return };
        let text = match &field.control {
            Control::Line(input) => input.read(cx).value().to_string(),
            Control::Long(input) => input.read(cx).value().to_string(),
            Control::Choice(_) | Control::RefSelect(_) | Control::Bool | Control::List(_) | Control::Ref => return,
        };
        let (kind, key) = (field.def.kind, field.def.key.clone());
        let value = match kind {
            FieldKind::Number => fields::number(&field.def, &text),
            FieldKind::Quantity => fields::parse_quantity(&text),
            FieldKind::Date => Ok(self.read_date(ix, &text, window, cx)),
            FieldKind::Time => self.read_time(ix, &text),
            FieldKind::Text | FieldKind::Longtext => Ok(fields::text_value(&text)),
            FieldKind::Enum if field.def.allow_custom => Ok(fields::text_value(&text)),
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
            | FieldKind::Travel => {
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
            let is_name_part = matches!(
                key.as_str(),
                longhand_core::entity::FIRST_NAME_KEY | longhand_core::entity::LAST_NAME_KEY
            );
            let prev_composed = is_name_part
                .then(|| longhand_core::entity::entity_composed_name(&self.meta))
                .flatten();
            self.apply(&key, value, cx);
            if is_name_part && self.note.is_none() {
                let old_name = self.meta.name.clone();
                longhand_core::entity::sync_name_from_parts(&mut self.meta, prev_composed.as_deref());
                if self.meta.name != old_name {
                    let next = self.meta.name.clone();
                    self.syncing_name = true;
                    self.name.update(cx, |input, cx| input.set_value(next, window, cx));
                    self.syncing_name = false;
                    self.editing_names = true;
                    cx.emit(EntitySheetEvent::Changed);
                }
            }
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
        if let Some(Control::RefSelect(select)) = self.fields.get(ix).map(|f| &f.control) {
            let select = select.clone();
            if std::mem::take(&mut self.refs_dirty) {
                self.refresh_ref_selects(window, cx);
            }
            select.update(cx, |state, cx| state.open(window, cx));
            return;
        }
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
            if def.kind == FieldKind::Thread {
                Picker::open_or_create(
                    format!("{}: choose a thread…", def.label()),
                    items,
                    "New thread",
                    move |picked, _, cx| {
                        sheet
                            .update(cx, |s, cx| match picked {
                                Picked::Item(index) => {
                                    if let Some(id) = ids.get(index) {
                                        s.put_ref(ix, id.clone(), multiple, cx);
                                    }
                                }
                                Picked::New(name) => {
                                    let this = cx.entity().downgrade();
                                    cx.emit(EntitySheetEvent::Create(Create::new(
                                        crate::create::What::Thread,
                                        name,
                                        move |id, _, cx| {
                                            this.update(cx, |s, cx| s.put_ref(ix, Some(id.to_string()), multiple, cx))
                                                .ok();
                                        },
                                    )));
                                }
                            })
                            .ok(); // sheet closed
                    },
                    window,
                    cx,
                );
            } else {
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
            }
            return;
        }
        let mut cards: Vec<_> = self
            .cards
            .values()
            .filter(|card| def.to.as_ref().is_none_or(|to| card.matches_type(to)))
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
    pub(super) fn put_ref(&mut self, ix: usize, target: Option<String>, multiple: bool, cx: &mut Context<Self>) {
        let mut ids = if multiple { self.ref_ids(ix) } else { Vec::new() };
        ids.extend(target);
        self.set_refs(ix, ids, cx);
    }

    #[cfg(test)]
    pub(crate) fn pick_field_by_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = self.fields.iter().position(|f| f.def.key == key) {
            self.pick_ref(ix, window, cx);
        }
    }

    /// The display name of a type, from any card of that type.
    pub(super) fn type_name(&self, ty: &Slug) -> Option<String> {
        self.cards.values().find(|c| &c.type_id == ty).map(|c| c.type_name.clone())
    }

    pub(super) fn open_ref(&mut self, ix: usize, id: &str, cx: &mut Context<Self>) {
        self.open_ref_to_side(ix, id, false, cx);
    }

    pub(super) fn open_ref_to_side(&mut self, ix: usize, id: &str, to_side: bool, cx: &mut Context<Self>) {
        use crate::binder::BinderRef;
        let Some(field) = self.fields.get(ix) else {
            return;
        };
        let Ok(target) = Slug::new(id) else { return };
        match field.def.kind {
            FieldKind::Scene => cx.emit(EntitySheetEvent::OpenManuscript(BinderRef::Scene(target))),
            FieldKind::Section => cx.emit(EntitySheetEvent::OpenManuscript(BinderRef::Section(target))),
            FieldKind::Thread => cx.emit(EntitySheetEvent::OpenManuscript(BinderRef::Thread(target))),
            FieldKind::Ref => cx.emit(EntitySheetEvent::OpenEntity { id: target, to_side }),
            FieldKind::Enum
            | FieldKind::List
            | FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Number
            | FieldKind::Quantity
            | FieldKind::Date
            | FieldKind::Time
            | FieldKind::Bool
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => {}
        }
    }

    #[cfg(test)]
    pub(super) fn open_entity(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Ok(id) = Slug::new(id) {
            cx.emit(EntitySheetEvent::OpenEntity { id, to_side: false });
        }
    }

    pub(super) fn on_focus_fields(&mut self, _: &FocusFields, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_view_mode() {
            self.apply_mode(super::SheetMode::Edit, cx);
        }
        self.form_open = true;
        self.fields_collapsed = false;
        self.body.update(cx, |body, _| body.set_inline_document(true));
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.focus_fields(window, cx);
        cx.notify();
    }

    pub(super) fn on_focus_prose(&mut self, _: &FocusProse, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_view_mode() {
            self.apply_mode(super::SheetMode::Edit, cx);
        }
        self.form_open = false;
        let focus_mode = self.body.read(cx).focus_mode();
        self.body.update(cx, |body, _| body.set_inline_document(!focus_mode));
        self.scroll_to_caret = !focus_mode;
        self.focus(window, cx);
        cx.notify();
    }

    pub(super) fn on_focus_previous_field(
        &mut self,
        _: &FocusPreviousField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.body.read(cx).text_focused(window, cx) {
            cx.propagate();
            return;
        }
        let show_form = !self.body.read(cx).focus_mode() || self.form_open;
        if show_form {
            window.focus_prev(cx);
        }
    }
}
