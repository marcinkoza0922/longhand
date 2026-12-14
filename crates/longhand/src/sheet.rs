//! Entity sheets in the editor area: a form for the type's fields above the
//! sheet's prose (`docs/design.md` §3, Entity sheets).
//!
//! The form edits the sheet's [`EntityMeta`] as the writer types; the
//! workspace reads it back with [`EntitySheet::meta`] when it saves. Each
//! field kind has its own control (see [`Control`]). Fields the type doesn't
//! define are shown read-only under "Other fields" and kept as they are.
//!
//! Keyboard: Tab and Shift-Tab move between the form's controls, including
//! out of a multi-line field; `entity_sheet::FocusFields` and
//! `entity_sheet::FocusProse` jump between the form and the prose.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{
    IndentInline, Input, InputEvent, InputState, OutdentInline, Textarea, TextareaState,
};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{EntityMeta, EntityType, FieldDef, FieldKind, Provenance, RESERVED_KEYS};
use serde_json::{Map, Value};

use crate::bible::Cards;
use crate::editor::{SceneEditor, SceneEditorEvent, ViewMode};
use crate::inspector::StaleScene;
use crate::picker::{Picker, PickerItem};

mod fields;
#[cfg(test)]
mod tests;

pub const CONTEXT: &str = "EntitySheet";
/// The form above the prose, for bindings that apply only there.
pub const FIELDS_CONTEXT: &str = "EntitySheetFields";

/// Width of the sheet's column, as the scene editor's.
const MEASURE: f32 = 720.;
/// Width of the label column in forms.
pub(crate) const LABEL_WIDTH: f32 = 128.;

actions!(
    entity_sheet,
    [
        /// Move focus to the entity sheet's fields.
        FocusFields,
        /// Move focus to the entity sheet's prose.
        FocusProse,
    ]
);

pub enum EntitySheetEvent {
    /// A field or the prose changed; the workspace saves after a pause.
    Changed,
    /// The prose editor's selection moved.
    SelectionChanged,
    /// The writer asked to open another entity (a reference field, a link).
    OpenEntity(Slug),
    /// The writer asked to accept a word as spelled right in this project.
    AddToDictionary(String),
    /// The writer checked the stale entity against its changed scenes.
    MarkUpToDate(Slug),
}

/// One choice in a select: a label and the value it stands for (`None` for
/// the empty choice).
#[derive(Clone)]
pub(crate) struct Choice {
    pub label: SharedString,
    pub value: Option<String>,
}

impl Choice {
    pub fn new(label: impl Into<SharedString>, value: Option<String>) -> Self {
        Self { label: label.into(), value }
    }
}

impl SelectItem for Choice {
    type Value = Option<String>;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

pub(crate) type ChoiceState = SelectState<Vec<Choice>>;

/// A select over `choices` with `value` selected.
pub(crate) fn choice_state(
    choices: Vec<Choice>,
    value: Option<String>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<ChoiceState> {
    cx.new(|cx| {
        let mut state = SelectState::new(choices, None, window, cx);
        state.set_selected_value(&value, window, cx);
        state
    })
}

/// How a field is edited.
enum Control {
    /// Text, number, list and date fields.
    Line(Entity<InputState>),
    /// Long text: grows with its content.
    Long(Entity<TextareaState>),
    /// Enum fields.
    Choice(Entity<ChoiceState>),
    /// References: buttons that open a picker. The ids are read from the
    /// metadata when drawn.
    Ref,
}

struct Field {
    def: FieldDef,
    control: Control,
    /// Why the control's text isn't applied (a number that doesn't parse).
    error: Option<SharedString>,
    /// For a date stored as a map: the map, so its other keys (`calendar`)
    /// survive edits of `at`.
    date_base: Option<Map<String, Value>>,
}

pub struct EntitySheet {
    meta: EntityMeta,
    ty: Option<EntityType>,
    cards: Cards,
    name: Entity<InputState>,
    fields: Vec<Field>,
    /// Fields the type doesn't define, as `(label, text)`.
    others: Vec<(String, String)>,
    body: Entity<SceneEditor>,
    /// The scenes that changed since the entity was derived from them.
    stale: Vec<StaleScene>,
    /// In focus mode the header and the form are hidden, unless the writer
    /// went to the form (`FocusFields`) until they go back (`FocusProse`).
    form_open: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<EntitySheetEvent> for EntitySheet {}

impl EntitySheet {
    /// `ty` is `None` when the sheet's type file is missing; the sheet then
    /// shows the fields it has as plain text.
    pub fn new(
        meta: EntityMeta,
        prose: &str,
        ty: Option<EntityType>,
        cards: Cards,
        view: ViewMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let body = cx.new(|cx| SceneEditor::new(prose, view, window, cx));
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name").default_value(meta.name.clone()));
        let mut subscriptions = vec![
            cx.subscribe(&body, |_, _, event: &SceneEditorEvent, cx| {
                cx.emit(match event {
                    // Sheets have no annotations; nothing else to save.
                    SceneEditorEvent::Changed | SceneEditorEvent::AnnotationsChanged => EntitySheetEvent::Changed,
                    SceneEditorEvent::AddToDictionary(word) => EntitySheetEvent::AddToDictionary(word.clone()),
                    SceneEditorEvent::SelectionChanged => EntitySheetEvent::SelectionChanged,
                    SceneEditorEvent::OpenEntity(id) => EntitySheetEvent::OpenEntity(id.clone()),
                })
            }),
            cx.subscribe(&name, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.name_edited(cx);
                }
            }),
        ];

        // A type file may name a reserved key (`name`) as a field; the
        // header edits those, so they get no row.
        let defs: Vec<FieldDef> = ty
            .iter()
            .flat_map(|t| t.fields.iter())
            .filter(|f| !RESERVED_KEYS.contains(&f.key.as_str()))
            .cloned()
            .collect();
        let mut fields = Vec::with_capacity(defs.len());
        for (ix, def) in defs.into_iter().enumerate() {
            let (field, subscription) = Self::build_field(ix, def, &meta, window, cx);
            fields.push(field);
            subscriptions.extend(subscription);
        }
        let others = fields::other_fields(&meta, ty.as_ref())
            .into_iter()
            .map(|(key, text)| (fields::humanize(&key), text))
            .collect();

        let mut this = Self {
            meta,
            ty,
            cards,
            name,
            fields,
            others,
            body,
            stale: Vec::new(),
            form_open: false,
            _subscriptions: subscriptions,
        };
        // Show why a stored number won't parse, without changing it.
        for ix in 0..this.fields.len() {
            if this.fields[ix].def.kind == FieldKind::Number
                && let Control::Line(input) = &this.fields[ix].control
            {
                let text = input.read(cx).value();
                this.fields[ix].error = fields::parse_number(&text).err().map(Into::into);
            }
        }
        this
    }

    fn build_field(
        ix: usize,
        def: FieldDef,
        meta: &EntityMeta,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Field, Option<Subscription>) {
        let value = fields::get(meta, &def.key);
        let mut date_base = None;
        let placeholder = match def.kind {
            FieldKind::List => "Comma-separated",
            FieldKind::Number => "Number",
            FieldKind::Date => "Date",
            _ => "",
        };
        let line = |text: String, window: &mut Window, cx: &mut Context<Self>| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(text));
            let subscription = cx.subscribe(&input, move |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.field_edited(ix, cx);
                }
            });
            (Control::Line(input), Some(subscription))
        };
        let (control, subscription) = match def.kind {
            FieldKind::Text | FieldKind::Number => line(value.as_ref().map(fields::scalar_text).unwrap_or_default(), window, cx),
            FieldKind::List => line(value.as_ref().map(fields::list_text).unwrap_or_default(), window, cx),
            FieldKind::Date => {
                date_base = fields::date_base(value.as_ref());
                line(value.as_ref().map(fields::date_text).unwrap_or_default(), window, cx)
            }
            FieldKind::Longtext => {
                let text = value.as_ref().map(fields::scalar_text).unwrap_or_default();
                let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 12).default_value(text));
                let subscription = cx.subscribe(&input, move |this, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.field_edited(ix, cx);
                    }
                });
                (Control::Long(input), Some(subscription))
            }
            FieldKind::Enum => {
                let current = value.as_ref().map(fields::scalar_text).filter(|s| !s.is_empty());
                let mut choices = vec![Choice::new("—", None)];
                choices.extend(def.options.iter().map(|o| Choice::new(o.clone(), Some(o.clone()))));
                // A value the type doesn't offer stays selectable, so it isn't lost.
                if let Some(current) = current.as_ref().filter(|c| !def.options.contains(c)) {
                    choices.push(Choice::new(format!("{current} (not an option)"), Some(current.clone())));
                }
                let select = choice_state(choices, current, window, cx);
                let subscription = cx.subscribe(&select, move |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
                    let SelectEvent::Confirm(value) = event;
                    let value = value.clone().flatten().map(Value::String);
                    let key = this.fields[ix].def.key.clone();
                    this.apply(&key, value, cx);
                });
                (Control::Choice(select), Some(subscription))
            }
            FieldKind::Ref => (Control::Ref, None),
        };
        (Field { def, control, error: None, date_base }, subscription)
    }

    pub fn id(&self) -> &Slug {
        &self.meta.id
    }

    /// The metadata as edited in the form.
    pub fn meta(&self, _cx: &App) -> EntityMeta {
        self.meta.clone()
    }

    pub fn prose(&self, cx: &App) -> String {
        self.body.read(cx).text(cx)
    }

    /// The prose editor, for word counts, cursor and modal state.
    pub fn body(&self) -> &Entity<SceneEditor> {
        &self.body
    }

    /// Enter or leave focus mode: only the prose shows.
    pub fn set_focus_mode(&mut self, on: bool, cx: &mut Context<Self>) {
        self.body.update(cx, |body, cx| body.set_focus_mode(on, cx));
        self.form_open = false;
        cx.notify();
    }

    /// After the project's entities change (names for reference fields, links).
    pub fn set_cards(&mut self, cards: Cards, cx: &mut Context<Self>) {
        self.cards = cards;
        cx.notify();
    }

    /// After the entity was saved or marked confirmed elsewhere; updates what
    /// the header shows without touching the form's inputs.
    pub fn set_provenance(&mut self, provenance: Provenance, cx: &mut Context<Self>) {
        self.meta.provenance = provenance;
        cx.notify();
    }

    /// Whether the entity is stale: the scenes that changed since it was
    /// derived from them (none if it isn't).
    pub fn set_stale(&mut self, stale: Vec<StaleScene>, cx: &mut Context<Self>) {
        if self.stale != stale {
            self.stale = stale;
            cx.notify();
        }
    }

    #[cfg(test)]
    pub fn stale_scenes(&self) -> &[StaleScene] {
        &self.stale
    }

    /// Focus the prose.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.body.update(cx, |b, cx| b.focus(window, cx));
    }

    /// Focus the name field, for a new entity.
    pub fn focus_name(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }

    /// Focus the first field of the form (the name if the type has none
    /// that takes focus directly).
    pub fn focus_fields(&self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.fields.iter().find_map(|field| match &field.control {
            Control::Line(input) => Some(input.read(cx).focus_handle(cx)),
            Control::Long(input) => Some(input.read(cx).focus_handle(cx)),
            Control::Choice(select) => Some(select.read(cx).focus_handle(cx)),
            Control::Ref => None,
        });
        match first {
            Some(handle) => handle.focus(window, cx),
            None => self.focus_name(window, cx),
        }
    }

    // ---- Edits ----------------------------------------------------------

    fn name_edited(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        // An empty name can't be saved; keep the last one until there's text.
        if name.is_empty() || name == self.meta.name {
            return;
        }
        self.meta.name = name;
        cx.emit(EntitySheetEvent::Changed);
        cx.notify();
    }

    fn field_edited(&mut self, ix: usize, cx: &mut Context<Self>) {
        let field = &self.fields[ix];
        let text = match &field.control {
            Control::Line(input) => input.read(cx).value().to_string(),
            Control::Long(input) => input.read(cx).value().to_string(),
            Control::Choice(_) | Control::Ref => return,
        };
        let value = match field.def.kind {
            FieldKind::Number => fields::parse_number(&text),
            FieldKind::List => Ok(fields::parse_list(&text)),
            FieldKind::Date => Ok(fields::date_value(field.date_base.as_ref(), &text)),
            _ => Ok(fields::text_value(&text)),
        };
        let key = field.def.key.clone();
        match value {
            Ok(value) => {
                self.fields[ix].error = None;
                self.apply(&key, value, cx);
            }
            Err(message) => self.fields[ix].error = Some(message.into()),
        }
        cx.notify();
    }

    /// Set a field, emitting `Changed` if that changed anything.
    fn apply(&mut self, key: &str, value: Option<Value>, cx: &mut Context<Self>) {
        let before = fields::get(&self.meta, key);
        fields::set(&mut self.meta, key, value);
        if fields::get(&self.meta, key) != before {
            cx.emit(EntitySheetEvent::Changed);
        }
        cx.notify();
    }

    fn ref_ids(&self, ix: usize) -> Vec<String> {
        fields::ref_ids(fields::get(&self.meta, &self.fields[ix].def.key).as_ref())
    }

    /// Set a reference field to `ids` (one at most unless it's `multiple`).
    fn set_refs(&mut self, ix: usize, ids: Vec<String>, cx: &mut Context<Self>) {
        let def = &self.fields[ix].def;
        let value = if def.multiple {
            Some(Value::Array(ids.into_iter().map(Value::String).collect()))
        } else {
            ids.into_iter().next().map(Value::String)
        };
        let key = def.key.clone();
        self.apply(&key, value, cx);
    }

    fn remove_ref(&mut self, ix: usize, id: &str, cx: &mut Context<Self>) {
        let mut ids = self.ref_ids(ix);
        ids.retain(|i| i != id);
        self.set_refs(ix, ids, cx);
    }

    /// Ask which entity a reference field should point to. For a list of
    /// references the pick is added; for one it replaces, and "None" clears it.
    fn pick_ref(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let def = &self.fields[ix].def;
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
    fn type_name(&self, ty: &Slug) -> Option<String> {
        self.cards.values().find(|c| &c.type_id == ty).map(|c| c.type_name.clone())
    }

    fn open_entity(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Ok(id) = Slug::new(id) {
            cx.emit(EntitySheetEvent::OpenEntity(id));
        }
    }

    fn on_focus_fields(&mut self, _: &FocusFields, window: &mut Window, cx: &mut Context<Self>) {
        self.form_open = true;
        self.focus_fields(window, cx);
        cx.notify();
    }

    fn on_focus_prose(&mut self, _: &FocusProse, window: &mut Window, cx: &mut Context<Self>) {
        self.form_open = false;
        self.focus(window, cx);
        cx.notify();
    }

    // ---- Rendering ------------------------------------------------------

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let type_name = match &self.ty {
            Some(ty) => ty.name.clone(),
            None => format!("{} (type not found)", self.meta.kind),
        };
        let badge = provenance_badge(self.meta.provenance, cx);
        let stale = (!self.stale.is_empty()).then(|| {
            let scenes: Vec<String> = (self.stale.iter())
                .map(|s| if s.missing { format!("{} (deleted)", s.title) } else { s.title.clone() })
                .collect();
            let id = self.meta.id.clone();
            h_flex()
                .debug_selector(|| "sheet-stale".into())
                .gap_2()
                .text_xs()
                .text_color(theme.warning)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(format!("● Scenes changed since this was written: {}", scenes.join(", "))),
                )
                .child(
                    Button::new("sheet-mark-up-to-date")
                        .outline()
                        .xsmall()
                        .label("Mark up to date")
                        .tooltip("It has been checked against these scenes")
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(EntitySheetEvent::MarkUpToDate(id.clone())))),
                )
        });
        v_flex()
            .gap_1()
            .child(Input::new(&self.name).appearance(false).large().px_0().text_2xl().font_semibold())
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(div().text_color(theme.foreground).child(type_name))
                    .child(self.meta.id.to_string())
                    .child(badge),
            )
            .children(stale)
    }

    fn render_field(&self, ix: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let field = &self.fields[ix];
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let control = match &field.control {
            Control::Line(input) => Input::new(input).small().into_any_element(),
            Control::Long(input) => Textarea::new(input).small().into_any_element(),
            Control::Choice(select) => {
                div().w(px(220.)).child(Select::new(select).small().menu_width(px(220.))).into_any_element()
            }
            Control::Ref => self.render_ref(ix, cx).into_any_element(),
        };
        form_row(fields::humanize(&field.def.key), cx)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(control)
                    .children(field.error.clone().map(|e| div().text_xs().text_color(danger).child(e)))
                    .when(!field.def.help.is_empty(), |this| {
                        this.child(div().text_xs().text_color(muted).child(field.def.help.clone()))
                    }),
            )
    }

    /// The name to show for a referenced id, and whether the entity exists.
    fn ref_label(&self, id: &str) -> (SharedString, bool) {
        match Slug::new(id).ok().and_then(|slug| self.cards.get(&slug)) {
            Some(card) => (card.name.clone().into(), true),
            None => (format!("{id} (missing)").into(), false),
        }
    }

    fn render_ref(&self, ix: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let def = &self.fields[ix].def;
        let ids = self.ref_ids(ix);
        let theme = cx.theme();
        let (danger, border) = (theme.danger, theme.border);
        let pick = cx.listener(move |this, _: &ClickEvent, window, cx| this.pick_ref(ix, window, cx));
        if def.multiple {
            let chips = ids.into_iter().enumerate().map(|(n, id)| {
                let (label, found) = self.ref_label(&id);
                let open = id.clone();
                let remove = id.clone();
                h_flex()
                    .gap_0p5()
                    .pl_1()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(border)
                    .child(
                        Button::new(SharedString::from(format!("ref-{ix}-open-{n}")))
                            .ghost()
                            .xsmall()
                            .label(label)
                            .when(!found, |this| this.text_color(danger))
                            .tooltip("Open")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_entity(&open, cx))),
                    )
                    .child(
                        Button::new(SharedString::from(format!("ref-{ix}-remove-{n}")))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip("Remove")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_ref(ix, &remove, cx))),
                    )
            });
            h_flex().flex_wrap().gap_1().children(chips).child(
                Button::new(SharedString::from(format!("ref-{ix}-add")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .label("Add…")
                    .tooltip("Choose an entry to add")
                    .on_click(pick),
            )
        } else {
            let current = ids.into_iter().next();
            let (label, found) = match &current {
                Some(id) => self.ref_label(id),
                None => ("None".into(), true),
            };
            h_flex()
                .gap_1()
                .child(
                    Button::new(SharedString::from(format!("ref-{ix}")))
                        .outline()
                        .small()
                        .label(label)
                        .when(!found, |this| this.text_color(danger))
                        .tooltip("Choose…")
                        .on_click(pick),
                )
                .children(current.map(|id| {
                    Button::new(SharedString::from(format!("ref-{ix}-open")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::ExternalLink)
                        .tooltip("Open")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_entity(&id, cx)))
                }))
        }
    }

    fn render_others(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let note = if self.ty.is_some() {
            "Not part of the type; kept as they are."
        } else {
            "The type file is missing; fields are kept as they are."
        };
        v_flex()
            .gap_1()
            .pt_2()
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .child(div().text_color(cx.theme().foreground).font_semibold().child("Other fields"))
                    .child(div().text_color(muted).child(note)),
            )
            .children(self.others.iter().map(|(label, text)| {
                form_row(label.clone(), cx).child(div().flex_1().min_w_0().py_0p5().text_sm().child(text.clone()))
            }))
    }
}

/// Who wrote a record, as sheets show it in their header: an unreviewed
/// (`agent`) one stands out.
pub(crate) fn provenance_badge(provenance: Provenance, cx: &App) -> Div {
    let theme = cx.theme();
    let (fg, border) = match provenance {
        Provenance::Agent => (theme.warning, theme.warning),
        Provenance::Confirmed => (theme.success, theme.border),
        Provenance::Human => (theme.muted_foreground, theme.border),
    };
    div()
        .px_1p5()
        .rounded(px(3.))
        .border_1()
        .border_color(border)
        .text_color(fg)
        .when(provenance == Provenance::Agent, |this| this.bg(theme.warning.opacity(0.12)).font_semibold())
        .child(provenance.label())
}

/// A form row: a label column, then whatever the caller adds.
pub(crate) fn form_row(label: impl Into<SharedString>, cx: &App) -> Div {
    h_flex().items_start().gap_3().child(
        div()
            .w(px(LABEL_WIDTH))
            .flex_none()
            .pt(px(5.))
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .truncate()
            .child(label.into()),
    )
}

/// Tab and Shift-Tab move focus within a form, also out of a multi-line
/// field (which would otherwise indent).
pub(crate) fn tab_moves_focus<E: InteractiveElement>(element: E) -> E {
    element
        .capture_action(|_: &IndentInline, window, cx| {
            window.focus_next(cx);
            cx.stop_propagation();
        })
        .capture_action(|_: &OutdentInline, window, cx| {
            window.focus_prev(cx);
            cx.stop_propagation();
        })
}

impl Render for EntitySheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let rows: Vec<_> = (0..self.fields.len()).map(|ix| self.render_field(ix, cx).into_any_element()).collect();
        let column = v_flex()
            .w_full()
            .max_w(px(MEASURE))
            .px_6()
            .gap_2()
            .children(rows)
            .when(!self.others.is_empty(), |this| this.child(self.render_others(cx)));
        let header = h_flex()
            .debug_selector(|| "entity-sheet-header".into())
            .flex_none()
            .justify_center()
            .key_context(FIELDS_CONTEXT)
            .child(div().w_full().max_w(px(MEASURE)).px_6().pt_4().pb_2().child(self.render_header(cx)));
        // As tall as the fields, at most 40% of the sheet, so the prose
        // always has room; the fields scroll inside it. (The scrollbar
        // wrapper takes this element's height, which would otherwise be
        // 100%.)
        let fields = div()
            .id("entity-sheet-fields")
            .key_context(FIELDS_CONTEXT)
            .flex_none()
            .h_auto()
            .max_h(relative(0.4))
            .pb_3()
            .flex()
            .justify_center()
            .child(column);
        let show_form = !self.body.read(cx).focus_mode() || self.form_open;
        v_flex()
            .size_full()
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_focus_fields))
            .on_action(cx.listener(Self::on_focus_prose))
            .when(show_form, |this| {
                this.child(tab_moves_focus(header))
                    .child(tab_moves_focus(fields).overflow_y_scrollbar())
                    .child(div().flex_none().h(px(1.)).bg(border))
            })
            .child(div().flex_1().min_h_0().child(self.body.clone()))
    }
}
