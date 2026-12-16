//! The entity type editor: a type's name, its groups ([`groups`]) and its fields
//! (`codex/types/<id>.toml`, `docs/design/file-formats/entity-sheets.md`).
//!
//! Each field is a row: key, kind, the kind's settings (options for a
//! choice; target type and "multiple" for a reference) and help text, with
//! buttons to reorder or remove it. Anything else in the type file, at the
//! top level or in a field, is kept as it is. Tab and Shift-Tab move between
//! the controls.

use std::collections::HashMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{Select, SelectEvent};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{EntityType, FieldDef, FieldKind, RESERVED_FOLDERS, RESERVED_KEYS};

use crate::sheet::{Choice, ChoiceState, choice_state, form_row, tab_moves_focus};

mod groups;

use groups::GroupRow;

pub const CONTEXT: &str = "TypeEditor";

/// Width of the editor's column: rows are wider than a sheet's.
const WIDTH: f32 = 880.;

/// The sheets that use a type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypeUsage {
    pub entities: usize,
    /// How many sheets name each group, by id.
    pub groups: HashMap<String, usize>,
}

pub enum TypeEditorEvent {
    /// The definition changed; the workspace saves after a pause.
    Changed,
}

/// One field of the type, as edited.
struct Row {
    /// Stable across reordering, for element ids.
    uid: usize,
    /// The field as loaded, for what the row doesn't edit (`extra`); its
    /// `kind`, `to` and `multiple` are kept current.
    def: FieldDef,
    key: Entity<InputState>,
    kind: Entity<ChoiceState>,
    options: Entity<InputState>,
    to: Entity<ChoiceState>,
    help: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

pub struct TypeEditor {
    id: Slug,
    ty: EntityType,
    usage: TypeUsage,
    name: Entity<InputState>,
    plural: Entity<InputState>,
    icon: Entity<InputState>,
    groups: Vec<GroupRow>,
    rows: Vec<Row>,
    next_uid: usize,
    /// Every type, as `(id, name)`, for reference targets.
    types: Vec<(Slug, String)>,
    /// The reference target selects need new choices (set in render, which
    /// has a window).
    types_changed: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TypeEditorEvent> for TypeEditor {}

impl TypeEditor {
    /// `usage` is how many sheets use the type, shown for context.
    pub fn new(id: Slug, ty: EntityType, usage: TypeUsage, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |value: String, placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value));
            let subscription = cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    Self::changed(cx);
                }
            });
            (input, subscription)
        };
        let (name, s1) = input(ty.name.clone(), "Name", window, cx);
        let (plural, s2) = input(ty.plural.to_string(), "characters", window, cx);
        let (icon, s3) = input(ty.icon.clone().unwrap_or_default(), "Optional", window, cx);
        let mut this = Self {
            id,
            ty: ty.clone(),
            usage,
            name,
            plural,
            icon,
            groups: Vec::new(),
            rows: Vec::new(),
            next_uid: 0,
            types: Vec::new(),
            types_changed: false,
            _subscriptions: vec![s1, s2, s3],
        };
        for def in ty.groups {
            let row = this.build_group(Some(def), window, cx);
            this.groups.push(row);
        }
        for def in ty.fields {
            let row = this.build_row(def, window, cx);
            this.rows.push(row);
        }
        this
    }

    fn build_row(&mut self, def: FieldDef, window: &mut Window, cx: &mut Context<Self>) -> Row {
        let uid = self.next_uid;
        self.next_uid += 1;
        let input = |value: String, placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value))
        };
        let key = input(def.key.clone(), "key", window, cx);
        let options = input(def.options.join(", "), "Options, comma-separated", window, cx);
        let help = input(def.help.clone(), "Help text (optional)", window, cx);
        let kinds = FieldKind::ALL.iter().map(|k| Choice::new(k.label(), Some(k.key().to_owned()))).collect();
        let kind = choice_state(kinds, Some(def.kind.key().to_owned()), window, cx);
        let to = choice_state(self.target_choices(def.to.as_ref()), def.to.as_ref().map(|t| t.to_string()), window, cx);

        let mut subscriptions: Vec<Subscription> = [&key, &options, &help]
            .into_iter()
            .map(|input| {
                cx.subscribe(input, |_, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        Self::changed(cx);
                    }
                })
            })
            .collect();
        subscriptions.push(cx.subscribe(&kind, move |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
            let SelectEvent::Confirm(value) = event;
            let kind = value.clone().flatten().and_then(|v| FieldKind::ALL.into_iter().find(|k| k.key() == v));
            if let Some(row) = this.row_mut(uid)
                && let Some(kind) = kind
                && row.def.kind != kind
            {
                row.def.kind = kind;
                Self::changed(cx);
            }
        }));
        subscriptions.push(cx.subscribe(&to, move |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
            let SelectEvent::Confirm(value) = event;
            let to = value.clone().flatten().and_then(|v| Slug::new(v).ok());
            if let Some(row) = this.row_mut(uid)
                && row.def.to != to
            {
                row.def.to = to;
                Self::changed(cx);
            }
        }));
        Row { uid, def, key, kind, options, to, help, _subscriptions: subscriptions }
    }

    fn row_mut(&mut self, uid: usize) -> Option<&mut Row> {
        self.rows.iter_mut().find(|r| r.uid == uid)
    }

    /// Choices for a reference's target: any entity, or one type. A target
    /// that isn't a known type stays selectable.
    fn target_choices(&self, current: Option<&Slug>) -> Vec<Choice> {
        let mut choices = vec![Choice::new("Any entry", None)];
        choices.extend(self.types.iter().map(|(id, name)| Choice::new(name.clone(), Some(id.to_string()))));
        if let Some(current) = current.filter(|c| !self.types.iter().any(|(id, _)| id == *c)) {
            choices.push(Choice::new(current.to_string(), Some(current.to_string())));
        }
        choices
    }

    fn changed(cx: &mut Context<Self>) {
        cx.emit(TypeEditorEvent::Changed);
        cx.notify();
    }

    pub fn id(&self) -> &Slug {
        &self.id
    }

    pub fn set_id(&mut self, id: Slug, cx: &mut Context<Self>) {
        self.id = id;
        cx.notify();
    }

    /// Every entity type in the project, as `(id, name)`, offered as
    /// targets of reference fields. Call after opening and when types change.
    pub fn set_types(&mut self, types: Vec<(Slug, String)>, cx: &mut Context<Self>) {
        if types != self.types {
            self.types = types;
            self.types_changed = true;
            cx.notify();
        }
    }

    /// After sheets of this type were added, removed or moved to a group.
    pub fn set_usage(&mut self, usage: TypeUsage, cx: &mut Context<Self>) {
        self.usage = usage;
        self.keep_used_group_ids(cx);
        cx.notify();
    }

    /// The definition as edited, or why it can't be saved yet (an empty
    /// name, a duplicate or invalid field key, an invalid plural).
    pub fn entity_type(&self, cx: &App) -> Result<EntityType, String> {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
        let name = text(&self.name);
        if name.is_empty() {
            return Err("The type needs a name.".into());
        }
        let plural = text(&self.plural);
        if plural.is_empty() {
            return Err("The type needs a folder name (plural).".into());
        }
        let plural = Slug::new(plural.clone()).map_err(|_| {
            format!("“{plural}” can't be a folder name: use lowercase letters, digits and single dashes.")
        })?;
        if RESERVED_FOLDERS.contains(&plural.as_str()) {
            return Err(format!("“{plural}” is a folder of the Codex's own; choose another folder name."));
        }
        let icon = Some(text(&self.icon)).filter(|i| !i.is_empty());

        let groups = self.group_defs(cx)?;
        let mut fields: Vec<FieldDef> = Vec::with_capacity(self.rows.len());
        for (n, row) in self.rows.iter().enumerate() {
            let key = text(&row.key);
            if key.is_empty() {
                return Err(format!("Field {} needs a key.", n + 1));
            }
            if !key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
                return Err(format!("Field key “{key}” can only use lowercase letters, digits and underscores."));
            }
            if RESERVED_KEYS.contains(&key.as_str()) {
                return Err(format!("“{key}” is used by every entry; choose another key."));
            }
            if fields.iter().any(|f| f.key == key) {
                return Err(format!("Two fields use the key “{key}”."));
            }
            let mut def = row.def.clone();
            def.key = key;
            def.help = text(&row.help);
            def.options = Vec::new();
            if def.kind == FieldKind::Enum {
                def.options = split_list(&row.options.read(cx).value());
                if def.options.is_empty() {
                    return Err(format!("Field “{}” is a choice and needs at least one option.", def.key));
                }
            }
            if def.kind != FieldKind::Ref {
                def.to = None;
                def.multiple = false;
            }
            fields.push(def);
        }
        Ok(EntityType { id: self.ty.id.clone(), name, plural, icon, groups, fields, extra: self.ty.extra.clone() })
    }

    /// Focus the name field.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }

    // ---- Edits ----------------------------------------------------------

    /// Add an empty field at the end and focus its key.
    pub fn add_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.build_row(FieldDef::new("", FieldKind::Text), window, cx);
        row.key.update(cx, |key, cx| key.focus(window, cx));
        self.rows.push(row);
        Self::changed(cx);
    }

    fn remove_field(&mut self, uid: usize, cx: &mut Context<Self>) {
        self.rows.retain(|r| r.uid != uid);
        Self::changed(cx);
    }

    /// Move a field up (`-1`) or down (`1`).
    fn move_field(&mut self, uid: usize, by: isize, cx: &mut Context<Self>) {
        let Some(ix) = self.rows.iter().position(|r| r.uid == uid) else { return };
        let Some(to) = ix.checked_add_signed(by).filter(|to| *to < self.rows.len()) else { return };
        self.rows.swap(ix, to);
        Self::changed(cx);
    }

    fn set_multiple(&mut self, uid: usize, multiple: bool, cx: &mut Context<Self>) {
        if let Some(row) = self.row_mut(uid) {
            row.def.multiple = multiple;
            Self::changed(cx);
        }
    }

    // ---- Rendering ------------------------------------------------------

    fn render_row(&self, n: usize, row: &Row, cx: &mut Context<Self>) -> impl IntoElement {
        let uid = row.uid;
        let theme = cx.theme();
        let last = n + 1 == self.rows.len();
        let settings = match row.def.kind {
            FieldKind::Enum => Some(div().flex_1().min_w_0().child(Input::new(&row.options).small()).into_any_element()),
            FieldKind::Ref => Some(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(div().w(px(180.)).child(Select::new(&row.to).small().menu_width(px(220.))))
                    .child(
                        Checkbox::new(("multiple", uid))
                            .label("Multiple")
                            .tooltip("The field can link to more than one entry")
                            .checked(row.def.multiple)
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| this.set_multiple(uid, *checked, cx))),
                    )
                    .into_any_element(),
            ),
            FieldKind::Text | FieldKind::Longtext | FieldKind::Number | FieldKind::List | FieldKind::Date => None,
        };
        v_flex()
            .gap_1()
            .py_2()
            .when(n > 0, |this| this.border_t_1().border_color(theme.border))
            .child(
                h_flex()
                    .gap_2()
                    .child(div().w(px(180.)).flex_none().child(Input::new(&row.key).small()))
                    .child(div().w(px(130.)).flex_none().child(Select::new(&row.kind).small().menu_width(px(160.))))
                    .children(settings)
                    .when(!matches!(row.def.kind, FieldKind::Enum | FieldKind::Ref), |this| this.child(div().flex_1()))
                    .child(
                        h_flex()
                            .flex_none()
                            .child(
                                Button::new(("up", uid))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::ArrowUp)
                                    .tooltip(if n == 0 { "It is first already" } else { "Move up" })
                                    .disabled(n == 0)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.move_field(uid, -1, cx))),
                            )
                            .child(
                                Button::new(("down", uid))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::ArrowDown)
                                    .tooltip(if last { "It is last already" } else { "Move down" })
                                    .disabled(last)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.move_field(uid, 1, cx))),
                            )
                            .child(
                                Button::new(("remove", uid))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Delete)
                                    .tooltip("Remove field")
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_field(uid, cx))),
                            ),
                    ),
            )
            .child(Input::new(&row.help).small())
    }
}

/// Comma-separated values, trimmed, empties dropped.
fn split_list(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

impl Render for TypeEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.types_changed) {
            for row in &self.rows {
                let choices = self.target_choices(row.def.to.as_ref());
                let value = row.def.to.as_ref().map(|t| t.to_string());
                row.to.update(cx, |select, cx| {
                    select.set_items(choices, window, cx);
                    select.set_selected_value(&value, window, cx);
                });
            }
        }
        let error = self.entity_type(cx).err();
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let usage = match self.usage.entities {
            0 => "No entries use this type yet.".to_owned(),
            1 => "1 entry uses this type.".to_owned(),
            n => format!("{n} entries use this type."),
        };
        let header = v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .items_baseline()
                    .child(div().text_xl().font_semibold().child("Type"))
                    .child(div().text_xs().text_color(muted).child(format!("codex/types/{}.toml", self.id)))
                    .child(div().text_xs().text_color(muted).child(usage)),
            )
            .child(form_row("Name", cx).child(div().w(px(320.)).child(Input::new(&self.name).small())))
            .child(
                form_row("Plural", cx).child(
                    v_flex()
                        .gap_0p5()
                        .child(div().w(px(320.)).child(Input::new(&self.plural).small()))
                        .child(div().text_xs().text_color(muted).child(
                            "The folder under codex/ that holds entries of this type: lowercase letters, digits and dashes.",
                        )),
                ),
            )
            .child(
                form_row("Icon", cx).child(
                    v_flex()
                        .gap_0p5()
                        .child(div().w(px(320.)).child(Input::new(&self.icon).small()))
                        .child(div().text_xs().text_color(muted).child(
                            "Shown in the binder: the name of a Lucide icon (lucide.dev), such as user, map or sailboat.",
                        )),
                ),
            );
        let rows: Vec<_> =
            self.rows.iter().enumerate().map(|(n, row)| self.render_row(n, row, cx).into_any_element()).collect();
        let fields = v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .pt_3()
                    .pb_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().font_semibold().text_sm().child("Fields"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("Key, kind, its settings, and help shown under the field in each entry."),
                    ),
            )
            .children(rows)
            .when(self.rows.is_empty(), |this| {
                this.child(div().py_2().text_sm().text_color(muted).child("No fields yet."))
            })
            .child(
                h_flex().pt_1().child(
                    Button::new("add-field")
                        .small()
                        .outline()
                        .icon(IconName::Plus)
                        .label("Add field")
                        .tooltip("Add a field to entries of this type")
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_field(window, cx))),
                ),
            );
        let column = v_flex()
            .w_full()
            .max_w(px(WIDTH))
            .px_6()
            .py_4()
            .gap_2()
            .child(header)
            .children(error.map(|e| div().text_sm().text_color(danger).child(e)))
            .child(self.render_groups(cx))
            .child(fields);
        tab_moves_focus(
            div().id("type-editor").size_full().key_context(CONTEXT).flex().justify_center().child(column),
        )
        .overflow_y_scrollbar()
    }
}

#[cfg(test)]
mod tests;
