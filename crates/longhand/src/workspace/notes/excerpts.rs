//! Browse saved quotations in the leading page's inspector.

use gpui_kit::component::button::Button;
use gpui_kit::component::input::{IndentInline, OutdentInline, Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::note::web::Excerpt;
use longhand_core::web::WebAddress;

mod delete;
use super::{Doc, NoteDoc, ShowExcerpts, Workspace};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Page {
    editor: EntityId,
    generation: u64,
    revision: u64,
}

struct Detail {
    actions: [FocusHandle; 4],
    snapshot: Excerpt,
    quote: Entity<TextareaState>,
    address: Entity<TextareaState>,
    attribution: String,
    error: Option<&'static str>,
}

#[derive(Clone, Copy)]
enum Action {
    Passage,
    Address,
    Review,
    Delete,
}

const ACTIONS: [(&str, &str, Action); 4] = [
    ("excerpt-copy", "Copy excerpt", Action::Passage),
    ("excerpt-address", "Copy web address", Action::Address),
    ("excerpt-open", "Open in browser…", Action::Review),
    ("excerpt-delete", "Delete excerpt…", Action::Delete),
];

pub(in crate::workspace) struct Browser {
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    page: Option<Page>,
    selected: String,
    detail: Option<Detail>,
    #[cfg(test)]
    pub rows: usize,
}

#[cfg(test)]
impl Browser {
    pub fn copy_focused(&self, window: &Window) -> bool {
        self.detail.as_ref().is_some_and(|d| d.actions.first().is_some_and(|f| f.is_focused(window)))
    }

    pub fn selection(&self) -> &str {
        &self.selected
    }

    pub fn snapshot(&self, cx: &App) -> Option<(String, String, String)> {
        let detail = self.detail.as_ref()?;
        Some((
            detail.quote.read(cx).value().to_string(),
            detail.address.read(cx).value().to_string(),
            detail.attribution.clone(),
        ))
    }
}

impl Browser {
    pub(in crate::workspace) fn new(cx: &mut Context<Workspace>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            scroll: UniformListScrollHandle::new(),
            page: None,
            selected: String::new(),
            detail: None,
            #[cfg(test)]
            rows: 0,
        }
    }
}

pub(in crate::workspace) fn preview(text: &str) -> String {
    let mut chars = text.chars();
    let mut label: String = chars
        .by_ref()
        .take(96)
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect();
    if chars.next().is_some() {
        label.push('…');
    }
    format!("“{label}”")
}

impl Workspace {
    fn quotations<'a>(&self, cx: &'a App) -> Option<(Page, &'a [Excerpt])> {
        let Doc::Note(NoteDoc::Text(editor)) = &self.pane.open.as_ref()?.doc else {
            return None;
        };
        let body = editor.read(cx);
        let page = Page {
            editor: editor.entity_id(),
            generation: self.web_generation.get(),
            revision: body.bookmark_revision()?,
        };
        let entries = body.page_base.as_ref()?.bookmark()?.excerpts();
        (!entries.is_empty()).then_some((page, entries))
    }

    pub(in crate::workspace) fn has_excerpts(&self, cx: &App) -> bool {
        self.quotations(cx).is_some()
    }

    pub(in crate::workspace) fn inspector_has_focus(&self, window: &Window, cx: &App) -> bool {
        self.panels.excerpts.focus.contains_focused(window, cx)
            || self.inspector.read(cx).contains_focus(window, cx)
    }

    pub(super) fn on_show_excerpts(
        &mut self,
        _: &ShowExcerpts,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_excerpts(cx) {
            self.show_excerpts(window, cx);
        }
    }

    pub(in crate::workspace) fn show_excerpts(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_excerpts(window, cx);
        self.set_inspector_shown(true, window, cx);
        self.panels.excerpts.detail = None;
        self.panels.excerpts.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn reveal_capture(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.show_excerpts(window, cx);
        if let Some(page) = self.panels.excerpts.page {
            self.select_excerpt(page, id, true, window, cx);
        }
    }

    fn select_excerpt(
        &mut self,
        page: Page,
        id: &str,
        reveal: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((current, entries)) = self.quotations(cx) else {
            return;
        };
        if current != page || self.panels.excerpts.page != Some(page) {
            return;
        }
        let Some((index, entry)) = entries.iter().enumerate().find(|(_, e)| e.id == id) else {
            return;
        };
        self.panels.excerpts.selected = entry.id.clone();
        self.panels
            .excerpts
            .scroll
            .scroll_to_item(index, ScrollStrategy::Nearest);
        if reveal {
            let snapshot = entry.clone();
            let source = &entry.source;
            let attribution = [&source.author, &source.publication, &source.accessed]
                .into_iter()
                .filter_map(|field| field.as_deref())
                .collect::<Vec<_>>()
                .join(" · ");
            let text = entry.text.clone();
            let url = source.url.clone();
            let quote = cx.new(|cx| TextareaState::new(window, cx).rows(8).default_value(text));
            let address = cx.new(|cx| TextareaState::new(window, cx).rows(3).default_value(url));
            quote.focus_handle(cx).focus(window, cx);
            self.panels.excerpts.detail = Some(Detail {
                actions: std::array::from_fn(|_| cx.focus_handle()),
                snapshot,
                quote,
                address,
                attribution,
                error: None,
            });
        }
        cx.notify();
    }

    fn excerpt_action(
        &mut self,
        detail: EntityId,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let browser = &self.panels.excerpts;
        let Some(current) = &browser.detail else { return };
        if current.quote.entity_id() != detail || browser.page != self.quotations(cx).map(|(page, _)| page) {
            return;
        }
        let id = browser.selected.clone();
        let entry = self.bookmark_origin(cx).and_then(|origin| {
            self.check_origin(&origin, cx.entity_id(), cx).ok()?;
            let entry = origin.excerpt(&id)?;
            if entry != &current.snapshot {
                return None;
            }
            let address = WebAddress::parse(&entry.source.url).ok()?;
            Some((entry.text.clone(), address, origin))
        });
        let Some((text, address, origin)) = entry else {
            if let Some(d) = &mut self.panels.excerpts.detail {
                d.error = Some("The page changed or is unavailable. Check it and retry, or select the text to copy it.");
            }
            cx.notify();
            return;
        };
        if let Some(d) = &mut self.panels.excerpts.detail {
            d.error = None;
        }
        match action {
            Action::Passage => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Action::Address => cx.write_to_clipboard(ClipboardItem::new_string(address.supplied().to_owned())),
            Action::Delete => self.confirm_excerpt_delete(origin, detail, window, cx),
            Action::Review => crate::editor::web::review::review_address(
                address,
                move |cx| {
                    let owner = origin.owner.upgrade()?;
                    let ws = owner.read(cx);
                    let browser = &ws.panels.excerpts;
                    if browser.selected != id || browser.detail.as_ref()?.quote.entity_id() != detail {
                        return None;
                    }
                    ws.check_origin(&origin, owner.entity_id(), cx).ok()?;
                    WebAddress::parse(&origin.excerpt(&id)?.source.url).ok()
                },
                window,
                cx,
            ),
        }
        cx.notify();
    }

    fn excerpt_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if key == "tab" && let Some(detail) = &self.panels.excerpts.detail {
            detail.tab(event.keystroke.modifiers.shift, window, cx);
            cx.stop_propagation();
            return;
        }
        if key == "escape" {
            if self.panels.excerpts.detail.take().is_some() {
                self.panels.excerpts.focus.focus(window, cx);
            } else {
                self.focus_open(window, cx);
            }
        } else {
            if self.panels.excerpts.detail.is_some()
                || !self.panels.excerpts.focus.is_focused(window)
            {
                return;
            }
            let Some((page, entries)) = self.quotations(cx) else {
                return;
            };
            let Some(index) = entries
                .iter()
                .position(|entry| entry.id == self.panels.excerpts.selected)
            else {
                return;
            };
            let next = match key {
                "up" => index.saturating_sub(1),
                "down" => index.saturating_add(1).min(entries.len().saturating_sub(1)),
                "enter" => index,
                _ => return,
            };
            let Some(id) = entries.get(next).map(|entry| entry.id.clone()) else {
                return;
            };
            self.select_excerpt(page, &id, key == "enter", window, cx);
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn excerpt_rows(
        &mut self,
        range: std::ops::Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some((page, entries)) = self.quotations(cx) else {
            return Vec::new();
        };
        let focused = self.panels.excerpts.focus.is_focused(window);
        let theme = cx.theme();
        #[cfg(test)]
        {
            self.panels.excerpts.rows += range.len();
        }
        entries
            .get(range)
            .unwrap_or_default()
            .iter()
            .map(|entry| {
                let id = entry.id.clone();
                let selected = id == self.panels.excerpts.selected;
                let label = preview(&entry.text);
                let host = WebAddress::parse(&entry.source.url)
                    .map_or_else(|_| String::new(), |url| url.ascii_host().to_owned());
                let hover = theme.list_hover;
                v_flex()
                    .id(SharedString::from(id.clone()))
                    .debug_selector(|| format!("excerpt-{id}"))
                    .accessibility_id(id.clone())
                    .aria_label(format!("{label} {host}"))
                    .aria_selected(selected)
                    .w_full()
                    .p_2()
                    .border_1()
                    .border_color(transparent_black())
                    .rounded(theme.radius)
                    .cursor_pointer()
                    .when(selected, |row| row.bg(theme.list_active))
                    .when(selected && focused, |row| {
                        row.border_color(theme.list_active_border)
                    })
                    .when(!selected, |row| row.hover(|row| row.bg(hover)))
                    .child(div().truncate().child(label))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(host),
                    )
                    .on_click(cx.listener(move |ws, _, window, cx| {
                        ws.select_excerpt(page, &id, true, window, cx)
                    }))
                    .into_any_element()
            })
            .collect()
    }

    pub(in crate::workspace) fn sync_excerpts(&mut self, window: &mut Window, cx: &mut App) {
        let Some((page, entries)) = self.quotations(cx) else {
            self.panels.excerpts.page = None;
            self.panels.excerpts.selected.clear();
            self.panels.excerpts.detail = None;
            return;
        };
        let browser = &mut self.panels.excerpts;
        if browser.page != Some(page) {
            let same_editor = browser
                .page
                .is_some_and(|old| old.editor == page.editor && old.generation == page.generation);
            if !same_editor || !entries.iter().any(|entry| entry.id == browser.selected) {
                browser.selected = entries
                    .first()
                    .map_or_else(String::new, |entry| entry.id.clone());
                browser.scroll = UniformListScrollHandle::new();
            }
            browser.page = Some(page);
            if browser.detail.take().is_some() && browser.focus.contains_focused(window, cx) {
                browser.focus.focus(window, cx);
            }
        }
    }

    pub(in crate::workspace) fn excerpts_panel(
        &mut self,
        attachments: Option<AnyElement>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some((_, entries)) = self.quotations(cx) else {
            return div().into_any_element();
        };
        let browser = &mut self.panels.excerpts;
        let mut group = v_flex()
            .id("excerpts")
            .debug_selector(|| "excerpts".into())
            .track_focus(&browser.focus)
            .on_key_down(cx.listener(Self::excerpt_key))
            .flex_1()
            .min_h_0()
            .p_3()
            .gap_2()
            .child(div().font_semibold().child("Excerpts"));
        if let Some(detail) = &browser.detail {
            let key = detail.quote.entity_id();
            group = group.child(
                v_flex()
                    .id("excerpt-detail")
                    .capture_action(cx.listener(|ws, _: &IndentInline, window, cx| {
                        if let Some(detail) = &ws.panels.excerpts.detail {
                            detail.tab(false, window, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|ws, _: &OutdentInline, window, cx| {
                        if let Some(detail) = &ws.panels.excerpts.detail {
                            detail.tab(true, window, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .debug_selector(|| "excerpt-detail".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap_2()
                    .child(
                        Textarea::new(&detail.quote)
                            .readonly(true)
                            .aria_label("Excerpt"),
                    )
                    .child(
                        Textarea::new(&detail.address)
                            .readonly(true)
                            .aria_label("Saved web address"),
                    )
                    .when(!detail.attribution.is_empty(), |col| {
                        col.child(div().child(detail.attribution.clone()))
                    })
                    .children(detail.error.map(|message| div().text_color(cx.theme().danger).child(message)))
                    .children(ACTIONS.into_iter().zip(&detail.actions).map(|((id, label, action), focus)| {
                        div().debug_selector(move || id.into()).child(
                            Button::new(id).track_focus(focus).outline().w_full().label(label)
                                .on_click(cx.listener(move |ws, _, window, cx| {
                                    ws.excerpt_action(key, action, window, cx);
                                })),
                        )
                    })),
            );
        } else {
            let scroll = browser.scroll.clone();
            group = group.child(
                uniform_list(
                    "excerpt-list",
                    entries.len(),
                    cx.processor(Self::excerpt_rows),
                )
                .track_scroll(&scroll)
                .size_full()
                .flex_1()
                .min_h_0(),
            );
        }
        v_flex()
            .size_full()
            .child(group)
            .when_some(attachments, |panel, files| {
                panel.child(
                    div()
                        .h_full()
                        .max_h(window.viewport_size().height / 3.)
                        .child(files),
                )
            })
            .into_any_element()
    }
}

impl Detail {
    fn tab(&self, reverse: bool, window: &mut Window, cx: &mut App) {
        let mut order = [
            self.quote.read(cx).focus_handle(cx),
            self.address.read(cx).focus_handle(cx),
        ].into_iter().chain(self.actions.iter().cloned()).collect::<Vec<_>>();
        if reverse {
            order.reverse();
        }
        let mut cycle = order.iter().cycle();
        if cycle.by_ref().take(order.len()).any(|handle| handle.is_focused(window))
            && let Some(next) = cycle.next()
        {
            next.focus(window, cx);
        }
    }
}
