//! The sheet's lists of references (an event's participants, location,
//! threads, scenes and links; a thread's events): what each list holds,
//! adding, removing and reordering its items with the mouse and the keys,
//! and drawing it as chips.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::{Form, MoveItemDown, MoveItemUp, RecordSheet, RemoveItem, Target};
use crate::create::What;
use crate::picker::{Picked, Picker, PickerItem};
use crate::sheet::form_row;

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

impl RecordSheet {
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
        let chosen = move |picked: usize, cx: &mut App| {
            let Some(choice) = choices.get(picked).cloned() else { return };
            let chosen = this.update(cx, |sheet, cx| match choice {
                Some(id) => sheet.put_id(field, id, cx),
                None => sheet.set_ids(field, Vec::new(), cx),
            });
            chosen.ok(); // gone with its window
        };
        let (what, create) = match field {
            ListField::Participants => self.lookup.types.new_entry(Some("character")),
            ListField::Location => self.lookup.types.new_entry(Some("location")),
            ListField::Threads => (What::Thread, "New thread".into()),
            ListField::LeadsTo | ListField::Events => (What::Event, "New event".into()),
            // A scene is made where it goes in the manuscript.
            ListField::DepictedIn => {
                Picker::open(placeholder, items, move |picked, _, cx| chosen(picked, cx), window, cx);
                return;
            }
        };
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            placeholder,
            items,
            create,
            move |picked, _, cx| match picked {
                Picked::Item(picked) => chosen(picked, cx),
                Picked::New(name) => {
                    let asked = this.update(cx, |sheet, cx| {
                        sheet.create(what, name, move |sheet, id, _, cx| sheet.put_id(field, id, cx), cx);
                    });
                    asked.ok(); // gone with its window
                }
            },
            window,
            cx,
        );
    }

    /// Add to a list; where there is one reference at most, replace it.
    fn put_id(&mut self, field: ListField, id: Slug, cx: &mut Context<Self>) {
        if field.multiple() { self.add_id(field, id, cx) } else { self.set_ids(field, vec![id], cx) }
    }

    /// The list item with focus.
    fn focused_item(&self, window: &Window) -> Option<(ListField, Slug)> {
        self.items.iter().find(|(_, handle)| handle.is_focused(window)).map(|(key, _)| key.clone())
    }

    pub(super) fn item_focus(&mut self, field: ListField, id: &Slug, cx: &mut Context<Self>) -> FocusHandle {
        self.items.entry((field, id.clone())).or_insert_with(|| cx.focus_handle()).clone()
    }

    pub(super) fn on_move_up(&mut self, _: &MoveItemUp, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((field @ ListField::Events, id)) = self.focused_item(window) {
            self.move_id(field, &id, -1, cx);
        }
    }

    pub(super) fn on_move_down(&mut self, _: &MoveItemDown, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((field @ ListField::Events, id)) = self.focused_item(window) {
            self.move_id(field, &id, 1, cx);
        }
    }

    pub(super) fn on_remove(&mut self, _: &RemoveItem, window: &mut Window, cx: &mut Context<Self>) {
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
