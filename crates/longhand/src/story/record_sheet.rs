//! The sheet for an event, a fact or a thread
//! (`docs/design/ui/views/record-sheets.md`): a form, saved after a pause like an
//! entity sheet, under a header with the record's provenance and, if it's
//! stale, the scenes that changed and **Mark up to date**.
//!
//! The form edits a copy of the record as the writer types (keys it doesn't
//! know stay in `extra`); the workspace reads it back with
//! [`RecordSheet::record`] when it saves. Names, picker choices and the
//! resolved time come from a [`Lookup`] of the project, renewed by
//! [`RecordSheet::project_changed`].
//!
//! - **Event** ([`event`]): title, time (typed as text, [`super::time_text`],
//!   with the resolved date beside it or what's wrong), summary,
//!   participants, location, threads, depicted in, leads to.
//! - **Fact** ([`fact`]): statement, truth, and each character's changes.
//! - **Thread** ([`thread`]): title, kind, color, summary, its events in
//!   order, and the events that only name it.
//!
//! All three share the header ([`header`]) and the lists of references
//! ([`lists`]).
//!
//! Keyboard: Tab and Shift-Tab move between controls (also out of a
//! multi-line field); Escape leaves a field for the sheet, and from the
//! sheet goes back to the binder. With a list item focused (Tab to it),
//! `record_sheet::MoveItemUp`/`MoveItemDown` reorder a thread's events and
//! `record_sheet::RemoveItem` removes it from its list.

use std::collections::HashMap;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::v_flex;
use gpui_kit::*;
use longhand_core::entity::Provenance;
use longhand_core::story::{RecordRef, StoryRecord as _};
use longhand_core::{Project, Slug};

use super::{AnyRecord, StoryEvent};
use crate::binder::BinderRef;
use crate::create::{Create, What};
use crate::sheet::tab_moves_focus;

mod event;
mod fact;
mod header;
mod lists;
mod lookup;
#[cfg(test)]
mod tests;
mod thread;

pub use lists::ListField;
pub use lookup::{Lookup, Target};

pub const CONTEXT: &str = "RecordSheet";

/// Width of the sheet's column: wider than an entity sheet's, for a fact's
/// rows of changes.
const WIDTH: f32 = 820.;

actions!(
    record_sheet,
    [
        /// Go to the first field of the open event, fact or thread.
        FocusForm,
        /// Leave the field for the sheet, so the sheet's keys apply.
        LeaveField,
        /// Move the focused item up its list (a thread's events).
        MoveItemUp,
        /// Move the focused item down its list (a thread's events).
        MoveItemDown,
        /// Remove the focused item from its list.
        RemoveItem,
    ]
);

/// The kind-specific part of the form, holding the record as edited.
#[expect(clippy::large_enum_variant, reason = "held one at a time, not in bulk; boxing would only add indirection")]
enum Form {
    Event(event::EventForm),
    Fact(fact::FactForm),
    Thread(thread::ThreadForm),
}

pub struct RecordSheet {
    form: Form,
    title: Entity<InputState>,
    lookup: Lookup,
    focus: FocusHandle,
    /// Focus handles of list items, so keys act on the focused one.
    items: HashMap<(ListField, Slug), FocusHandle>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<StoryEvent> for RecordSheet {}

impl RecordSheet {
    pub fn new(record: AnyRecord, project: &Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lookup = Lookup::new(project, Some(&record_ref(&record)));
        let (title_text, placeholder) = match &record {
            AnyRecord::Event(r) => (r.title.clone(), "Title"),
            AnyRecord::Fact(r) => (r.statement.clone(), "Statement"),
            AnyRecord::Thread(r) => (r.title.clone(), "Title"),
        };
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(title_text));
        let mut subscriptions = vec![cx.subscribe(&title, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.title_edited(cx);
            }
        })];
        let form = match record {
            AnyRecord::Event(r) => Form::Event(event::EventForm::new(r, &lookup, &mut subscriptions, window, cx)),
            AnyRecord::Fact(r) => Form::Fact(fact::FactForm::new(r, &mut subscriptions, window, cx)),
            AnyRecord::Thread(r) => Form::Thread(thread::ThreadForm::new(r, &mut subscriptions, window, cx)),
        };
        Self { form, title, lookup, focus: cx.focus_handle(), items: HashMap::new(), _subscriptions: subscriptions }
    }

    pub fn id(&self) -> &Slug {
        match &self.form {
            Form::Event(f) => &f.record.id,
            Form::Fact(f) => &f.record.id,
            Form::Thread(f) => &f.record.id,
        }
    }

    /// The record as edited.
    pub fn record(&self, _cx: &App) -> AnyRecord {
        self.record_now()
    }

    fn record_ref(&self) -> RecordRef {
        record_ref(&self.record_now())
    }

    fn record_now(&self) -> AnyRecord {
        match &self.form {
            Form::Event(f) => AnyRecord::Event(f.record.clone()),
            Form::Fact(f) => AnyRecord::Fact(f.record.clone()),
            Form::Thread(f) => AnyRecord::Thread(f.record.clone()),
        }
    }

    fn provenance(&self) -> Provenance {
        match &self.form {
            Form::Event(f) => f.record.provenance(),
            Form::Fact(f) => f.record.provenance(),
            Form::Thread(f) => f.record.provenance(),
        }
    }

    /// After a save: an `agent` record the writer edited is now `human`.
    pub fn set_provenance(&mut self, provenance: Provenance, cx: &mut Context<Self>) {
        match &mut self.form {
            Form::Event(f) => f.record.set_provenance(provenance),
            Form::Fact(f) => f.record.set_provenance(provenance),
            Form::Thread(f) => f.record.set_provenance(provenance),
        }
        cx.notify();
    }

    /// The project changed: refresh reference choices, names, staleness and
    /// the resolved time, and take the record's provenance and source
    /// hashes as the project has them (Mark reviewed, Mark up to date). The
    /// form's values stay (a record changed on disk is reopened instead).
    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        self.lookup = Lookup::new(project, Some(&self.record_ref()));
        let id = self.id().clone();
        match &mut self.form {
            Form::Event(f) => {
                if let Some(saved) = project.record::<longhand_core::story::Event>(&id) {
                    f.record.provenance = saved.provenance;
                    f.record.source_hashes = saved.source_hashes.clone();
                }
                f.refresh_time(&self.lookup);
            }
            Form::Fact(f) => {
                if let Some(saved) = project.record::<longhand_core::story::Fact>(&id) {
                    f.record.provenance = saved.provenance;
                    f.record.source_hashes = saved.source_hashes.clone();
                }
            }
            Form::Thread(f) => {
                if let Some(saved) = project.record::<longhand_core::story::Thread>(&id) {
                    f.record.provenance = saved.provenance;
                    f.record.source_hashes = saved.source_hashes.clone();
                }
            }
        }
        cx.notify();
    }

    /// Focus the first field after the title.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        match &self.form {
            Form::Event(f) => f.time.read(cx).focus_handle(cx).focus(window, cx),
            Form::Fact(f) => f.truth_focus.focus(window, cx),
            Form::Thread(f) => f.kind.read(cx).focus_handle(cx).focus(window, cx),
        }
    }

    /// Focus the title (a fact's statement), for Rename.
    pub fn focus_title(&self, window: &mut Window, cx: &mut App) {
        self.title.update(cx, |title, cx| title.focus(window, cx));
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    // ---- Edits ----------------------------------------------------------

    /// Change the record, emitting `Changed` if that changed anything.
    fn modify(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Form)) {
        let before = self.record_now();
        change(&mut self.form);
        if self.record_now() != before {
            cx.emit(StoryEvent::Changed);
        }
        cx.notify();
    }

    fn title_edited(&mut self, cx: &mut Context<Self>) {
        let text = self.title.read(cx).value().trim().to_owned();
        // An empty title can't be saved; keep the last one until there's text.
        if text.is_empty() {
            return;
        }
        let auto_statement = match &self.form {
            Form::Fact(f) => f.record.structure.as_ref().map(|structure| {
                longhand_core::story::render_third_person(structure, &self.lookup.predicates, |id| {
                    self.lookup.get(Target::Entity, id.as_str()).map_or_else(|| id.to_string(), |n| n.name.clone())
                })
            }),
            Form::Event(_) | Form::Thread(_) => None,
        };
        self.modify(cx, |form| match form {
            Form::Event(f) => f.record.title = text,
            Form::Fact(f) => {
                if let (Some(structure), Some(auto)) = (&mut f.record.structure, auto_statement) {
                    structure.custom_statement = text != auto;
                }
                f.record.statement = text;
            }
            Form::Thread(f) => f.record.title = text,
        });
    }

    /// The scenes changed since the record was written: `(id, title)`.
    pub(crate) fn stale_scenes(&self) -> Vec<(Slug, String)> {
        self.lookup.stale.iter().map(|(id, title, _)| (id.clone(), title.clone())).collect()
    }

    /// Ask the workspace to restamp the scenes that changed.
    pub fn mark_up_to_date(&mut self, cx: &mut Context<Self>) {
        cx.emit(StoryEvent::MarkUpToDate(self.record_ref()));
    }

    fn open(&mut self, target: Target, id: &Slug, cx: &mut Context<Self>) {
        let item = match target {
            Target::Entity => BinderRef::Entity(id.clone()),
            Target::Scene => BinderRef::Scene(id.clone()),
            Target::Event => BinderRef::Event(id.clone()),
            Target::Thread => BinderRef::Thread(id.clone()),
        };
        cx.emit(StoryEvent::Open(item));
    }

    /// Have something made from a picker, and then use it here.
    fn create(
        &self,
        what: What,
        name: String,
        then: impl Fn(&mut Self, Slug, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let this = cx.entity().downgrade();
        cx.emit(StoryEvent::Create(Create::new(what, name, move |id, window, cx| {
            this.update(cx, |sheet, cx| then(sheet, id, window, cx)).ok(); // closed since
        })));
    }

    fn on_focus_form(&mut self, _: &FocusForm, window: &mut Window, cx: &mut Context<Self>) {
        self.focus(window, cx);
    }

    fn on_leave_field(&mut self, _: &LeaveField, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }
}

pub fn record_ref(record: &AnyRecord) -> RecordRef {
    RecordRef::story(record.kind(), record.id().clone())
}

impl Focusable for RecordSheet {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for RecordSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.form {
            Form::Event(_) => event::render(self, cx),
            Form::Fact(_) => fact::render(self, window, cx),
            Form::Thread(_) => thread::render(self, cx),
        };
        let column =
            v_flex().w_full().max_w(px(WIDTH)).px_6().pt_4().pb_6().gap_3().child(self.render_header(cx)).child(body);
        let form = tab_moves_focus(
            div()
                .id("record-sheet")
                .key_context(CONTEXT)
                .track_focus(&self.focus)
                .size_full()
                .flex()
                .justify_center()
                .on_action(cx.listener(Self::on_focus_form))
                .on_action(cx.listener(Self::on_leave_field))
                .on_action(cx.listener(Self::on_move_up))
                .on_action(cx.listener(Self::on_move_down))
                .on_action(cx.listener(Self::on_remove))
                .child(column),
        )
        .overflow_y_scrollbar();
        div().relative().size_full().child(crate::page::backdrop(px(WIDTH), cx)).child(form)
    }
}
