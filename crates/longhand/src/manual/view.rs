//! The manual as a read-only page in the editor area: a header with a
//! single fuzzy search bar over the entire manual (matching Settings), the
//! chapter list beside the page, links between chapters and to sections,
//! keys for the active keymap, and keyboard scrolling
//! (`docs/design/ui/help.md`).
//!
//! A chapter is drawn as one Markdown view per section, in a scrolling
//! column, so a section can be scrolled to the top and found again.

use std::collections::HashMap;

use gpui_kit::component::input::InputState;
use gpui_kit::component::text::TextViewState;
use gpui_kit::*;

use super::search::{self, Entry, Hit};
use super::{Chapter, Section, chapters, locate, resolve_link, sections};

mod find;
mod render;

actions!(
    manual,
    [
        ScrollDown,
        ScrollUp,
        PageDown,
        PageUp,
        /// Go to the top of the page.
        Top,
        /// Go to the bottom of the page.
        Bottom,
        NextChapter,
        PreviousChapter,
        /// Go back to where you were before following a link.
        Back,
        Forward,
        /// Focus the manual's fuzzy search bar.
        Find,
        /// Move to the next search result.
        FindNext,
        /// Move to the previous search result.
        FindPrevious,
        /// Clear search and return focus to the page.
        CloseFind,
        /// Open the selected search result.
        OpenResult,
    ]
);

pub const CONTEXT: &str = "Manual";
/// The chapter list and the page, not the search field: the keys that move
/// around the page (and in Helix and Vim, letters) apply only here.
pub const PAGE_CONTEXT: &str = "ManualPage";
/// The search field's wrapper.
pub const SEARCH_CONTEXT: &str = "ManualSearch";
/// A search result row.
pub const RESULT_CONTEXT: &str = "ManualResult";

/// How far a line's scroll moves.
const LINE: f32 = 48.;
/// The width of the page's text column.
const MEASURE: f32 = 760.;

/// A place in the manual: a chapter and one of its sections.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    chapter: usize,
    section: usize,
}

struct Part {
    section: Section,
    state: Entity<TextViewState>,
}

pub struct ManualView {
    focus: FocusHandle,
    pub(crate) reflow: crate::page::reflow::Reflow,
    width: Pixels,
    chapter: usize,
    parts: Vec<Part>,
    scroll: ScrollHandle,
    results_scroll: ScrollHandle,
    /// The section to scroll to once the page is laid out.
    pending: Option<usize>,
    /// The section last gone to: until the page scrolls, that is where it
    /// is, even if the end of the chapter keeps it from the top of the page.
    anchored: Option<usize>,
    /// The keymap the page's keys and search index were built for.
    keymap: Option<KeymapVersion>,
    back: Vec<Place>,
    forward: Vec<Place>,
    search: Entity<InputState>,
    query: String,
    entries: Vec<Entry>,
    hits: Vec<Hit>,
    /// Focus handles for search result rows, keyed by `(chapter, anchor)`.
    result_rows: HashMap<(usize, String), FocusHandle>,
    _subscriptions: Vec<Subscription>,
}

impl ManualView {
    /// Open at `location` (`keyboard.md#pickers`), or at the start.
    pub fn new(location: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search manual"));
        let subscriptions = vec![cx.subscribe_in(&search, window, Self::on_search_event)];
        let entries = search::index(cx);
        let mut this = Self {
            focus: cx.focus_handle(),
            reflow: Default::default(),
            width: window.viewport_size().width,
            chapter: 0,
            parts: Vec::new(),
            scroll: ScrollHandle::new(),
            results_scroll: ScrollHandle::new(),
            pending: None,
            anchored: None,
            keymap: None,
            back: Vec::new(),
            forward: Vec::new(),
            search,
            query: String::new(),
            entries,
            hits: Vec::new(),
            result_rows: HashMap::new(),
            _subscriptions: subscriptions,
        };
        this.load_chapter(0, cx);
        this.go_to(location, false, cx);
        this
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    /// Where the page is: the chapter, and the section at the top.
    pub fn location(&self) -> String {
        let file = self.shown_chapter().file;
        let section = self.current_section();
        match self.parts.get(section).map(|p| p.section.anchor.as_str()) {
            Some(anchor) if !anchor.is_empty() => format!("{file}#{anchor}"),
            _ => file.to_owned(),
        }
    }

    #[cfg(test)]
    pub fn query(&self) -> &str {
        &self.query
    }

    #[cfg(test)]
    pub fn hit_count(&self) -> usize {
        self.hits.len()
    }

    /// The chapter shown. `chapter` only ever holds an index into
    /// [`chapters`] ([`Self::load_chapter`] checks), so the fallback is never used.
    fn shown_chapter(&self) -> &'static Chapter {
        chapters().get(self.chapter).or_else(|| chapters().first()).expect("the manual has chapters")
    }

    /// The section the page is at: the one gone to, until the page
    /// scrolls; then the one at the top.
    fn current_section(&self) -> usize {
        self.pending.or(self.anchored).unwrap_or_else(|| self.top_section())
    }

    fn resize_page(&mut self, width: Pixels, breakpoint: Pixels) {
        // Preserve the scroll offset unless the chapters actually move
        // into or out of the menu. Consume this request in the same render.
        let changed = (width < breakpoint) != (self.width < breakpoint);
        if changed && !self.searching() && self.pending.is_none() {
            self.pending = Some(self.current_section());
        }
        self.width = width;
    }

    // Rewrapping earlier sections changes the offset needed to keep the
    // same line of this section at the top. Read their new heights after
    // layout without queuing a navigation request.
    fn preserve_passage(&self, cx: &mut Context<Self>) {
        let (section, within) = self.scroll.logical_scroll_top();
        let view = cx.entity().downgrade();
        cx.defer(move |cx| {
            let Some(view) = view.upgrade() else { return };
            view.update(cx, |this, cx| {
                let scroll = &this.scroll;
                let Some(part) = scroll.bounds_for_item(section) else { return };
                let y = scroll.bounds().top() - part.top() + within.max(px(1.) - part.size.height);
                let y = y.clamp(-scroll.max_offset().y, px(0.));
                if y != scroll.offset().y {
                    scroll.set_offset(point(px(0.), y));
                    cx.notify();
                }
            });
        });
    }

    #[cfg(test)]
    pub(crate) fn page_position(&self) -> (Pixels, Option<usize>) {
        (self.scroll.logical_scroll_top().1, self.pending)
    }

    /// The section at the top of the page.
    fn top_section(&self) -> usize {
        let top = self.scroll.bounds().top();
        (0..self.parts.len())
            .take_while(|ix| {
                self.scroll.bounds_for_item(*ix).is_some_and(|b| b.top() + self.scroll.offset().y <= top + px(1.))
            })
            .last()
            .unwrap_or(0)
    }

    fn place(&self) -> Place {
        Place { chapter: self.chapter, section: self.current_section() }
    }

    /// Go to `location` (`chapter.md`, `chapter.md#anchor`). With
    /// `remember`, Back returns to where the page was.
    pub fn go_to(&mut self, location: &str, remember: bool, cx: &mut Context<Self>) {
        let Some((chapter, anchor)) = locate(location) else { return };
        self.go_to_place(chapter, anchor.as_deref(), remember, cx);
    }

    fn go_to_place(&mut self, chapter: usize, anchor: Option<&str>, remember: bool, cx: &mut Context<Self>) {
        if remember {
            self.back.push(self.place());
            self.forward.clear();
        }
        if chapter != self.chapter {
            self.load_chapter(chapter, cx);
        }
        let section = anchor.and_then(|a| self.parts.iter().position(|p| p.section.anchor == a)).unwrap_or(0);
        self.pending = Some(section);
        self.anchored = Some(section);
        cx.notify();
    }

    /// Show `chapter`, with its keys in the active keymap.
    fn load_chapter(&mut self, chapter: usize, cx: &mut Context<Self>) {
        let Some(source) = chapters().get(chapter).map(|c| c.source) else { return };
        self.chapter = chapter;
        self.keymap = Some(cx.key_bindings().borrow().version());
        let text = super::expand(source, cx);
        self.parts = sections(&text)
            .into_iter()
            .map(|section| {
                let state = cx.new(|cx| TextViewState::markdown(&section.text, cx));
                Part { section, state }
            })
            .collect();
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// Follow a link on the page: in the manual, or out to the browser.
    fn follow_link(&mut self, url: &str, cx: &mut Context<Self>) {
        match resolve_link(self.shown_chapter().file, url) {
            Some((chapter, anchor)) => self.go_to_place(chapter, anchor.as_deref(), true, cx),
            None => cx.open_url(url),
        }
    }

    // ---- Scrolling ------------------------------------------------------

    fn scroll_by(&mut self, delta: Pixels, cx: &mut Context<Self>) {
        self.pending = None;
        self.anchored = None;
        let mut offset = self.scroll.offset();
        let max = self.scroll.max_offset().y;
        offset.y = (offset.y - delta).clamp(-max, px(0.));
        self.scroll.set_offset(offset);
        cx.notify();
    }

    fn page(&self) -> Pixels {
        (self.scroll.bounds().size.height - px(LINE)).max(px(LINE))
    }

    fn on_scroll_down(&mut self, _: &ScrollDown, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(px(LINE), cx);
    }

    fn on_scroll_up(&mut self, _: &ScrollUp, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_by(px(-LINE), cx);
    }

    fn on_page_down(&mut self, _: &PageDown, _: &mut Window, cx: &mut Context<Self>) {
        let page = self.page();
        self.scroll_by(page, cx);
    }

    fn on_page_up(&mut self, _: &PageUp, _: &mut Window, cx: &mut Context<Self>) {
        let page = self.page();
        self.scroll_by(-page, cx);
    }

    fn on_top(&mut self, _: &Top, _: &mut Window, cx: &mut Context<Self>) {
        self.pending = None;
        self.anchored = None;
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn on_bottom(&mut self, _: &Bottom, _: &mut Window, cx: &mut Context<Self>) {
        self.pending = None;
        self.anchored = None;
        self.scroll.set_offset(point(px(0.), -self.scroll.max_offset().y));
        cx.notify();
    }

    fn on_next_chapter(&mut self, _: &NextChapter, _: &mut Window, cx: &mut Context<Self>) {
        if self.chapter + 1 < chapters().len() {
            self.go_to_place(self.chapter + 1, None, true, cx);
        }
    }

    fn on_previous_chapter(&mut self, _: &PreviousChapter, _: &mut Window, cx: &mut Context<Self>) {
        if self.chapter > 0 {
            self.go_to_place(self.chapter - 1, None, true, cx);
        }
    }

    /// Go `back` to the page before, or forward again; `false` if there is none.
    pub fn travel(&mut self, back: bool, cx: &mut Context<Self>) -> bool {
        let here = self.place();
        let (from, to) = if back { (&mut self.back, &mut self.forward) } else { (&mut self.forward, &mut self.back) };
        let Some(place) = from.pop() else { return false };
        to.push(here);
        self.show_place(place, cx);
        true
    }

    // Past the manual's own pages, Back and Forward go on to the documents
    // open before it and after it.
    pub(super) fn on_back(&mut self, _: &Back, window: &mut Window, cx: &mut Context<Self>) {
        if !self.travel(true, cx) {
            window.dispatch_action(Box::new(crate::workspace::Back), cx);
        }
    }

    pub(super) fn on_forward(&mut self, _: &Forward, window: &mut Window, cx: &mut Context<Self>) {
        if !self.travel(false, cx) {
            window.dispatch_action(Box::new(crate::workspace::Forward), cx);
        }
    }

    fn show_place(&mut self, place: Place, cx: &mut Context<Self>) {
        if place.chapter != self.chapter {
            self.load_chapter(place.chapter, cx);
        }
        let section = place.section.min(self.parts.len().saturating_sub(1));
        self.pending = Some(section);
        self.anchored = Some(section);
        cx.notify();
    }
}
