//! Entity sheets in the editor area: a form for the type's fields above the
//! sheet's prose (`docs/design/file-formats/entity-sheets.md`).
//!
//! The form edits the sheet's [`EntityMeta`] as the writer types; the
//! workspace reads it back with [`EntitySheet::meta`] when it saves. Each
//! field kind has its own control (see [`Control`]). Fields the type doesn't
//! define are shown read-only under "Other fields" and kept as they are.
//!
//! Keyboard: Tab and Shift-Tab move between the form's controls, including
//! out of a multi-line field; `entity_sheet::FocusFields` and
//! `entity_sheet::FocusProse` jump between the form and the prose.

use gpui_kit::component::input::{IndentInline, InputEvent, InputState, OutdentInline, TextareaState};
use gpui_kit::component::select::{SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{EntityMeta, EntityType, FieldDef, FieldKind, Provenance, RESERVED_KEYS};
use serde_json::{Map, Value};

use crate::codex::Cards;
use crate::create::Create;
use crate::editor::{SceneEditor, SceneEditorEvent, ViewMode};
use crate::inspector::StaleScene;

mod dates;
mod edits;
mod fields;
mod render;
#[cfg(test)]
mod tests;

pub const CONTEXT: &str = "EntitySheet";
/// The form above the prose, for bindings that apply only there.
pub const FIELDS_CONTEXT: &str = "EntitySheetFields";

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
    /// The writer finished typing a name or its aliases.
    NamesFinished,
    /// The prose editor's selection moved.
    SelectionChanged,
    /// The writer asked to open another entity (a reference field, a link),
    /// here or in the other pane.
    OpenEntity { id: Slug, to_side: bool },
    /// The writer typed the name of something new in a field's picker, or
    /// asked to add a name in the prose to the Codex.
    Create(Create),
    /// The writer asked to make a name in the prose another name of an entry.
    AddAlias(Slug, String),
    /// The writer asked to accept a word as spelled right in this project.
    AddToDictionary(String),
    /// The writer checked the stale entity against its changed scenes.
    MarkUpToDate(Slug),
    /// Choose the date in this field in a panel.
    ChooseDate(usize),
}

impl EntitySheetEvent {
    /// The writer asked for something, so they are in this sheet.
    pub fn is_request(&self) -> bool {
        match self {
            Self::Changed | Self::NamesFinished | Self::SelectionChanged => false,
            Self::OpenEntity { .. }
            | Self::Create(_)
            | Self::AddAlias(..)
            | Self::AddToDictionary(_)
            | Self::MarkUpToDate(_)
            | Self::ChooseDate(_) => true,
        }
    }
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
    pub(crate) editing_names: bool,
    /// The group it is in, if its type has any (or it names one).
    group: Option<Entity<ChoiceState>>,
    /// [`Self::set_group`] was called: the select needs the new value (set
    /// in render, which has a window).
    group_changed: bool,
    fields: Vec<Field>,
    /// Fields the type doesn't define, as `(label, text)`.
    others: Vec<(String, String)>,
    body: Entity<SceneEditor>,
    /// The scenes that changed since the entity was derived from them.
    stale: Vec<StaleScene>,
    /// In focus mode the header and the form are hidden, unless the writer
    /// went to the form (`FocusFields`) until they go back (`FocusProse`).
    form_open: bool,
    /// For a note with fields, which isn't an entity: its template, as the
    /// file has it (`workspace/notes.rs`).
    note: Option<String>,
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
                    // Findings are about scenes; a sheet's text has none.
                    SceneEditorEvent::TitleChanged(_) | SceneEditorEvent::Finding(_) => return,
                    // Sheets have no annotations; nothing else to save.
                    SceneEditorEvent::Changed | SceneEditorEvent::AnnotationsChanged => EntitySheetEvent::Changed,
                    SceneEditorEvent::AddToDictionary(word) => EntitySheetEvent::AddToDictionary(word.clone()),
                    SceneEditorEvent::Create(create) => EntitySheetEvent::Create(create.clone()),
                    SceneEditorEvent::AddAlias(id, name) => EntitySheetEvent::AddAlias(id.clone(), name.clone()),
                    SceneEditorEvent::SelectionChanged => EntitySheetEvent::SelectionChanged,
                    SceneEditorEvent::OpenEntity { id, to_side } => {
                        EntitySheetEvent::OpenEntity { id: id.clone(), to_side: *to_side }
                    }
                })
            }),
            cx.subscribe(&name, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.name_edited(cx);
                }
                this.name_input(event, cx);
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
        let group = Self::group_choices(&meta, ty.as_ref()).map(|choices| {
            let select = choice_state(choices, meta.group.clone(), window, cx);
            subscriptions.push(cx.subscribe(&select, |this, _, event: &SelectEvent<Vec<Choice>>, cx| {
                let SelectEvent::Confirm(value) = event;
                this.pick_group(value.clone().flatten(), cx);
            }));
            select
        });
        let others = fields::other_fields(&meta, ty.as_ref())
            .into_iter()
            .map(|(key, text)| (fields::humanize(&key), text))
            .collect();

        let mut this = Self {
            meta,
            ty,
            cards,
            name,
            editing_names: false,
            group,
            group_changed: false,
            fields,
            others,
            body,
            stale: Vec::new(),
            form_open: false,
            note: None,
            _subscriptions: subscriptions,
        };
        // Show why a stored number won't parse, without changing it.
        for field in &mut this.fields {
            if field.def.kind == FieldKind::Number
                && let Control::Line(input) = &field.control
            {
                let text = input.read(cx).value();
                field.error = fields::parse_number(&text).err().map(Into::into);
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
            FieldKind::Text | FieldKind::Longtext | FieldKind::Enum | FieldKind::Ref => "",
        };
        let line = |text: String, window: &mut Window, cx: &mut Context<Self>| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(text));
            let subscription = cx.subscribe(&input, move |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.field_edited(ix, cx);
                }
                if this.fields.get(ix).is_some_and(|f| f.def.key == "aliases") {
                    this.name_input(event, cx);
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
                    let Some(key) = this.fields.get(ix).map(|f| f.def.key.clone()) else { return };
                    this.apply(&key, value, cx);
                });
                (Control::Choice(select), Some(subscription))
            }
            FieldKind::Ref => (Control::Ref, None),
        };
        (Field { def, control, error: None, date_base }, subscription)
    }

    /// Show the fields of a note with this template: the header says so, and
    /// leaves out what only an entity has.
    pub fn show_as_note(&mut self, template: String) {
        self.note = Some(template);
    }

    /// After the note was renamed: its name is its file's.
    pub fn set_note_name(&mut self, name: String, cx: &mut Context<Self>) {
        self.meta.name = name;
        cx.notify();
    }

    pub fn id(&self) -> &Slug {
        &self.meta.id
    }

    /// The metadata as edited in the form.
    pub fn meta(&self, _cx: &App) -> EntityMeta {
        self.meta.clone()
    }

    /// The type the form was made from.
    pub fn entity_type(&self) -> Option<&EntityType> {
        self.ty.as_ref()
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
            // A note's name isn't edited here.
            None if self.note.is_some() => self.focus(window, cx),
            None => self.focus_name(window, cx),
        }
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
