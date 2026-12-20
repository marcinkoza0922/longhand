//! Searchable dropdown delegates for `Select`: a list of choices with
//! optional muted details, an optional `"None"` row, and an optional
//! create-on-the-fly row (`"New character “Lira Hale”"`) when the writer
//! types a name that isn't already in the list.

use gpui_kit::component::select::{SelectDelegate, SelectItem};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, IndexPath, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The value carried by an item in [`ChoiceDelegate`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChoiceValue<V: Clone + PartialEq> {
    None,
    Item(V),
    Create(String),
}

/// One row in a searchable choice dropdown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChoiceItem<V: Clone + PartialEq> {
    pub label: SharedString,
    pub detail: Option<SharedString>,
    pub value: ChoiceValue<V>,
}

impl<V: Clone + PartialEq> ChoiceItem<V> {
    pub fn item(label: impl Into<SharedString>, detail: Option<SharedString>, value: V) -> Self {
        Self { label: label.into(), detail, value: ChoiceValue::Item(value) }
    }

    pub fn none(label: impl Into<SharedString>, detail: Option<SharedString>) -> Self {
        Self { label: label.into(), detail, value: ChoiceValue::None }
    }
}

impl<V: Clone + PartialEq + 'static> SelectItem for ChoiceItem<V> {
    type Value = ChoiceValue<V>;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn render(&self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let is_create = matches!(self.value, ChoiceValue::Create(_));
        let has_detail = self.detail.is_some();
        h_flex()
            .gap_2()
            .w_full()
            .min_w_0()
            .items_center()
            .when(is_create, |row| row.child(Icon::new(IconName::Plus).xsmall().text_color(muted)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(has_detail, |d| d.flex_shrink_0().max_w(relative(0.72)))
                    .child(self.label.clone()),
            )
            .children(self.detail.clone().map(|d| div().min_w_0().truncate().text_xs().text_color(muted).child(d)))
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }

    fn matches(&self, query: &str) -> bool {
        let text = match &self.detail {
            Some(detail) => format!("{} {detail}", self.label).to_lowercase(),
            None => self.label.to_lowercase(),
        };
        query.to_lowercase().split_whitespace().all(|word| text.contains(word))
    }
}

/// A searchable [`SelectDelegate`] that filters items word-by-word and, when
/// `create_label` is set, appends a row to create the typed name whenever no
/// existing entry matches it exactly.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ChoiceDelegate<V: Clone + PartialEq + 'static> {
    items: Vec<ChoiceItem<V>>,
    create_label: Option<SharedString>,
    matched: Vec<ChoiceItem<V>>,
}

impl<V: Clone + PartialEq + 'static> ChoiceDelegate<V> {
    pub fn new(items: Vec<ChoiceItem<V>>, create_label: Option<SharedString>) -> Self {
        let matched = items.clone();
        Self { items, create_label, matched }
    }

    pub fn same_source(&self, other: &Self) -> bool {
        self.items == other.items && self.create_label == other.create_label
    }
}

impl<V: Clone + PartialEq + 'static> SelectDelegate for ChoiceDelegate<V> {
    type Item = ChoiceItem<V>;

    fn items_count(&self, _section: usize) -> usize {
        self.matched.len()
    }

    fn item(&self, ix: IndexPath) -> Option<&Self::Item> {
        self.matched.get(ix.row)
    }

    fn position<T>(&self, value: &T) -> Option<IndexPath>
    where
        Self::Item: SelectItem<Value = T>,
        T: PartialEq,
    {
        self.matched.iter().position(|item| item.value() == value).map(IndexPath::new)
    }

    fn perform_search(&mut self, query: &str, _: &mut Window, _: &mut App) -> Task<()> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            self.matched = self.items.clone();
            return Task::ready(());
        }
        let lower = trimmed.to_lowercase();
        let mut matched: Vec<ChoiceItem<V>> = self.items.iter().filter(|item| item.matches(trimmed)).cloned().collect();
        // Put prefix matches ahead of substring matches, keeping the original order within each group.
        matched.sort_by_key(|item| !item.label.to_lowercase().starts_with(&lower));
        if let Some(create) = &self.create_label
            && !self
                .items
                .iter()
                .any(|item| !matches!(item.value, ChoiceValue::None) && item.label.to_lowercase() == lower)
        {
            matched.push(ChoiceItem {
                label: format!("{create} “{trimmed}”").into(),
                detail: None,
                value: ChoiceValue::Create(trimmed.to_owned()),
            });
        }
        self.matched = matched;
        Task::ready(())
    }
}
