//! The dropdown between the views of a document with several, Story Tools or the
//! Manuscript (`docs/design/ui/views/story-switcher.md`): the name of the
//! view shown and a chevron, at the left of every view's header. Its menu
//! lists the views, each with its key and a count where one helps
//! ("Findings · 4 open"), filtered as the writer types.
//!
//! The workspace makes one for each view it opens, which draws it first in its
//! header ([`view_title`]).

use std::hash::Hash;

use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::*;

use crate::binder::{ManuscriptView, StoryView};
use crate::workspace::{
    OpenCorkboard, OpenFindings, OpenKnowledge, OpenOutline, OpenProgress, OpenReading, OpenThreads, OpenTimeline,
};

const WIDTH: f32 = 116.;
const MENU_WIDTH: f32 = 300.;
/// The views' names in the menu, with a count beside them.
const NAME_WIDTH: f32 = 148.;

/// A view of a document that has several.
pub trait DocumentView: Copy + Default + Eq + Hash + 'static {
    const ID: &'static str;
    /// What the document is called, for example "Story Tools".
    const DOCUMENT: &'static str;

    fn all() -> &'static [Self];
    fn key(self) -> &'static str;
    fn label(self) -> &'static str;
    /// The command that opens the document at this view.
    fn open(self) -> Box<dyn Action>;
}

impl DocumentView for StoryView {
    const ID: &'static str = "story";
    const DOCUMENT: &'static str = StoryView::DOCUMENT;

    fn all() -> &'static [Self] {
        &Self::ALL
    }

    fn key(self) -> &'static str {
        Self::key(self)
    }

    fn label(self) -> &'static str {
        Self::label(self)
    }

    fn open(self) -> Box<dyn Action> {
        match self {
            Self::Timeline => Box::new(OpenTimeline),
            Self::Knowledge => Box::new(OpenKnowledge),
            Self::Threads => Box::new(OpenThreads),
            Self::Findings => Box::new(OpenFindings),
            Self::Progress => Box::new(OpenProgress),
        }
    }
}

impl DocumentView for ManuscriptView {
    const ID: &'static str = "manuscript";
    const DOCUMENT: &'static str = "Manuscript";

    fn all() -> &'static [Self] {
        &Self::ALL
    }

    fn key(self) -> &'static str {
        Self::key(self)
    }

    fn label(self) -> &'static str {
        Self::label(self)
    }

    fn open(self) -> Box<dyn Action> {
        match self {
            Self::Corkboard => Box::new(OpenCorkboard),
            Self::Outline => Box::new(OpenOutline),
            Self::Reading => Box::new(OpenReading),
        }
    }
}

pub type StorySwitcher = ViewSwitcher<StoryView>;
pub type ManuscriptSwitcher = ViewSwitcher<ManuscriptView>;

/// What the writer did with the dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitcherEvent<V> {
    /// Show this view.
    Picked(V),
    /// The menu closed without a choice: the keyboard goes back to the view.
    Dismissed,
}

/// A view in the menu.
#[derive(Clone, PartialEq)]
struct Entry<V> {
    view: V,
    /// "4 open".
    count: Option<SharedString>,
    /// Its key, as the writer types it.
    key: Option<SharedString>,
}

impl<V: DocumentView> SelectItem for Entry<V> {
    type Value = V;

    fn title(&self) -> SharedString {
        self.view.label().into()
    }

    fn render(&self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        h_flex()
            .w_full()
            .gap_2()
            .debug_selector({
                let view = self.view;
                move || format!("{}-view-{}", V::ID, view.key())
            })
            // As wide as the widest, so the keys line up.
            .child(
                h_flex()
                    .flex_none()
                    .w(px(NAME_WIDTH))
                    .gap_2()
                    .child(self.view.label())
                    .children(self.count.clone().map(|n| div().text_color(muted).child(format!("· {n}")))),
            )
            .children(self.key.clone().map(|key| div().flex_none().text_xs().text_color(muted).child(key)))
    }

    fn value(&self) -> &V {
        &self.view
    }
}

pub struct ViewSwitcher<V: DocumentView> {
    select: Entity<SelectState<SearchableVec<Entry<V>>>>,
    entries: Vec<Entry<V>>,
    shown: V,
    /// A view with a count beside it, "4 open".
    count: Option<(V, SharedString)>,
    /// A choice was made: the menu closing after it isn't a dismissal.
    picked: bool,
    _subscriptions: Vec<Subscription>,
}

impl<V: DocumentView> EventEmitter<SwitcherEvent<V>> for ViewSwitcher<V> {}

impl<V: DocumentView> ViewSwitcher<V> {
    pub fn new(shown: V, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let select = cx.new(|cx| SelectState::new(SearchableVec::new(Vec::new()), None, window, cx).searchable(true));
        let subscriptions = vec![
            cx.subscribe(&select, |this, _, event: &SelectEvent<SearchableVec<Entry<V>>>, cx| {
                let SelectEvent::Confirm(Some(view)) = event else { return };
                this.picked = true;
                cx.emit(SwitcherEvent::Picked(*view));
            }),
            cx.subscribe(&select, |this, _, _: &DismissEvent, cx| {
                if !std::mem::take(&mut this.picked) {
                    cx.emit(SwitcherEvent::Dismissed);
                }
            }),
        ];
        Self { select, entries: Vec::new(), shown, count: None, picked: false, _subscriptions: subscriptions }
    }

    /// Show a count beside a view in the menu.
    pub fn set_count(&mut self, count: Option<(V, SharedString)>, cx: &mut Context<Self>) {
        if self.count != count {
            self.count = count;
            cx.notify();
        }
    }

    /// Drop the menu down, with the keyboard in its filter.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync(window, cx);
        self.picked = false;
        self.select.update(cx, |select, cx| select.open(window, cx));
    }

    #[cfg(test)]
    pub fn is_open(&self, cx: &App) -> bool {
        self.select.read(cx).is_open()
    }

    /// Keep the menu to the keys bound and the counts now, and the view
    /// shown selected; not while it is open.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.select.read(cx).is_open() {
            return;
        }
        let entries: Vec<Entry<V>> = (V::all().iter().copied())
            .map(|view| Entry {
                view,
                count: self.count.as_ref().filter(|(counted, _)| *counted == view).map(|(_, count)| count.clone()),
                key: crate::keys::keys(view.open().as_ref(), cx).map(SharedString::from),
            })
            .collect();
        if self.entries != entries {
            self.entries.clone_from(&entries);
            self.select.update(cx, |select, cx| select.set_items(SearchableVec::new(entries), window, cx));
        }
        if self.select.read(cx).selected_value() != Some(&self.shown) {
            let shown = self.shown;
            self.select.update(cx, |select, cx| select.set_selected_value(&shown, window, cx));
        }
    }
}

impl<V: DocumentView> Render for ViewSwitcher<V> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync(window, cx);
        let selector = format!("{}-switcher", V::ID);
        div().debug_selector(move || selector).flex_none().w(px(WIDTH)).font_semibold().child(
            Select::new(&self.select)
                .small()
                .menu_width(px(MENU_WIDTH))
                .accessibility_label(format!("{} view", V::DOCUMENT))
                .search_placeholder(format!("{} view…", V::DOCUMENT)),
        )
    }
}

/// The first thing in a view's header: the dropdown, or in a view drawn on
/// its own (tests) the view's name.
pub fn view_title<V: DocumentView>(switcher: Option<&Entity<ViewSwitcher<V>>>, view: V) -> AnyElement {
    match switcher {
        Some(switcher) => switcher.clone().into_any_element(),
        None => div().flex_none().text_sm().font_semibold().child(view.label()).into_any_element(),
    }
}
