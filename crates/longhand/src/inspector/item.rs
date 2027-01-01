//! Shared collation and navigation controls for Details and Item settings.

use std::cell::Cell;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{IndexPath, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::project::ItemSettings;
use longhand_core::structure::{CollationHint, Opening};

use super::{Colors, Inspector, InspectorEvent, Subject, field, field_with_tooltip, render::field_tip};

#[derive(Clone)]
pub(crate) struct Hint(Option<CollationHint>, SharedString);

impl SelectItem for Hint {
    type Value = Option<CollationHint>;
    fn title(&self) -> SharedString {
        self.1.clone()
    }
    fn value(&self) -> &Self::Value {
        &self.0
    }
}

#[derive(Clone)]
pub(crate) struct Start(Opening);

impl SelectItem for Start {
    type Value = Opening;
    fn title(&self) -> SharedString {
        self.0.label().into()
    }
    fn value(&self) -> &Self::Value {
        &self.0
    }
}

pub(crate) struct Fields {
    hint: Entity<SelectState<SearchableVec<Hint>>>,
    auto_hint: Cell<Option<CollationHint>>,
    opening: Entity<SelectState<Vec<Start>>>,
    subscriptions: Vec<Subscription>,
    title_dirty: bool,
    missing_title: bool,
}

impl Fields {
    fn hints(auto: Option<CollationHint>) -> SearchableVec<Hint> {
        let label = auto.map_or_else(|| "Auto".into(), |hint| format!("Auto ({})", hint.name()).into());
        let choices = std::iter::once(Hint(None, label))
            .chain(CollationHint::ALL.map(|hint| Hint(Some(hint), hint.name().into())))
            .collect::<Vec<_>>();
        SearchableVec::new(choices)
    }

    pub(crate) fn new(window: &mut Window, cx: &mut App) -> Self {
        let hints = Self::hints(None);
        let starts = Opening::ALL.map(Start).to_vec();
        let first = Some(IndexPath::new(0));
        Self {
            hint: cx.new(|cx| SelectState::new(hints, first, window, cx).searchable(true)),
            auto_hint: Cell::new(None),
            opening: cx.new(|cx| SelectState::new(starts, first, window, cx)),
            subscriptions: Vec::new(),
            title_dirty: false,
            missing_title: false,
        }
    }

    pub(super) fn inspector(window: &mut Window, cx: &mut Context<Inspector>) -> Self {
        let mut fields = Self::new(window, cx);
        fields.subscriptions.push(cx.subscribe(&fields.hint, |inspector, _, event, cx| {
            if let SelectEvent::Confirm(Some(value)) = event {
                inspector.edit_item(|item| item.hint = *value, cx);
            }
        }));
        fields.subscriptions.push(cx.subscribe(&fields.opening, |inspector, _, event, cx| {
            if let SelectEvent::Confirm(Some(value)) = event {
                inspector.edit_item(|item| item.opening = *value, cx);
            }
        }));
        fields
    }

    pub(crate) fn sync(&self, item: &ItemSettings, window: &mut Window, cx: &mut App) {
        if self.auto_hint.replace(item.auto_hint) != item.auto_hint {
            self.hint.update(cx, |select, cx| select.set_items(Self::hints(item.auto_hint), window, cx));
        }
        if self.hint.read(cx).selected_value() != Some(&item.hint) {
            self.hint.update(cx, |select, cx| select.set_selected_value(&item.hint, window, cx));
        }
        if self.opening.read(cx).selected_value() != Some(&item.opening) {
            self.opening.update(cx, |select, cx| select.set_selected_value(&item.opening, window, cx));
        }
    }

    pub(crate) fn read(&self, item: &mut ItemSettings, cx: &App) {
        item.hint = self.hint.read(cx).selected_value().copied().flatten();
        item.opening = self.opening.read(cx).selected_value().copied().unwrap_or_default();
    }

    pub(crate) fn hint(&self) -> Select<SearchableVec<Hint>> {
        Select::new(&self.hint).accessibility_label("Collation hint")
    }

    pub(crate) fn opening(&self) -> Select<Vec<Start>> {
        Select::new(&self.opening).accessibility_label("Opening")
    }
}

impl Subject {
    pub(crate) fn item_ref(&self) -> Option<crate::binder::BinderRef> {
        match self {
            Self::Document(info) => Some(crate::binder::BinderRef::Document(info.meta.id.clone())),
            Self::Section(info) => Some(crate::binder::BinderRef::Section(info.id.clone())),
            Self::None | Self::Entity(_) | Self::Record(_) | Self::Issue(_) => None,
        }
    }

    fn item(&self) -> Option<&ItemSettings> {
        match self {
            Self::Document(info) => info.item.as_deref(),
            Self::Section(info) => info.item.as_deref(),
            Self::None | Self::Entity(_) | Self::Record(_) | Self::Issue(_) => None,
        }
    }
}

impl Inspector {
    pub(super) fn sync_item(&mut self, subject: &Subject, same: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !same {
            self.item.title_dirty = false;
            self.item.missing_title = false;
        }
        let Some(item) = subject.item() else { return };
        self.item.sync(item, window, cx);
        if item.document.is_none()
            && !self.item.title_dirty
            && !self.item.missing_title
            && self.title.read(cx).value().as_str() != item.title
        {
            self.title.update(cx, |input, cx| input.set_value(item.title.clone(), window, cx));
        }
    }

    fn edit_item(&self, edit: impl FnOnce(&mut ItemSettings), cx: &mut Context<Self>) {
        let Some(item) = self.subject.item() else { return };
        let mut after = item.clone();
        edit(&mut after);
        if &after != item {
            cx.emit(InspectorEvent::ItemChanged { before: Box::new(item.clone()), after: Box::new(after) });
        }
    }

    pub(super) fn title_changed(&mut self, cx: &mut Context<Self>) -> bool {
        if self.subject.item().is_none() {
            return false;
        }
        self.item.title_dirty = true;
        self.item.missing_title = false;
        cx.notify();
        true
    }

    pub(crate) fn accept_title(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.item.title_dirty) {
            return;
        }
        let Some(item) = self.subject.item() else { return };
        let value = self.title.read(cx).value();
        let title = if item.document.is_some() { crate::scene_title::stored(&value) } else { value.trim() };
        self.item.missing_title = title.is_empty();
        if !self.item.missing_title {
            self.edit_item(|item| item.title = title.to_owned(), cx);
        }
        cx.notify();
    }

    pub(super) fn item_header(&self, c: Colors) -> Div {
        let folder = matches!(self.subject, Subject::Section(_));
        let label = if folder { "Title *" } else { "Title" };
        let note = self
            .item
            .missing_title
            .then(|| ("Give the folder a title.".into(), c.danger));
        v_flex()
            .gap_2()
            .child(
                field(label, Input::new(&self.title).small().aria_label(label), note, c)
                    .debug_selector(|| "inspector-title".into()),
            )
            .children(self.subject.item().map(|_| {
                field_with_tooltip(
                    "Collation hint",
                    Some("Tell Longhand how to assemble this item in the book. Auto lets Longhand decide."),
                    self.item.hint().small(),
                    None,
                    c,
                )
                .debug_selector(|| "inspector-hint".into())
            }))
    }

    pub(super) fn item_footer(&self, c: Colors, cx: &mut Context<Self>) -> Option<Div> {
        let item = self.subject.item()?;
        Some(
            v_flex()
                .gap_2()
                .child(
                    field_with_tooltip(
                        "Opening",
                        Some("Choose where this item starts on the page, or use the edition’s default."),
                        self.item.opening().small(),
                        None,
                        c,
                    )
                    .debug_selector(|| "inspector-opening".into()),
                )
                .child(
                    h_flex().items_center().gap_1().child(
                        Checkbox::new("inspector-contents")
                            .small()
                            .checked(item.show_in_contents)
                            .label("Show in contents")
                            .on_click(cx.listener(|this, value: &bool, _, cx| {
                                this.edit_item(|item| item.show_in_contents = *value, cx);
                            })),
                    ).child(field_tip(
                        "Show in contents",
                        "Clear to hide this entry from the table of contents, bookmarks and EPUB navigation. The text stays in the book.",
                        c,
                    )),
                )
                .child(
                    h_flex().items_center().gap_1().child(
                        Checkbox::new("inspector-include")
                            .small()
                            .checked(!item.excluded)
                            .label("Include in draft")
                            .on_click(cx.listener(|this, value: &bool, _, cx| {
                                this.edit_item(|item| item.excluded = !value, cx);
                            })),
                    ).child(field_tip(
                        "Include in draft",
                        "Clear to set this item aside without deleting it. Excluding a folder also excludes everything inside it.",
                        c,
                    )),
                ),
        )
    }
}
