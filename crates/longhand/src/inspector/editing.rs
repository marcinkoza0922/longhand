//! Editing a document's metadata in the inspector: the title, status, synopsis,
//! word goal and point of view, each change reported whole
//! ([`InspectorEvent::DocumentMetaChanged`]).

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::DocumentMeta;
use longhand_core::story::TimeSpec;

use super::{Inspector, InspectorEvent, StatusItem, Subject};
use crate::choice_select::{ChoiceDelegate, ChoiceItem, ChoiceValue};
use crate::codex::Cards;
use crate::create::{Create, What};
use crate::picker::{Picked, Picker, PickerItem};

pub(super) enum Draft {
    Time(Option<Box<TimeSpec>>),
}

impl Inspector {
    pub(crate) fn edit_details(&mut self, status: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(super::InspectorTab::Details, cx);
        if status {
            self.status.update(cx, |select, cx| select.open(window, cx));
        } else {
            self.synopsis.focus_handle(cx).focus(window, cx);
        }
    }

    /// A click can switch the inspector to another document before GPUI reports
    /// the old input's blur. Navigation and explicit saves accept a valid
    /// value synchronously, while it still belongs to the original document.
    pub(crate) fn accept_draft(&mut self) -> Option<DocumentMeta> {
        let Subject::Document(info) = &mut self.subject else { return None };
        match self.draft.take()? {
            Draft::Time(time) => info.meta.time = time.map(|spec| *spec),
        }
        Some(info.meta.clone())
    }

    /// Change the document's metadata and report it, if it changed.
    pub(super) fn apply(&mut self, edit: impl FnOnce(&mut DocumentMeta), cx: &mut Context<Self>) {
        self.apply_from(None, edit, cx);
    }

    pub(super) fn apply_from(
        &mut self, origin: Option<EntityId>, edit: impl FnOnce(&mut DocumentMeta), cx: &mut Context<Self>,
    ) {
        let Subject::Document(info) = &mut self.subject else { return };
        let mut meta = info.meta.clone();
        edit(&mut meta);
        if meta != info.meta {
            info.meta = meta.clone();
            cx.emit(match origin {
                Some(view) => InspectorEvent::PlanningDocumentMetaChanged(view, Box::new(meta)),
                None => InspectorEvent::DocumentMetaChanged(meta),
            });
        }
        cx.notify();
    }

    pub(super) fn on_title_event(&mut self, _: &Entity<InputState>, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
            self.accept_title(cx);
        }
        if matches!(event, InputEvent::Change) {
            if self.title_changed(cx) { return }
            let title = crate::scene_title::stored(&self.title.read(cx).value()).to_owned();
            self.apply(|meta| meta.title = title, cx);
        }
    }

    pub(super) fn on_status_event(
        &mut self,
        _: &Entity<SelectState<Vec<StatusItem>>>,
        event: &SelectEvent<Vec<StatusItem>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(status)) = event else { return };
        let status = *status;
        self.apply(|meta| meta.status = status, cx);
    }

    pub(super) fn on_pov_event(
        &mut self,
        _: &Entity<SelectState<ChoiceDelegate<Slug>>>,
        event: &SelectEvent<ChoiceDelegate<Slug>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(choice)) = event else { return };
        match choice.clone() {
            ChoiceValue::None => self.apply(|meta| meta.pov = None, cx),
            ChoiceValue::Item(id) => self.apply(|meta| meta.pov = Some(id), cx),
            ChoiceValue::Create(name) => {
                let (what, _) = self.cards.types.new_entry(Some("character"));
                let current = self.document_meta().and_then(|meta| meta.pov.clone());
                self.sync_pov(current.as_ref(), true, window, cx);
                self.create(what, name, |form, id, cx| form.apply(|meta| meta.pov = Some(id), cx), cx);
            }
        }
    }

    pub(super) fn sync_pov(&mut self, current: Option<&Slug>, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !force && self.pov.read(cx).is_open() {
            return;
        }
        let delegate = pov_delegate(&self.cards, current);
        if !self.pov_delegate.same_source(&delegate) {
            self.pov_delegate = delegate.clone();
            self.pov.update(cx, |select, cx| select.set_items(delegate, window, cx));
        }
        let target = match current {
            Some(id) => ChoiceValue::Item(id.clone()),
            None => ChoiceValue::None,
        };
        if self.pov.read(cx).selected_value() != Some(&target) {
            self.pov.update(cx, |select, cx| select.set_selected_value(&target, window, cx));
        }
    }

    pub(super) fn on_location_event(
        &mut self,
        _: &Entity<SelectState<ChoiceDelegate<Slug>>>,
        event: &SelectEvent<ChoiceDelegate<Slug>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(choice)) = event else { return };
        match choice.clone() {
            ChoiceValue::None => self.apply(|meta| meta.location = None, cx),
            ChoiceValue::Item(id) => self.apply(|meta| meta.location = Some(id), cx),
            ChoiceValue::Create(name) => {
                let (what, _) = self.cards.types.new_entry(Some("location"));
                let (current, locations) = match &self.subject {
                    Subject::Document(info) => (info.meta.location.clone(), info.locations.clone()),
                    Subject::None | Subject::Section(_) | Subject::Entity(_) | Subject::Record(_) | Subject::Issue(_) => {
                        return;
                    }
                };
                self.sync_location(current.as_ref(), &locations, true, window, cx);
                self.create(what, name, |form, id, cx| form.apply(|meta| meta.location = Some(id), cx), cx);
            }
        }
    }

    pub(super) fn sync_location(
        &mut self,
        current: Option<&Slug>,
        locations: &[(Slug, String)],
        force: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !force && self.location.read(cx).is_open() {
            return;
        }
        let delegate = location_delegate(&self.cards, locations, current);
        if !self.location_delegate.same_source(&delegate) {
            self.location_delegate = delegate.clone();
            self.location.update(cx, |select, cx| select.set_items(delegate, window, cx));
        }
        let target = match current {
            Some(id) => ChoiceValue::Item(id.clone()),
            None => ChoiceValue::None,
        };
        if self.location.read(cx).selected_value() != Some(&target) {
            self.location.update(cx, |select, cx| select.set_selected_value(&target, window, cx));
        }
    }

    pub(super) fn on_author_event(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let raw = self.author.read(cx).value();
        let trimmed = raw.trim();
        let author = (!trimmed.is_empty()).then(|| trimmed.to_owned());
        if let Subject::Section(info) = &mut self.subject {
            if info.author != author {
                info.author.clone_from(&author);
                cx.emit(InspectorEvent::SectionAuthorChanged { section: info.id.clone(), author });
                cx.notify();
            }
            return;
        }
        self.apply(|meta| meta.author = author, cx);
    }

    pub(super) fn sync_author(
        &mut self,
        current: Option<&str>,
        inherited: &str,
        reset: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder = author_placeholder(inherited);
        self.author.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
        let (focused, text) = super::input_state(&self.author, window, cx);
        let value = current.unwrap_or("");
        if reset || (!focused && text.trim() != value) {
            self.author.update(cx, |input, cx| input.set_value(value.to_owned(), window, cx));
        }
    }

    pub(super) fn on_synopsis_event(&mut self, _: &Entity<TextareaState>, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let synopsis = self.synopsis.read(cx).value().trim().to_owned();
        if let Subject::Section(info) = &mut self.subject {
            if info.synopsis != synopsis {
                info.synopsis.clone_from(&synopsis);
                cx.emit(InspectorEvent::SectionSynopsisChanged { section: info.id.clone(), synopsis });
                cx.notify();
            }
            return;
        }
        self.apply(|meta| meta.synopsis = synopsis, cx);
    }

    /// Restore the committed value before the usual Escape binding returns
    /// focus to the editor. Blur otherwise applies the current draft.
    pub(super) fn cancel_field(&mut self, _: &super::CancelValue, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = None;
        if self.time.focus_handle(cx).is_focused(window) {
            self.reset_time(window, cx);
        }
        window.dispatch_action(Box::new(crate::workspace::FocusEditor), cx);
        cx.notify();
    }

    /// Have something made, and use it in the form of the document it was
    /// asked for in.
    pub(super) fn create(
        &self,
        what: What,
        name: String,
        then: impl Fn(&mut Self, Slug, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let this = cx.entity().downgrade();
        let scene = self.document_meta().map(|meta| meta.id.clone());
        cx.emit(InspectorEvent::Create(Create::new(what, name, move |id, _, cx| {
            let used = this.update(cx, |this, cx| {
                if this.document_meta().map(|meta| &meta.id) == scene.as_ref() {
                    then(this, id, cx);
                }
            });
            used.ok(); // gone with its window
        })));
    }

    /// Ask for the point-of-view character: characters (including subtypes),
    /// the built-in narrator (unless a character fills that role), and "None".
    pub(crate) fn pick_pov(&mut self, origin: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Document(info) = &self.subject else { return };
        let scene = info.meta.id.clone();
        let current = info.meta.pov.clone();
        let character = Slug::new("character").ok();
        let mut choices: Vec<(Slug, String, String)> = self
            .cards
            .values()
            .filter(|c| character.as_ref().is_some_and(|ch| c.matches_type(ch)))
            .map(|c| (c.id.clone(), c.name.clone(), c.type_name.clone()))
            .collect();
        if longhand_core::scene::should_include_narrator(
            choices.iter().map(|(id, name, _)| (id.as_str(), name.as_str())),
        ) {
            choices.push((
                longhand_core::scene::narrator_slug(),
                longhand_core::scene::NARRATOR_NAME.to_owned(),
                "not a character".to_owned(),
            ));
        }
        choices.sort_by_cached_key(|(_, name, _)| name.to_lowercase());
        let mut targets: Vec<Option<Slug>> = choices.iter().map(|(id, _, _)| Some(id.clone())).collect();
        let mut items: Vec<PickerItem> = choices
            .into_iter()
            .map(|(id, name, type_name)| {
                let detail = if current.as_ref() == Some(&id) {
                    format!("{type_name} · current")
                } else {
                    type_name
                };
                PickerItem::new(name).detail(detail)
            })
            .collect();
        targets.push(None);
        items.push(PickerItem::new("None").detail("no point-of-view character"));
        let (what, create) = self.cards.types.new_entry(Some("character"));
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            "Point-of-view character…",
            items,
            create,
            move |picked, _, cx| {
                let this = &this;
                let asked = this.update(cx, |form, cx| {
                    if form.document_meta().map(|meta| &meta.id) != Some(&scene) { return }
                    match picked {
                        Picked::Item(ix) => {
                            let Some(pov) = targets.get(ix).cloned() else { return };
                            form.apply_from(Some(origin), |meta| meta.pov = pov, cx);
                        }
                        Picked::New(name) => form.create(what, name, move |form, id, cx| {
                            form.apply_from(Some(origin), |meta| meta.pov = Some(id), cx);
                        }, cx),
                    }
                });
                asked.ok(); // gone with its window
            },
            window,
            cx,
        );
    }
}

/// The POV dropdown's choices: characters (including subtypes), the built-in
/// narrator (unless a character fills that role), then "None".
pub(super) fn pov_delegate(cards: &Cards, current: Option<&Slug>) -> ChoiceDelegate<Slug> {
    let character = Slug::new("character").ok();
    let entries: Vec<_> = cards
        .values()
        .filter(|c| character.as_ref().is_some_and(|ch| c.matches_type(ch)))
        .collect();
    let mut items: Vec<ChoiceItem<Slug>> = entries
        .iter()
        .map(|c| {
            let detail = (c.type_id.as_str() != "character").then(|| c.type_name.clone().into());
            ChoiceItem::item(c.name.clone(), detail, c.id.clone())
        })
        .collect();
    if longhand_core::scene::should_include_narrator(entries.iter().map(|c| (c.id.as_str(), c.name.as_str()))) {
        items.push(ChoiceItem::item(
            longhand_core::scene::NARRATOR_NAME,
            Some("Not a character".into()),
            longhand_core::scene::narrator_slug(),
        ));
    }
    items.sort_by_cached_key(|item| item.label.to_lowercase());
    if let Some(id) = current
        && !items.iter().any(|item| item.value == ChoiceValue::Item(id.clone()))
    {
        let label = cards.get(id).map_or_else(
            || {
                if id.as_str() == longhand_core::scene::NARRATOR_ID {
                    longhand_core::scene::NARRATOR_NAME.to_owned()
                } else {
                    id.to_string()
                }
            },
            |c| c.name.clone(),
        );
        items.push(ChoiceItem::item(label, None, id.clone()));
    }
    items.push(ChoiceItem::none("None", Some("No point-of-view character".into())));
    let (_, create) = cards.types.new_entry(Some("character"));
    ChoiceDelegate::new(items, Some(create.into()))
}

/// The Location dropdown's choices: Codex location entries (including subtypes), then "None".
pub(super) fn location_delegate(
    cards: &Cards,
    locations: &[(Slug, String)],
    current: Option<&Slug>,
) -> ChoiceDelegate<Slug> {
    let mut items: Vec<ChoiceItem<Slug>> = locations
        .iter()
        .map(|(id, name)| {
            let detail = cards
                .get(id)
                .filter(|c| c.type_id.as_str() != "location")
                .map(|c| c.type_name.clone().into());
            ChoiceItem::item(name.clone(), detail, id.clone())
        })
        .collect();
    items.sort_by_cached_key(|item| item.label.to_lowercase());
    if let Some(id) = current
        && !items.iter().any(|item| item.value == ChoiceValue::Item(id.clone()))
    {
        let label = cards.get(id).map_or_else(|| id.to_string(), |c| c.name.clone());
        items.push(ChoiceItem::item(label, None, id.clone()));
    }
    items.push(ChoiceItem::none("None", Some("No location".into())));
    let (_, create) = cards.types.new_entry(Some("location"));
    ChoiceDelegate::new(items, Some(create.into()))
}

fn author_placeholder(inherited: &str) -> String {
    if inherited.is_empty() {
        "Author".to_owned()
    } else {
        format!("Inherited: {inherited}")
    }
}

/// A word goal as typed: empty for none, else a positive whole number
/// (thousands separators allowed).
pub(crate) fn parse_goal(text: &str) -> Result<Option<u32>, &'static str> {
    let digits: String = text.chars().filter(|c| !matches!(c, ',' | '_' | ' ' | '\u{a0}' | '\u{202f}')).collect();
    if digits.is_empty() {
        return Ok(None);
    }
    match digits.parse::<u32>() {
        Ok(0) | Err(_) => Err("Enter a whole number of words, or leave it empty for no goal."),
        Ok(n) => Ok(Some(n)),
    }
}
