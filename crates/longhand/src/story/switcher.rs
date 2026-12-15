//! The Story document's view dropdown
//! (`docs/design/ui/views/story-switcher.md`): the name of the view shown
//! and a chevron, at the left of every view's header. Its menu lists the
//! views, each with its key and a count where one helps ("Findings · 4
//! open"), filtered as the writer types.
//!
//! The workspace owns the one switcher and gives it to each view it opens;
//! a view draws it first in its header ([`view_title`]).

use gpui_kit::component::select::{SearchableVec, Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::*;

use crate::binder::StoryView;
use crate::workspace::{OpenFindings, OpenKnowledge, OpenProgress, OpenThreads, OpenTimeline};

const WIDTH: f32 = 116.;
const MENU_WIDTH: f32 = 300.;
/// The views' names in the menu, with a count beside them.
const NAME_WIDTH: f32 = 148.;

/// What the writer did with the dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitcherEvent {
    /// Show this view.
    Picked(StoryView),
    /// The menu closed without a choice: the keyboard goes back to the view.
    Dismissed,
}

/// A view in the menu.
#[derive(Clone, PartialEq)]
struct Entry {
    view: StoryView,
    /// "4 open".
    count: Option<SharedString>,
    /// Its key, as the writer types it.
    key: Option<SharedString>,
}

impl SelectItem for Entry {
    type Value = StoryView;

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
                move || format!("story-view-{}", view.key())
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

    fn value(&self) -> &StoryView {
        &self.view
    }
}

pub struct StorySwitcher {
    select: Entity<SelectState<SearchableVec<Entry>>>,
    entries: Vec<Entry>,
    shown: StoryView,
    open_findings: usize,
    /// A choice was made: the menu closing after it isn't a dismissal.
    picked: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SwitcherEvent> for StorySwitcher {}

impl StorySwitcher {
    pub fn new(shown: StoryView, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let select = cx.new(|cx| SelectState::new(SearchableVec::new(Vec::new()), None, window, cx).searchable(true));
        let subscriptions = vec![
            cx.subscribe(&select, |this, _, event: &SelectEvent<SearchableVec<Entry>>, cx| {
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
        Self { select, entries: Vec::new(), shown, open_findings: 0, picked: false, _subscriptions: subscriptions }
    }

    /// The view the document shows.
    pub fn set_shown(&mut self, view: StoryView, cx: &mut Context<Self>) {
        self.shown = view;
        cx.notify();
    }

    pub fn set_open_findings(&mut self, count: usize, cx: &mut Context<Self>) {
        if self.open_findings != count {
            self.open_findings = count;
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
        let entries: Vec<Entry> = (StoryView::ALL.into_iter())
            .map(|view| Entry {
                view,
                count: (view == StoryView::Findings && self.open_findings > 0)
                    .then(|| format!("{} open", self.open_findings).into()),
                key: crate::keys::keys(open_action(view).as_ref(), cx).map(SharedString::from),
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

/// The command that opens the Story document at a view.
pub fn open_action(view: StoryView) -> Box<dyn Action> {
    match view {
        StoryView::Timeline => Box::new(OpenTimeline),
        StoryView::Knowledge => Box::new(OpenKnowledge),
        StoryView::Threads => Box::new(OpenThreads),
        StoryView::Findings => Box::new(OpenFindings),
        StoryView::Progress => Box::new(OpenProgress),
    }
}

impl Render for StorySwitcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync(window, cx);
        div().debug_selector(|| "story-switcher".into()).flex_none().w(px(WIDTH)).font_semibold().child(
            Select::new(&self.select)
                .small()
                .menu_width(px(MENU_WIDTH))
                .accessibility_label("Story view")
                .search_placeholder("Story view…"),
        )
    }
}

/// The first thing in a view's header: the dropdown, or in a view drawn on
/// its own (tests) the view's name.
pub fn view_title(switcher: Option<&Entity<StorySwitcher>>, view: StoryView) -> AnyElement {
    match switcher {
        Some(switcher) => switcher.clone().into_any_element(),
        None => div().flex_none().text_sm().font_semibold().child(view.label()).into_any_element(),
    }
}
