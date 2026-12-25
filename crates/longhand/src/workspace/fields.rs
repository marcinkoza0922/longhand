//! Planning field edits. Every editor retains its original target, schema and
//! value, so a stale dialog cannot replace a concurrent change.

use gpui_kit::*;
use longhand_core::fields::{Field, FieldKind, Values};
use serde_json::Value;

use super::Workspace;
use crate::binder::BinderRef;
use crate::inspector::FieldRow;
use crate::manuscript::model::{Manuscript, custom::{self, Condition}};
use crate::picker::{Picker, PickerItem};

struct Edit {
    target: BinderRef,
    field: Field,
    before: Option<Value>,
}

impl Workspace {
    pub(super) fn filter_field(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let fields = &self.project.manifest.manuscript.fields;
        let Some(field) = fields.iter().find(|f| custom::id(f) == id).cloned() else {
            return self.report("That field has been removed.".into(), cx);
        };
        let initial = match self.planning.filters.custom.get(id) {
            Some(Condition::Contains(input) | Condition::Range { input, .. }) => input.clone(),
            Some(Condition::Missing | Condition::Any(_)) | None => String::new(),
        };
        let detail = if matches!(field.kind, FieldKind::Date | FieldKind::Number) {
            "Enter one value or an inclusive range (start..end). You may leave one end open."
        } else {
            "Enter text to find anywhere in the field. Capitalization doesn't matter."
        };
        self.prompt(format!("Filter by {}", field.name), detail, initial, "Preview", move |this, text, window, cx| {
            let mut filters = this.planning.filters.clone();
            filters.custom.insert(custom::id(&field), Condition::parse(&this.project, &field, &text)?);
            let scope = if let Some(BinderRef::Section(id)) = this.pane.target() { Some(id) } else { None };
            let book = Manuscript::in_section(&this.project, &this.pending_meta, scope);
            let count = book.scenes.iter().filter(|s| filters.matches(s)).count();
            let item = PickerItem::new(format!("Apply filter · {count} of {} scenes", book.scenes.len()))
                .detail(format!("{} · {text}", field.name));
            let workspace = cx.entity().downgrade();
            // Open after the prompt restores focus and closes its dialog.
            window.defer(cx, move |window, cx| {
                Picker::open("Apply filter…", vec![item], move |_, _, cx| {
                    workspace.update(cx, |this, cx| this.filter_scenes(filters.clone(), cx)).ok(); // Window closed.
                }, window, cx);
            });
            Ok(())
        }, window, cx);
    }

    pub(super) fn has_section_fields(&self) -> bool {
        let Some(BinderRef::Section(id)) = self.pane.target() else { return false };
        self.project.structure.section(id).is_some_and(|s| {
            self.project
                .manifest
                .manuscript
                .fields
                .iter()
                .any(|f| f.on_level(&s.level) || f.target == "level:folder")
        })
    }

    fn answers(&self, target: &BinderRef) -> Option<(String, Option<longhand_core::Slug>, &Values)> {
        if let BinderRef::Section(id) = target {
            let s = self.project.structure.section(id)?;
            return Some((format!("level:{}", s.level), None, &s.custom));
        }
        let BinderRef::Scene(id) = target else { return None };
        if let Some(s) = self.project.structure.section_of(id)
            && !s.uses_scene_fields(self.project.levels())
        {
            return Some((format!("level:{}", s.level), None, &s.custom));
        }
        let leaf = self.project.scene_level(id).map(|l| l.id.clone());
        let kind = leaf.as_ref().map_or_else(|| "scene".into(), |l| format!("level:{l}"));
        let meta = self.pending_meta.get(id).unwrap_or(self.project.scene(id)?.meta());
        Some((kind, leaf, &meta.custom))
    }

    pub(super) fn field_rows(&self) -> Vec<FieldRow> {
        let Some(target) = self.inspected() else { return vec![] };
        let Some((kind, leaf, values)) = self.answers(&target) else { return vec![] };
        let is_scene = leaf.is_some() || kind == "scene";
        let matches = |f: &&Field| {
            if is_scene {
                f.matches_leaf(leaf.as_ref())
            } else {
                f.target == kind || f.target == "level:folder"
            }
        };
        self.project.manifest.manuscript.fields.iter().filter(matches).map(|f| {
            let value = values.get(&f.key);
            let error = value.and_then(|v| f.validate(&self.project, v).err()).map(|e| e.to_string());
            FieldRow {
                key: f.key.clone(), name: f.name.clone(), help: {
                    let mut help = f.help.clone();
                    if let BinderRef::Scene(id) | BinderRef::Section(id) = &target
                        && let Some(p) = self.project.assessment(&f.target,id,&f.key) {
                        let label = if value.map(Value::to_string).as_deref() == Some(&p.proposed) {
                            "Accepted assessment"
                        } else { "Earlier assessment · edited since" };
                        help.push_str(&format!("\n{label} · {} · {} · {}\n{}",p.author,p.proposed,p.task.as_deref().unwrap_or(&p.created),p.explanation()));
                    }
                    help
                },
                value: value.map(|v| f.display(&self.project, v)),
                bool_value: (f.kind == FieldKind::Bool).then(|| value.and_then(Value::as_bool)),
                error,
            }
        }).collect()
    }

    fn field_edit(&self, target: BinderRef, key: &str) -> Option<Edit> {
        let (kind, leaf, values) = self.answers(&target)?;
        let is_scene = leaf.is_some() || kind == "scene";
        let field = self
            .project
            .manifest
            .manuscript
            .fields
            .iter()
            .find(|f| f.key == key && if is_scene { f.matches_leaf(leaf.as_ref()) } else { f.target == kind })?
            .clone();
        Some(Edit { target, field, before: values.get(key).cloned() })
    }

    fn save_field(&mut self, edit: &Edit, value: Option<Value>, cx: &mut Context<Self>) -> Result<(), String> {
        self.save_both(cx)?;
        let key = &edit.field.key;
        if self.field_edit(edit.target.clone(), key).is_none_or(|now| now.field != edit.field || now.before != edit.before) {
            return Err("The field changed. Reopen it to see the current answer.".into());
        }
        if let BinderRef::Scene(id) = &edit.target {
            self.project.set_scene_field(id, key, value)
        } else if let BinderRef::Section(id) = &edit.target {
            self.project.set_section_field(id, key, value)
        } else {
            return Err("Choose a scene or section.".into());
        }.map_err(|e| e.to_string())?;
        self.inspector_dirty = true;
        self.refresh_planning(cx);
        self.search_changed(cx);
        self.schedule_commit(cx);
        cx.notify();
        Ok(())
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
            | FieldKind::Lexicon => {}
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
