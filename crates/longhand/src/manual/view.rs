//! The manual as a read-only page in the editor area: the chapter list
//! beside the page, links between chapters and to sections, keys for the
//! active keymap, keyboard scrolling and find in the page
//! (`docs/design.md` §8, Help).
//!
//! A chapter is drawn as one Markdown view per section, in a scrolling
//! column, so a section can be scrolled to the top and found again.

use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::text::{RangeHighlight, TextView, TextViewState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Section, chapters, locate, resolve_link, sections};
use crate::keys;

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
        /// Find text in this chapter.
        Find,
        FindNext,
        FindPrevious,
        CloseFind,
    ]
);

pub const CONTEXT: &str = "Manual";
/// The chapter list and the page, not the find field: the keys that move
/// around the page (and in Helix and Vim, letters) apply only here.
pub const PAGE_CONTEXT: &str = "ManualPage";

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
    chapter: usize,
    parts: Vec<Part>,
    scroll: ScrollHandle,
    /// The section to scroll to once the page is laid out.
    pending: Option<usize>,
    /// The section last gone to: until the page scrolls, that is where it
    /// is, even if the end of the chapter keeps it from the top of the page.
    anchored: Option<usize>,
    /// The keymap the page's keys were written for.
    keymap: Option<KeymapVersion>,
    back: Vec<Place>,
    forward: Vec<Place>,
    find: Entity<InputState>,
    find_open: bool,
    /// Matches of the find query: part and range in its rendered text.
    matches: Vec<(usize, Range<usize>)>,
    current: Option<usize>,
    /// The matches need finding again (the query or the page changed).
    find_dirty: bool,
    _subscriptions: Vec<Subscription>,
}

impl ManualView {
    /// Open at `location` (`keyboard.md#pickers`), or at the start.
    pub fn new(location: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Find in this chapter"));
        let subscriptions = vec![cx.subscribe_in(&find, window, Self::on_find_event)];
        let mut this = Self {
            focus: cx.focus_handle(),
            chapter: 0,
            parts: Vec::new(),
            scroll: ScrollHandle::new(),
            pending: None,
            anchored: None,
            keymap: None,
            back: Vec::new(),
            forward: Vec::new(),
            find,
            find_open: false,
            matches: Vec::new(),
            current: None,
            find_dirty: false,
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
        let file = chapters()[self.chapter].file;
        let section = self.current_section();
        match self.parts.get(section).map(|p| p.section.anchor.as_str()) {
            Some(anchor) if !anchor.is_empty() => format!("{file}#{anchor}"),
            _ => file.to_owned(),
        }
    }

    /// The section the page is at: the one gone to, until the page
    /// scrolls; then the one at the top.
    fn current_section(&self) -> usize {
        self.pending.or(self.anchored).unwrap_or_else(|| self.top_section())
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
        self.chapter = chapter;
        self.keymap = Some(cx.key_bindings().borrow().version());
        let text = super::expand(chapters()[chapter].source, cx);
        self.parts = sections(&text)
            .into_iter()
            .map(|section| {
                let state = cx.new(|cx| TextViewState::markdown(&section.text, cx));
                Part { section, state }
            })
            .collect();
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.find_dirty = true;
        cx.notify();
    }

    /// Follow a link on the page: in the manual, or out to the browser.
    fn follow_link(&mut self, url: &str, cx: &mut Context<Self>) {
        match resolve_link(chapters()[self.chapter].file, url) {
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

    fn on_back(&mut self, _: &Back, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.back.pop() {
            self.forward.push(self.place());
            self.show_place(place, cx);
        }
    }

    fn on_forward(&mut self, _: &Forward, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = self.forward.pop() {
            self.back.push(self.place());
            self.show_place(place, cx);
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

    // ---- Find -----------------------------------------------------------

    fn on_find(&mut self, _: &Find, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = true;
        self.find.update(cx, |input, cx| {
            let len = input.text().len();
            input.set_selected_range(0..len, cx);
            input.focus(window, cx);
        });
        self.find_dirty = true;
        cx.notify();
    }

    fn on_close_find(&mut self, _: &CloseFind, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = false;
        self.matches.clear();
        self.current = None;
        for part in &self.parts {
            part.state.update(cx, |state, cx| state.clear_range_highlights(cx));
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn on_find_next(&mut self, _: &FindNext, _: &mut Window, cx: &mut Context<Self>) {
        self.step_match(true, cx);
    }

    fn on_find_previous(&mut self, _: &FindPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.step_match(false, cx);
    }

    fn on_find_event(&mut self, _: &Entity<InputState>, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                self.current = None;
                self.find_dirty = true;
                cx.notify();
            }
            InputEvent::PressEnter { shift, .. } => self.step_match(!*shift, cx),
            _ => {}
        }
    }

    fn step_match(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.update_matches(cx);
        let count = self.matches.len();
        if count == 0 {
            return;
        }
        self.current = Some(match (self.current, forward) {
            (None, true) => self.first_match_from_top(),
            (None, false) => self.first_match_from_top().checked_sub(1).unwrap_or(count - 1),
            (Some(ix), true) => (ix + 1) % count,
            (Some(ix), false) => ix.checked_sub(1).unwrap_or(count - 1),
        });
        self.show_matches(true, cx);
    }

    /// The first match at or after the section at the top of the page.
    fn first_match_from_top(&self) -> usize {
        let top = self.top_section();
        self.matches.iter().position(|(part, _)| *part >= top).unwrap_or(0)
    }

    /// Find the query in the page again, if it changed or the page did.
    fn update_matches(&mut self, cx: &mut Context<Self>) {
        if !self.find_dirty {
            return;
        }
        let query = self.find.read(cx).value().to_string();
        let query = query.trim();
        self.matches.clear();
        let mut parsed = true;
        if self.find_open && !query.is_empty() {
            for (ix, part) in self.parts.iter().enumerate() {
                let text = part.state.read(cx).rendered_text();
                parsed &= text.source() == part.section.text.trim_end();
                self.matches.extend(find_all(text.as_str(), query).into_iter().map(|range| (ix, range)));
            }
        }
        // Until every section has been parsed, its text isn't there to find.
        self.find_dirty = !parsed;
        if self.current.is_some_and(|c| c >= self.matches.len()) {
            self.current = None;
        }
        self.show_matches(false, cx);
    }

    /// Highlight every match, the current one more strongly; with `reveal`,
    /// scroll the current one into view.
    fn show_matches(&mut self, reveal: bool, cx: &mut Context<Self>) {
        let theme = cx.theme();
        let (other, current) = (theme.warning.opacity(0.3), theme.warning.opacity(0.75));
        for (ix, part) in self.parts.iter().enumerate() {
            let highlights: Vec<RangeHighlight> = self
                .matches
                .iter()
                .enumerate()
                .filter(|(_, (p, _))| *p == ix)
                .map(|(m, (_, range))| {
                    RangeHighlight::new(range.clone(), if Some(m) == self.current { current } else { other })
                })
                .collect();
            part.state.update(cx, |state, cx| {
                if highlights.is_empty() {
                    state.clear_range_highlights(cx);
                } else {
                    let _ = state.set_range_highlights(highlights, cx);
                }
            });
        }
        if reveal && let Some((part, range)) = self.current.and_then(|c| self.matches.get(c)).cloned() {
            self.pending = None;
            self.anchored = None;
            self.parts[part].state.update(cx, |state, cx| {
                let _ = state.reveal_range(range, cx);
            });
        }
        cx.notify();
    }

    // ---- Rendering ------------------------------------------------------

    fn render_chapters(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, accent, selected_bg) = (theme.muted_foreground, theme.foreground, theme.list_active);
        let top = self.current_section();
        let mut list = v_flex().id("manual-chapters").py_2().gap_0p5().overflow_y_scroll();
        for (ix, chapter) in chapters().iter().enumerate() {
            let current = ix == self.chapter;
            list = list.child(
                div()
                    .id(("manual-chapter", ix))
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .mx_1()
                    .text_sm()
                    .cursor_pointer()
                    .when(current, |this| this.bg(selected_bg).font_semibold().text_color(accent))
                    .hover(|this| this.bg(theme.list_hover))
                    .child(chapter.title.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to_place(ix, None, true, cx))),
            );
            if current {
                // The chapter's sections, to jump to.
                for (part, p) in self.parts.iter().enumerate().filter(|(_, p)| p.section.level == 2) {
                    let anchor = p.section.anchor.clone();
                    list = list.child(
                        div()
                            .id(("manual-section", part))
                            .pl_6()
                            .pr_3()
                            .py_0p5()
                            .mx_1()
                            .text_xs()
                            .truncate()
                            .cursor_pointer()
                            .text_color(if part == top { accent } else { muted })
                            .hover(|this| this.bg(theme.list_hover))
                            .child(p.section.title.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let chapter = this.chapter;
                                this.go_to_place(chapter, Some(&anchor), true, cx);
                            })),
                    );
                }
            }
        }
        v_flex()
            .flex_none()
            .w(px(240.))
            .h_full()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(div().px_3().pt_2().text_xs().text_color(muted).child("MANUAL"))
            .child(div().flex_1().min_h_0().child(list))
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let tip = |label: &str, action: &dyn Action| keys::tooltip(label, action, cx);
        let button = |id: &'static str, label: &'static str, tooltip: SharedString, action: Box<dyn Action>| {
            Button::new(id)
                .ghost()
                .xsmall()
                .label(label)
                .tooltip(tooltip)
                .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
        };
        let count = match (self.matches.len(), self.current) {
            (0, _) => "No matches".to_owned(),
            (n, Some(c)) => format!("{} of {n}", c + 1),
            (n, None) => format!("{n} matches"),
        };
        h_flex()
            .flex_none()
            .gap_1()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .child(
                button("manual-back", "Back", tip("Back to where you were", &Back), Box::new(Back))
                    .disabled(self.back.is_empty()),
            )
            .child(
                button("manual-forward", "Forward", tip("Forward again", &Forward), Box::new(Forward))
                    .disabled(self.forward.is_empty()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .px_2()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(chapters()[self.chapter].title.clone()),
            )
            .when(self.find_open, |this| {
                this.child(div().w(px(220.)).child(Input::new(&self.find).small()))
                    .child(div().text_xs().text_color(theme.muted_foreground).child(count))
                    .child(button(
                        "manual-find-previous",
                        "Previous",
                        tip("Previous match", &FindPrevious),
                        Box::new(FindPrevious),
                    ))
                    .child(button("manual-find-next", "Next", tip("Next match", &FindNext), Box::new(FindNext)))
                    .child(button("manual-find-close", "Close", tip("Stop finding", &CloseFind), Box::new(CloseFind)))
            })
            .when(!self.find_open, |this| {
                this.child(button("manual-find", "Find", tip("Find in this chapter", &Find), Box::new(Find)))
            })
            .child(button(
                "manual-search",
                "Search the manual",
                tip("Search every chapter", &crate::picker::Manual),
                Box::new(crate::picker::Manual),
            ))
    }

    fn render_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let scroll = self.scroll.clone();
        let parts = self.parts.iter().map(|part| {
            let this = this.clone();
            let scroll = scroll.clone();
            // The sections are the scrolled element's own children, so the
            // scroll handle can scroll to each.
            div().w_full().max_w(px(MEASURE)).px_8().pb_2().child(
                TextView::new(&part.state)
                    .on_link_click(move |url, _, _, cx| {
                        this.update(cx, |view, cx| view.follow_link(url, cx)).ok();
                    })
                    .on_reveal(move |line, window, _| reveal_line(&scroll, line, window)),
            )
        });
        v_flex()
            .id("manual-page")
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .pt_4()
            .pb(px(240.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_scroll(cx.listener(|this, _, _, cx| {
                // Scrolled by hand: the page is where its top is now.
                this.anchored = None;
                cx.notify();
            }))
            .children(parts)
    }
}

/// Scroll the page so a found line is in view, with some room around it.
fn reveal_line(scroll: &ScrollHandle, line: Bounds<Pixels>, window: &mut Window) {
    let view = scroll.bounds();
    let margin = px(LINE);
    let mut offset = scroll.offset();
    if line.top() < view.top() + margin {
        offset.y += view.top() + margin - line.top();
    } else if line.bottom() > view.bottom() - margin {
        offset.y -= line.bottom() - (view.bottom() - margin);
    } else {
        return;
    }
    offset.y = offset.y.clamp(-scroll.max_offset().y, px(0.));
    scroll.set_offset(offset);
    window.refresh();
}

/// Where `query` occurs in `text`, ignoring ASCII case.
fn find_all(text: &str, query: &str) -> Vec<Range<usize>> {
    let len = query.len();
    if len == 0 {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut start = 0;
    while start + len <= text.len() {
        if text.is_char_boundary(start)
            && text.is_char_boundary(start + len)
            && text[start..start + len].eq_ignore_ascii_case(query)
        {
            found.push(start..start + len);
            start += len;
        } else {
            start += 1;
        }
    }
    found
}

impl Render for ManualView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A new keymap (another preset, the writer's file reloaded): write
        // the page's keys again.
        let version = cx.key_bindings().borrow().version();
        if self.keymap != Some(version) {
            let place = self.place();
            self.load_chapter(self.chapter, cx);
            self.pending = Some(place.section.min(self.parts.len().saturating_sub(1)));
        }
        // Scroll to the section asked for once every section is parsed, so
        // the ones above it have their heights.
        if let Some(section) = self.pending {
            let parsed =
                self.parts.iter().all(|p| p.state.read(cx).rendered_text().source() == p.section.text.trim_end());
            if parsed {
                if section == 0 {
                    // The very top, with the page's margin above the title.
                    self.scroll.set_offset(point(px(0.), px(0.)));
                } else {
                    self.scroll.scroll_to_top_of_item(section);
                }
                self.pending = None;
            } else {
                cx.notify();
            }
        }
        if self.find_dirty && self.find_open {
            self.update_matches(cx);
        }
        let theme = cx.theme();
        v_flex()
            .id("manual")
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_scroll_down))
            .on_action(cx.listener(Self::on_scroll_up))
            .on_action(cx.listener(Self::on_page_down))
            .on_action(cx.listener(Self::on_page_up))
            .on_action(cx.listener(Self::on_top))
            .on_action(cx.listener(Self::on_bottom))
            .on_action(cx.listener(Self::on_next_chapter))
            .on_action(cx.listener(Self::on_previous_chapter))
            .on_action(cx.listener(Self::on_back))
            .on_action(cx.listener(Self::on_forward))
            .on_action(cx.listener(Self::on_find))
            .on_action(cx.listener(Self::on_find_next))
            .on_action(cx.listener(Self::on_find_previous))
            .on_action(cx.listener(Self::on_close_find))
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.render_toolbar(cx))
            .child(
                h_flex()
                    .id("manual-body")
                    .key_context(PAGE_CONTEXT)
                    .track_focus(&self.focus)
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_chapters(cx))
                    .child(self.render_page(cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::find_all;

    #[test]
    fn finds_ignoring_case() {
        assert_eq!(find_all("Pickers and pickers", "picker"), [0..6, 12..18]);
        assert_eq!(find_all("café Café CAFÉ", "café"), [0..5, 6..11], "ASCII case only");
        assert_eq!(find_all("aaa", "aa"), [0..2]);
        assert!(find_all("text", "").is_empty());
    }
}
