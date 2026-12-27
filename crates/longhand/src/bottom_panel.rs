//! Search and Highlights below the editor.
use gpui_kit::*;




pub(crate) mod diff_view;
mod highlights;
pub(crate) use highlights::Highlight;
mod items;
mod render;


pub(crate) use crate::history_view::full_time;
pub use items::BottomPanelEvent;
pub(crate) use render::{Colors, empty, list_row};
use render::group_header;

pub const CONTEXT: &str = "BottomPanel";

actions!(
    bottom_panel,
    [
        /// Select the next row.
        SelectNext,
        /// Select the previous row.
        SelectPrevious,
        SelectFirst,
        SelectLast,
        /// Open what the selected row is about.
        Activate,
        NextTab,
        PreviousTab,
        /// History: switch between the open document and the whole project.
        ToggleHistoryScope,
        /// History: switch the diff between the commit's changes and the
        /// version compared with now.
        ToggleHistoryCompare,
    ]
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Search,
    Highlights,
}

impl Tab {
    pub fn key(self) -> &'static str {
        match self {
            Self::Search => "search",
            Self::Highlights => "highlights",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "search" => Some(Self::Search),
            "highlights" => Some(Self::Highlights),
            _ => None,
        }
    }
}

pub struct BottomPanel {
    tab: Tab,
    highlights: highlights::List,
    palette: Entity<longhand_core::color_palette::ColorPalette>,
    /// The Search tab, once the workspace has made it.
    search: Option<Entity<crate::search_panel::SearchPanel>>,
    focus: FocusHandle,
    _search_subscription: Option<Subscription>,
}

impl EventEmitter<BottomPanelEvent> for BottomPanel {}

impl Focusable for BottomPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BottomPanel {
    pub fn new(tab: Tab, palette: Entity<longhand_core::color_palette::ColorPalette>, cx: &mut Context<Self>) -> Self {
        Self {
            palette,
            tab,
            highlights: Default::default(),
            search: None,
            focus: cx.focus_handle(),
            _search_subscription: None,
        }
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.tab != tab {
            self.tab = tab;
            cx.notify();
        }
    }

    /// Give the panel the keyboard: in Search, its list of results.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match (&self.tab, &self.search) {
            (Tab::Search, Some(search)) => search.update(cx, |search, cx| search.focus_results(window, cx)),
            _ => self.focus.focus(window, cx),
        }
    }

    pub fn set_search(&mut self, search: Entity<crate::search_panel::SearchPanel>, cx: &mut Context<Self>) {
        self._search_subscription = Some(cx.observe(&search, |_, _, cx| cx.notify()));
        self.search = Some(search);
    }

    // ---- Actions ----------------------------------------------------------

    fn on_select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|ix, len| (ix + 1).min(len.saturating_sub(1)), cx);
    }

    fn on_select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|ix, _| ix.saturating_sub(1), cx);
    }

    fn on_select_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|_, _| 0, cx);
    }

    fn on_select_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(|_, len| len.saturating_sub(1), cx);
    }

    fn move_selection(&mut self, to: impl Fn(usize, usize) -> usize, cx: &mut Context<Self>) {
        match self.tab {
            Tab::Highlights => self.highlights.select(to(self.highlights.selected, self.highlights.len()), cx),
            // The Search tab handles its own keys.
            Tab::Search => {}
        }
    }

    fn on_activate(&mut self, _: &Activate, _: &mut Window, cx: &mut Context<Self>) {
        if self.tab == Tab::Highlights {
            self.highlights.activate(cx);
        }
    }

    fn on_next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(true, cx);
        // Search's list has the keyboard in its tab, the panel elsewhere.
        self.focus(window, cx);
    }

    fn on_previous_tab(&mut self, _: &PreviousTab, window: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(false, cx);
        self.focus(window, cx);
    }

    fn switch_tab(&mut self, _: bool, cx: &mut Context<Self>) {
        self.set_tab(match self.tab {
            Tab::Search => Tab::Highlights,
            Tab::Highlights => Tab::Search,
        }, cx);
    }
}
