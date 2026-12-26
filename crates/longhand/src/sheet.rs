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

use std::collections::BTreeMap;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::select::{SelectEvent, SelectItem, SelectState};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{
    EntityMeta, EntityType, FieldDef, FieldKind, Provenance, RESERVED_KEYS, ResolvedAppearanceTable,
};
use serde_json::{Map, Value};

use crate::choice_select::ChoiceDelegate;
use crate::codex::Cards;
use crate::editor::{SceneEditor, SceneEditorEvent, ProseKind};
use crate::inspector::StaleScene;

mod appearance;
mod card;
mod changes;
mod controls;
mod dates;
mod edits;
mod events;
mod fields;
mod knowledge;
mod layout;
mod lexicon;
mod mode;
mod refs;
mod render;
mod schema;
mod structured;
mod travel;
mod view;
#[cfg(test)]
mod tests;

pub(crate) use card::{form_row, form_row_required, tab_moves_focus};
pub use events::EntitySheetEvent;
pub use knowledge::SheetKnowledge;
pub use mode::SheetMode;
pub(crate) use render::provenance_badge;
pub use travel::SheetTravel;

pub const CONTEXT: &str = "EntitySheet";
/// The form above the prose, for bindings that apply only there.
pub const FIELDS_CONTEXT: &str = "EntitySheetFields";
/// Read-only View mode on a Codex entry, for view shortcuts and scrolling.
pub const VIEW_CONTEXT: &str = "EntitySheetView";

actions!(
    entity_sheet,
    [
        /// Switch a Codex entry between View mode and Edit mode.
        ToggleEditMode,
        /// Move focus to the entity sheet's fields.
        FocusFields,
        /// Move focus to the entity sheet's prose.
        FocusProse,
        /// Move focus from the entity sheet's prose back to the previous field.
        FocusPreviousField,
        /// Scroll up in a Codex entry's View mode.
        ScrollUp,
        /// Scroll down in a Codex entry's View mode.
        ScrollDown,
        /// Scroll up by a page in a Codex entry's View mode.
        PageUp,
        /// Scroll down by a page in a Codex entry's View mode.
        PageDown,
    ]
);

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

/// One editable entry in a `FieldKind::List` control.
pub(super) struct ListItem {
    pub(super) uid: usize,
    pub(super) input: Entity<InputState>,
    _subscription: Subscription,
}

/// How a field is edited.
enum Control {
    /// Text, number and date fields.
    Line(Entity<InputState>),
    /// Long text: grows with its content.
    Long(Entity<TextareaState>),
    /// Enum fields.
    Choice(Entity<ChoiceState>),
    /// Boolean fields: a checkbox.
    Bool,
    /// List of text values: one text box per item with add/remove controls.
    List(Vec<ListItem>),
    /// Single-value reference fields: a searchable dropdown.
    RefSelect(Entity<SelectState<ChoiceDelegate<String>>>),
    /// Multi-value reference fields, appearance fields and other custom pickers.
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
    /// For a date field: which calendar it is in (defaults to Gregorian when
    /// no calendar has been added to the Codex).
    date_calendar: Option<Entity<ChoiceState>>,
    targets: Vec<(String, String)>,
}

pub struct EntitySheet {
    meta: EntityMeta,
    ty: Option<EntityType>,
    cards: Cards,
    name: Entity<InputState>,
    /// Alias row `uid → initial trimmed spelling` captured when entering Edit
    /// mode, so in-place alias edits map cleanly to `old → new` on Done.
    alias_origins: BTreeMap<usize, String>,
    /// Guard to avoid recursive sync between `name` and `first_name`/`last_name`.
    syncing_name: bool,
    /// Project events and scenes for time-spanned change anchor pickers.
    story: changes::StoryChoices,
    /// Active inline editor for a time-spanned change, if open.
    editing_change: Option<changes::ChangeDraft>,
    /// Active "View as of…" preview state, if any.
    preview: Option<changes::PreviewState>,
    /// Optional breadcrumb display name for the type (e.g. `"Character › Main"`).
    type_label: Option<String>,
    /// Optional family switcher when the entry's type has a parent or subtypes.
    type_picker: Option<Entity<ChoiceState>>,
    fields: Vec<Field>,
    next_uid: usize,
    /// Precomputed facts & knowledge snapshot for `Facts`/`Knowledge` fields.
    knowledge: SheetKnowledge,
    /// Precomputed geography, polity, and travel routes snapshot.
    travel: SheetTravel,
    /// Resolved species appearance table for rendering Appearance field summaries.
    appearance_table: ResolvedAppearanceTable,
    /// Expanded inline quick-add draft for a Location's Distances & Travel section.
    route_draft: Option<travel::RouteDraft>,
    /// Keys of built-in or inherited fields hidden on this entry's type, so
    /// their stored values never leak into `others` ("Other fields").
    hidden_keys: Vec<String>,
    /// Fields the type doesn't define, as `(label, text)`.
    others: Vec<(String, String)>,
    body: Entity<SceneEditor>,
    /// Single-document scroll container holding header, fields, and prose notes.
    scroll: ScrollHandle,
    /// When true, the next post-layout pass ensures the prose caret is visible
    /// inside `scroll`.
    scroll_to_caret: bool,
    /// The scenes that changed since the entity was derived from them.
    stale: Vec<StaleScene>,
    /// In focus mode the header and the form are hidden, unless the writer
    /// went to the form (`FocusFields`) until they go back (`FocusProse`).
    form_open: bool,
    /// Whether the writer collapsed the properties block above the prose.
    fields_collapsed: bool,
    /// Project calendars changed since date fields built their dropdowns.
    calendars_dirty: bool,
    /// Project cards, targets or values changed since reference dropdowns synced.
    refs_dirty: bool,
    /// For a note with fields, which isn't an entity: its template, as the
    /// file has it (`workspace/notes.rs`).
    note: Option<String>,
    /// Whether this Codex entry is currently in View mode or Edit mode.
    mode: SheetMode,
    /// Focus handle for View mode (scrolling and view-mode shortcuts).
    view_focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
    form_subscriptions: Vec<Subscription>,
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
        configure_body: impl FnOnce(&mut SceneEditor, &mut Context<SceneEditor>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let body = cx.new(|cx| {
            SceneEditor::new_with(prose, ProseKind::Formatted, window, cx, |editor, window, cx| {
                editor.set_inline_document(true);
                editor.set_placeholder("Write notes…", window, cx);
                configure_body(editor, cx);
            })
        });
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name").default_value(meta.name.clone()));
        let subscriptions = vec![
            cx.subscribe(&body, |this, _, event: &SceneEditorEvent, cx| {
                match event {
                    SceneEditorEvent::Changed | SceneEditorEvent::SelectionChanged => {
                        this.scroll_to_caret = true;
                        cx.notify();
                    }
                    SceneEditorEvent::HeightChanged => {
                        cx.notify();
                    }
                    SceneEditorEvent::Focused
                    | SceneEditorEvent::TitleChanged(_)
                    | SceneEditorEvent::OpenEntity { .. }
                    | SceneEditorEvent::DiagnosticsChanged
                    | SceneEditorEvent::AnnotationsChanged
                    | SceneEditorEvent::Create(_)
                    | SceneEditorEvent::AddAlias(..)
                    | SceneEditorEvent::Finding(_)
                    | SceneEditorEvent::AddToDictionary(_)
                    | SceneEditorEvent::AddToLanguageLexicon(_)
                    | SceneEditorEvent::IgnoreDiagnostic { .. }
                    | SceneEditorEvent::BoundaryUp
                    | SceneEditorEvent::BoundaryDown => {}
                }
                cx.emit(match event {
                    // Findings are about scenes; a sheet's text has none.
                    SceneEditorEvent::TitleChanged(_)
                    | SceneEditorEvent::Finding(_)
                    | SceneEditorEvent::Focused
                    | SceneEditorEvent::HeightChanged
                    | SceneEditorEvent::BoundaryUp
                    | SceneEditorEvent::BoundaryDown => return,
                    // Sheets have no annotations; nothing else to save.
                    SceneEditorEvent::Changed | SceneEditorEvent::AnnotationsChanged => EntitySheetEvent::Changed,
                    SceneEditorEvent::AddToDictionary(word) => EntitySheetEvent::AddToDictionary(word.clone()),
                    SceneEditorEvent::AddToLanguageLexicon(word) => EntitySheetEvent::AddToLanguageLexicon(word.clone()),
                    SceneEditorEvent::IgnoreDiagnostic { rule, text } => {
                        EntitySheetEvent::IgnoreDiagnostic { rule: rule.clone(), text: text.clone() }
                    }
                    SceneEditorEvent::Create(create) => EntitySheetEvent::Create(create.clone()),
                    SceneEditorEvent::AddAlias(id, name) => EntitySheetEvent::AddAlias(id.clone(), name.clone()),
                    SceneEditorEvent::DiagnosticsChanged => EntitySheetEvent::DiagnosticsChanged,
                    SceneEditorEvent::SelectionChanged => EntitySheetEvent::SelectionChanged,
                    SceneEditorEvent::OpenEntity { id, to_side } => {
                        EntitySheetEvent::OpenEntity { id: id.clone(), to_side: *to_side }
                    }
                })
            }),
            cx.subscribe_in(&name, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.name_edited(window, cx);
                }
            }),
        ];

        let mut this = Self {
            meta,
            ty,
            cards,
            name,
            alias_origins: BTreeMap::new(),
            syncing_name: false,
            story: changes::StoryChoices::default(),
            editing_change: None,
            preview: None,
            type_label: None,
            type_picker: None,
            fields: Vec::new(),
            next_uid: 0,
            knowledge: SheetKnowledge::default(),
            travel: SheetTravel::default(),
            appearance_table: ResolvedAppearanceTable::human_default(),
            route_draft: None,
            hidden_keys: Vec::new(),
            others: Vec::new(),
            form_subscriptions: Vec::new(),
            body,
            scroll: ScrollHandle::new(),
            scroll_to_caret: false,
            stale: Vec::new(),
            form_open: false,
            fields_collapsed: false,
            calendars_dirty: false,
            refs_dirty: false,
            note: None,
            mode: SheetMode::Edit,
            view_focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        };
        this.build_form(window, cx);
        this
    }

    /// Show the fields of a note with this template: the header says so, and
    /// leaves out what only an entity has.
    pub fn show_as_note(&mut self, template: String) {
        self.note = Some(template);
        self.mode = SheetMode::Edit;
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

    /// Enter or leave focus mode: only the prose shows (with its own full-height
    /// typewriter scroll). Outside focus mode, the entire sheet scrolls as one document.
    pub fn set_focus_mode(&mut self, on: bool, cx: &mut Context<Self>) {
        if on && self.is_view_mode() {
            self.apply_mode(SheetMode::Edit, true, cx);
        }
        self.body.update(cx, |body, cx| {
            body.set_inline_document(!on);
            body.set_focus_mode(on, cx);
        });
        self.form_open = false;
        cx.notify();
    }

    /// Scroll the single-document container so the prose caret is visible with a
    /// comfortable margin.
    pub(super) fn scroll_caret_into_view(&self, cx: &App) {
        let viewport = self.scroll.bounds();
        if viewport.size.height <= px(0.) {
            return;
        }
        let Some(caret) = self.body.read(cx).caret_bounds(cx) else { return };
        let margin = px(32.);
        let offset = self.scroll.offset();
        let max_y = self.scroll.max_offset().y.as_f32().max(0.);
        let mut new_y = offset.y.as_f32();
        if caret.bottom() + margin > viewport.bottom() {
            let delta = (caret.bottom() + margin - viewport.bottom()).as_f32();
            new_y -= delta;
        } else if caret.top() - margin < viewport.top() {
            let delta = (viewport.top() - (caret.top() - margin)).as_f32();
            new_y += delta;
        } else {
            return;
        }
        let clamped = new_y.clamp(-max_y, 0.);
        if (clamped - offset.y.as_f32()).abs() > 0.5 {
            self.scroll.set_offset(point(px(0.), px(clamped)));
        }
    }

    /// After the project's entities change (names for reference fields, links).
    pub fn set_cards(&mut self, cards: Cards, cx: &mut Context<Self>) {
        if *self.cards.calendars != *cards.calendars {
            self.calendars_dirty = true;
        }
        self.cards = cards;
        self.refs_dirty = true;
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

    /// Focus the sheet: the view container in View mode, or the prose in Edit mode.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_view_mode() {
            self.view_focus.focus(window, cx);
        } else {
            self.body.update(cx, |b, cx| b.focus(window, cx));
        }
    }

    pub fn focus_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_view_mode() {
            self.apply_mode(SheetMode::Edit, true, cx);
        }
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }

    pub fn focus_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_feedback_field(None,window,cx);
    }

    pub fn focus_feedback_field(&mut self,key:Option<&str>,window:&mut Window,cx:&mut Context<Self>){
        if key==Some("name"){return self.focus_name(window,cx);}
        if self.is_view_mode(){self.apply_mode(SheetMode::Edit,true,cx);}
        self.form_open=true;
        self.fields_collapsed=false;
        let handle_of = |field: &Field| match &field.control {
            Control::Line(input) => Some(input.read(cx).focus_handle(cx)),
            Control::Long(input) => Some(input.read(cx).focus_handle(cx)),
            Control::Choice(select) => Some(select.read(cx).focus_handle(cx)),
            Control::RefSelect(select) => Some(select.read(cx).focus_handle(cx)),
            Control::List(items) => items.first().map(|item| item.input.read(cx).focus_handle(cx)),
            Control::Bool | Control::Ref => None,
        };
        let first_visible = self
            .fields
            .iter()
            .enumerate()
            .filter(|(ix, _)| self.is_field_visible(*ix))
            .find_map(|(_, field)| handle_of(field));
        let summary = self.summary_index().and_then(|ix| self.fields.get(ix)).and_then(handle_of);
        let target=key.and_then(|key|self.fields.iter().find(|field|field.def.key==key)).and_then(handle_of);
        match target.or(first_visible).or(summary) {
            Some(handle) => handle.focus(window, cx),
            // A note's name isn't edited here.
            None if self.note.is_some() => self.focus(window, cx),
            None => self.focus_name(window, cx),
        }
    }
}
