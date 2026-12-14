//! The sheet for an event, a fact or a thread (`docs/design.md` §8, "In the
//! app (milestone 6)", "Record sheets"): a form, saved after a pause like an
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
//! Keyboard: Tab and Shift-Tab move between controls (also out of a
//! multi-line field); Escape leaves a field for the sheet, and from the
//! sheet goes back to the binder. With a list item focused (Tab to it),
//! `record_sheet::MoveItemUp`/`MoveItemDown` reorder a thread's events and
//! `record_sheet::RemoveItem` removes it from its list.

use std::collections::HashMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::Provenance;
use longhand_core::story::stale::StaleReason;
use longhand_core::story::{RecordRef, StoryRecord as _};
use longhand_core::{Project, Slug};

use super::{AnyRecord, StoryEvent};
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};
use crate::sheet::{form_row, provenance_badge, tab_moves_focus};

mod event;
mod fact;
mod lookup;
#[cfg(test)]
mod tests;
mod thread;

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

/// A list of references on a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListField {
    Participants,
    Location,
    Threads,
    DepictedIn,
    LeadsTo,
    /// A thread's events, in order.
    Events,
}

impl ListField {
    pub fn target(self) -> Target {
        match self {
            Self::Participants | Self::Location => Target::Entity,
            Self::Threads => Target::Thread,
            Self::DepictedIn => Target::Scene,
            Self::LeadsTo | Self::Events => Target::Event,
        }
    }

    /// Whether it holds a list (else one reference at most).
    pub fn multiple(self) -> bool {
        self != Self::Location
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Participants => "Participants",
            Self::Location => "Location",
            Self::Threads => "Threads",
            Self::DepictedIn => "Depicted in",
            Self::LeadsTo => "Leads to",
            Self::Events => "Events",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Participants => "participants",
            Self::Location => "location",
            Self::Threads => "threads",
            Self::DepictedIn => "depicted-in",
            Self::LeadsTo => "leads-to",
            Self::Events => "events",
        }
    }
}

/// The kind-specific part of the form, holding the record as edited.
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
        let lookup = Lookup::new(project, &record_ref(&record));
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
        self.lookup = Lookup::new(project, &self.record_ref());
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
            Form::Fact(f) => f.truth.read(cx).focus_handle(cx).focus(window, cx),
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
        self.modify(cx, |form| match form {
            Form::Event(f) => f.record.title = text,
            Form::Fact(f) => f.record.statement = text,
            Form::Thread(f) => f.record.title = text,
        });
    }

    /// The scenes changed since the record was written: `(id, title)`.
    pub(crate) fn stale_scenes(&self) -> Vec<(Slug, String)> {
        self.lookup.stale.iter().map(|(id, title, _)| (id.clone(), title.clone())).collect()
    }

    pub(crate) fn ids(&self, field: ListField) -> Vec<Slug> {
        match (&self.form, field) {
            (Form::Event(f), ListField::Participants) => f.record.participants.clone(),
            (Form::Event(f), ListField::Location) => f.record.location.iter().cloned().collect(),
            (Form::Event(f), ListField::Threads) => f.record.threads.clone(),
            (Form::Event(f), ListField::DepictedIn) => f.record.depicted_in.clone(),
            (Form::Event(f), ListField::LeadsTo) => f.record.leads_to.clone(),
            (Form::Thread(f), ListField::Events) => f.record.events.clone(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn set_ids(&mut self, field: ListField, ids: Vec<Slug>, cx: &mut Context<Self>) {
        self.modify(cx, |form| match (form, field) {
            (Form::Event(f), ListField::Participants) => f.record.participants = ids,
            (Form::Event(f), ListField::Location) => f.record.location = ids.into_iter().next(),
            (Form::Event(f), ListField::Threads) => f.record.threads = ids,
            (Form::Event(f), ListField::DepictedIn) => f.record.depicted_in = ids,
            (Form::Event(f), ListField::LeadsTo) => f.record.leads_to = ids,
            (Form::Thread(f), ListField::Events) => f.record.events = ids,
            _ => {}
        });
    }

    pub(crate) fn add_id(&mut self, field: ListField, id: Slug, cx: &mut Context<Self>) {
        let mut ids = self.ids(field);
        if !ids.contains(&id) {
            ids.push(id);
        }
        self.set_ids(field, ids, cx);
    }

    pub(crate) fn remove_id(&mut self, field: ListField, id: &Slug, cx: &mut Context<Self>) {
        let mut ids = self.ids(field);
        ids.retain(|i| i != id);
        self.set_ids(field, ids, cx);
    }

    /// Move an item of a list up (`-1`) or down (`1`).
    pub(crate) fn move_id(&mut self, field: ListField, id: &Slug, by: isize, cx: &mut Context<Self>) {
        let mut ids = self.ids(field);
        let Some(ix) = ids.iter().position(|i| i == id) else { return };
        let Some(to) = ix.checked_add_signed(by).filter(|to| *to < ids.len()) else { return };
        ids.swap(ix, to);
        self.set_ids(field, ids, cx);
    }

    /// Ask which record to add to a list (or, for the location, which to
    /// set; "None" clears it).
    pub(crate) fn pick(&mut self, field: ListField, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.ids(field);
        let own = self.id().clone();
        let target = field.target();
        let mut choices: Vec<Option<Slug>> = Vec::new();
        let mut items = Vec::new();
        if !field.multiple() {
            choices.push(None);
            items.push(PickerItem::new("None").detail(format!("No {}", target.noun())));
        }
        for named in self.lookup.list(target) {
            let is_self = target == Target::Event && named.id == own;
            if is_self || (field.multiple() && current.contains(&named.id)) {
                continue;
            }
            choices.push(Some(named.id.clone()));
            items.push(PickerItem::new(named.name.clone()).detail(named.detail.clone()));
        }
        let verb = if field.multiple() { "add" } else { "choose" };
        let placeholder = format!("{}: {verb} {} {}…", field.label(), article(target.noun()), target.noun());
        let this = cx.entity().downgrade();
        Picker::open(
            placeholder,
            items,
            move |picked, _, cx| {
                let Some(choice) = choices.get(picked).cloned() else { return };
                this.update(cx, |sheet, cx| match choice {
                    Some(id) if field.multiple() => sheet.add_id(field, id, cx),
                    choice => sheet.set_ids(field, choice.into_iter().collect(), cx),
                })
                .ok();
            },
            window,
            cx,
        );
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

    /// The list item with focus.
    fn focused_item(&self, window: &Window) -> Option<(ListField, Slug)> {
        self.items.iter().find(|(_, handle)| handle.is_focused(window)).map(|(key, _)| key.clone())
    }

    fn item_focus(&mut self, field: ListField, id: &Slug, cx: &mut Context<Self>) -> FocusHandle {
        self.items.entry((field, id.clone())).or_insert_with(|| cx.focus_handle()).clone()
    }

    fn on_focus_form(&mut self, _: &FocusForm, window: &mut Window, cx: &mut Context<Self>) {
        self.focus(window, cx);
    }

    fn on_leave_field(&mut self, _: &LeaveField, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    fn on_move_up(&mut self, _: &MoveItemUp, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((field @ ListField::Events, id)) = self.focused_item(window) {
            self.move_id(field, &id, -1, cx);
        }
    }

    fn on_move_down(&mut self, _: &MoveItemDown, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((field @ ListField::Events, id)) = self.focused_item(window) {
            self.move_id(field, &id, 1, cx);
        }
    }

    fn on_remove(&mut self, _: &RemoveItem, window: &mut Window, cx: &mut Context<Self>) {
        let Some((field, id)) = self.focused_item(window) else { return };
        // Focus the next item of the list, or the one before, or the sheet.
        let ids = self.ids(field);
        let ix = ids.iter().position(|i| i == &id);
        let next = ix.and_then(|ix| ids.get(ix + 1).or_else(|| ix.checked_sub(1).and_then(|p| ids.get(p))));
        match next.cloned() {
            Some(next) => self.item_focus(field, &next, cx).focus(window, cx),
            None => self.focus.focus(window, cx),
        }
        self.remove_id(field, &id, cx);
    }

    // ---- Rendering ------------------------------------------------------

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let record = self.record_now();
        let kind = record.kind();
        let path = format!("{}/{}.toml", kind.dir(), self.id());
        v_flex()
            .gap_1()
            .child(Input::new(&self.title).appearance(false).large().px_0().text_2xl().font_semibold())
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .text_color(muted)
                    .child(div().text_color(theme.foreground).child(kind.label()))
                    .child(self.id().to_string())
                    .child(path)
                    .child(provenance_badge(self.provenance(), cx)),
            )
            .when(!self.lookup.stale.is_empty(), |this| this.child(self.render_stale(cx)))
    }

    /// The scenes that changed since the record was based on them, and
    /// Mark up to date.
    fn render_stale(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (warning, muted) = (theme.warning, theme.muted_foreground);
        let scenes = self.lookup.stale.iter().enumerate().map(|(n, (scene, title, reason))| {
            let what = match reason {
                StaleReason::Changed => "changed",
                StaleReason::Missing => "deleted",
            };
            let open = scene.clone();
            h_flex()
                .gap_1()
                .child(
                    Button::new(("stale-scene", n))
                        .ghost()
                        .xsmall()
                        .label(title.clone())
                        .disabled(*reason == StaleReason::Missing)
                        .tooltip("Open the scene")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open(Target::Scene, &open, cx))),
                )
                .child(div().text_color(muted).child(what))
        });
        h_flex()
            .mt_1()
            .px_2()
            .py_1()
            .gap_2()
            .flex_wrap()
            .rounded(px(4.))
            .border_1()
            .border_color(warning)
            .bg(warning.opacity(0.08))
            .text_xs()
            .child(div().font_semibold().text_color(warning).child("Stale: based on scenes that changed"))
            .children(scenes)
            .child(div().flex_1())
            .child(
                Button::new("mark-up-to-date")
                    .small()
                    .outline()
                    .icon(IconName::Check)
                    .label("Mark up to date")
                    .tooltip("It has been checked against these scenes")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.mark_up_to_date(cx))),
            )
    }

    /// A list of references as chips, each opening its record, with a
    /// remove button; then Add. For one reference (the location), a button
    /// that picks it and one that opens it.
    pub(crate) fn render_refs(&mut self, field: ListField, cx: &mut Context<Self>) -> AnyElement {
        let target = field.target();
        let ids = self.ids(field);
        let handles: Vec<FocusHandle> = ids.iter().map(|id| self.item_focus(field, id, cx)).collect();
        let theme = cx.theme();
        let (danger, border) = (theme.danger, theme.border);
        let key = field.key();
        let pick = cx.listener(move |this, _: &ClickEvent, window, cx| this.pick(field, window, cx));
        if !field.multiple() {
            let current = ids.into_iter().next();
            let (label, found) = match &current {
                Some(id) => self.lookup.label(target, id.as_str()),
                None => ("None".into(), true),
            };
            return h_flex()
                .gap_1()
                .child(
                    Button::new(SharedString::from(format!("{key}-pick")))
                        .outline()
                        .small()
                        .label(label)
                        .when(!found, |this| this.text_color(danger))
                        .tooltip("Choose…")
                        .on_click(pick),
                )
                .children(current.map(|id| {
                    Button::new(SharedString::from(format!("{key}-open")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::ExternalLink)
                        .tooltip("Open")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open(target, &id, cx)))
                }))
                .into_any_element();
        }
        let chips = ids.into_iter().zip(handles).enumerate().map(|(n, (id, handle))| {
            let (label, found) = self.lookup.label(target, id.as_str());
            let (open, remove) = (id.clone(), id);
            h_flex()
                .gap_0p5()
                .pl_1()
                .rounded(px(4.))
                .border_1()
                .border_color(border)
                .child(
                    Button::new(SharedString::from(format!("{key}-open-{n}")))
                        .ghost()
                        .xsmall()
                        .label(label)
                        .track_focus(&handle)
                        .when(!found, |this| this.text_color(danger))
                        .tooltip("Open")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open(target, &open, cx))),
                )
                .child(
                    Button::new(SharedString::from(format!("{key}-remove-{n}")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .tab_stop(false)
                        .tooltip("Remove")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_id(field, &remove, cx))),
                )
        });
        h_flex()
            .flex_wrap()
            .gap_1()
            .children(chips)
            .child(
                Button::new(SharedString::from(format!("{key}-add")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .label("Add…")
                    .tooltip("Choose one to add")
                    .on_click(pick),
            )
            .into_any_element()
    }

    /// A form row with a label and a list of references.
    pub(crate) fn refs_row(&mut self, field: ListField, cx: &mut Context<Self>) -> Div {
        let refs = self.render_refs(field, cx);
        form_row(field.label(), cx).child(div().flex_1().min_w_0().child(refs))
    }
}

/// "an" before a vowel.
fn article(noun: &str) -> &'static str {
    if noun.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" }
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
        tab_moves_focus(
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
        .overflow_y_scrollbar()
    }
}
