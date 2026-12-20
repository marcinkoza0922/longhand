//! Pick spellings, then select whole books, scenes or individual passages.
//! Render only visible rows, even for a protagonist in a long series.

use std::collections::BTreeMap;
use std::ops::Range;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::mentions::rename::{Book, Review};
use longhand_core::{Project, Slug};

use super::Workspace;
use crate::picker::{Picker, PickerItem};

enum Row {
    Mapping(usize),
    Group { title: String, range: Range<usize>, count: usize, book: bool },
    Hit(usize),
}

pub(super) struct Preview {
    workspace: WeakEntity<Workspace>,
    pub(super) focus: FocusHandle,
    review: Review,
    active: Book,
    books: Vec<(Book, String)>,
    scenes: Vec<String>,
    mapping: BTreeMap<usize, usize>,
    choices: BTreeMap<usize, usize>,
    rows: Vec<Row>,
    total: usize,
    current: usize,
    scroll: UniformListScrollHandle,
    error: Option<String>,
}

impl Preview {
    pub(super) fn new(
        workspace: WeakEntity<Workspace>,
        project: &Project,
        review: Review,
        active: Option<&Slug>,
        cx: &Context<Self>,
    ) -> Self {
        let mut books: Vec<_> =
            project.manuscripts().map(|b| (Book::Manuscript(b.id.clone()), b.title.clone())).collect();
        if project.levels().manuscript().is_none() {
            books.push((Book::Single, project.manifest.title.clone()));
        }
        books.push((Book::Unplaced, "Unplaced scenes".into()));
        let scenes = review
            .scenes
            .iter()
            .map(|s| project.scene(&s.id).map(crate::scene_title::label).unwrap_or_else(|| s.id.to_string()))
            .collect();
        let mut this = Self {
            workspace,
            focus: cx.focus_handle(),
            review,
            active: active.cloned().map_or(Book::Single, Book::Manuscript),
            books,
            scenes,
            mapping: BTreeMap::new(),
            choices: BTreeMap::new(),
            rows: Vec::new(),
            total: 0,
            current: 0,
            scroll: UniformListScrollHandle::new(),
            error: None,
        };
        if this.review.old.name() != this.review.new.name() {
            this.mapping.insert(0, 0);
        }
        this.rebuild(0);
        this
    }

    fn target(&self, i: usize) -> Option<usize> {
        let hit = self.review.hits.get(i)?;
        let target = *self.mapping.get(&hit.spelling)?;
        let to = self.review.new.spellings().get(target)?;
        (hit.replacement(to) != hit.context.matched).then_some(target)
    }

    /// Changing one alias leaves the selections for every other spelling alone.
    fn rebuild(&mut self, changed: usize) {
        let mut rows: Vec<_> = (0..self.review.old.spellings().len()).map(Row::Mapping).collect();
        self.total = 0;
        for (book, label) in &self.books {
            let mut group = Vec::new();
            let mut count = 0;
            let mut range: Option<Range<usize>> = None;
            for (scene, title) in self.review.scenes.iter().zip(&self.scenes).filter(|(s, _)| &s.book == book) {
                let mut hits = Vec::new();
                for i in scene.hits.clone() {
                    let Some(hit) = self.review.hits.get(i) else { continue };
                    if hit.spelling == changed {
                        self.choices.remove(&i);
                    }
                    let Some(target) = self.target(i) else { continue };
                    if hit.spelling == changed && book == &self.active {
                        self.choices.insert(i, target);
                    }
                    hits.push(Row::Hit(i));
                }
                if !hits.is_empty() {
                    range.get_or_insert_with(|| scene.hits.clone()).end = scene.hits.end;
                    count += hits.len();
                    group.push(Row::Group {
                        title: title.clone(),
                        range: scene.hits.clone(),
                        count: hits.len(),
                        book: false,
                    });
                    group.extend(hits);
                }
            }
            if let Some(range) = range {
                self.total += count;
                rows.push(Row::Group { title: label.clone(), range, count, book: true });
                rows.extend(group);
            }
        }
        self.rows = rows;
    }

    fn choose_mapping(&self, source: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.review.old.spellings().get(source) else { return };
        let mut items = vec![PickerItem::new("Leave unchanged")];
        items.extend(self.review.new.spellings().iter().map(|s| PickerItem::new(s.clone())));
        let this = cx.entity().downgrade();
        Picker::open(
            format!("Replace “{name}” with…"),
            items,
            move |i, _, cx| {
                // The review may have closed with its project.
                this.update(cx, |this, cx| {
                    if let Some(target) = i.checked_sub(1) {
                        this.mapping.insert(source, target);
                    } else {
                        this.mapping.remove(&source);
                    }
                    this.rebuild(source);
                    cx.notify();
                })
                .ok();
            },
            window,
            cx,
        );
    }

    fn toggle(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.current = row;
        let range = match self.rows.get(row) {
            Some(Row::Mapping(i)) => return self.choose_mapping(*i, window, cx),
            Some(Row::Group { range, .. }) => range.clone(),
            Some(Row::Hit(i)) => *i..*i + 1,
            None => return,
        };
        let select = range.clone().any(|i| self.target(i).is_some() && !self.choices.contains_key(&i));
        for i in range {
            if select {
                if let Some(target) = self.target(i) {
                    self.choices.insert(i, target);
                }
            } else {
                self.choices.remove(&i);
            }
        }
        cx.notify();
    }

    fn find(&self, window: &mut Window, cx: &mut Context<Self>) {
        let index = match self.rows.get(self.current) {
            Some(Row::Mapping(i)) => *i,
            Some(Row::Hit(i)) => self.review.hits.get(*i).map_or(0, |h| h.spelling),
            Some(Row::Group { .. }) | None => 0,
        };
        let Some(name) = self.review.old.spellings().get(index) else { return };
        window.close_dialog(cx);
        // Closing the project also closes the search panel.
        self.workspace.update(cx, |ws, cx| ws.find_old_name(name, window, cx)).ok();
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.choices.is_empty() || self.error.is_some() {
            return;
        }
        match self.workspace.update(cx, |ws, cx| ws.apply_mentions(&self.review, &self.choices, window, cx)) {
            Ok(Err(e)) => {
                self.error = Some(e);
                cx.notify();
            }
            Ok(Ok(())) | Err(_) => window.close_dialog(cx),
        }
    }

    fn refresh(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
        // The project can close while the review is open.
        self.workspace.update(cx, |ws, cx| ws.review_mentions(&self.review.id, window, cx)).ok();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        match key.key.as_str() {
            "up" => self.current = self.current.saturating_sub(1),
            "down" => self.current = (self.current + 1).min(self.rows.len().saturating_sub(1)),
            "home" => self.current = 0,
            "end" => self.current = self.rows.len().saturating_sub(1),
            "space" => self.toggle(self.current, window, cx),
            "enter" if key.modifiers.control => self.confirm(window, cx),
            "f" => self.find(window, cx),
            "r" if self.error.is_some() => self.refresh(window, cx),
            _ => return,
        }
        self.scroll.scroll_to_item(self.current, ScrollStrategy::Nearest);
        cx.stop_propagation();
        cx.notify();
    }

    fn row(&self, row: &Row, cx: &Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let check = |yes| if yes { "☑" } else { "☐" };
        let line = h_flex().gap_2().w_full().min_w_0().items_center();
        match row {
            Row::Mapping(i) => {
                let source = *i;
                let old = self.review.old.spellings().get(source).cloned().unwrap_or_default();
                let current = self.mapping.get(&source).copied();
                let new = current
                    .and_then(|j| self.review.new.spellings().get(j))
                    .map_or("Leave unchanged", String::as_str)
                    .to_owned();
                let spellings: Vec<String> = self.review.new.spellings().to_vec();
                let alias = if source == 0 { "Name" } else { "Alias" };
                let view = cx.entity().downgrade();
                line.child(div().w(px(52.)).text_xs().text_color(muted).child(alias))
                    .child(div().truncate().font_medium().child(format!("{old}  →")))
                    .child(
                        div()
                            .flex_none()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                Button::new(("rename-map", source))
                                    .outline()
                                    .xsmall()
                                    .dropdown_caret(true)
                                    .label(new)
                                    .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                                        let v = view.clone();
                                        menu = menu.item(
                                            PopupMenuItem::new("Leave unchanged")
                                                .checked(current.is_none())
                                                .on_click(move |_, _, cx| {
                                                    v.update(cx, |this, cx| {
                                                        this.mapping.remove(&source);
                                                        this.rebuild(source);
                                                        cx.notify();
                                                    })
                                                    .ok();
                                                }),
                                        );
                                        if !spellings.is_empty() {
                                            menu = menu.separator();
                                        }
                                        for (target, spelling) in spellings.iter().enumerate() {
                                            let v = view.clone();
                                            menu = menu.item(
                                                PopupMenuItem::new(spelling.clone())
                                                    .checked(current == Some(target))
                                                    .on_click(move |_, _, cx| {
                                                        v.update(cx, |this, cx| {
                                                            this.mapping.insert(source, target);
                                                            this.rebuild(source);
                                                            cx.notify();
                                                        })
                                                        .ok();
                                                    }),
                                            );
                                        }
                                        menu
                                    }),
                            ),
                    )
            }
            Row::Group { title, range, count, book } => {
                let selected = self.choices.range(range.clone()).count();
                let mark = if selected > 0 && selected < *count { "⊟" } else { check(selected == *count) };
                line.when(!book, |l| l.pl_4().text_xs())
                    .when(*book, |l| l.font_semibold())
                    .child(mark)
                    .child(div().flex_1().truncate().child(title.clone()))
                    .child(div().text_xs().text_color(muted).child(format!("{selected} / {count}")))
            }
            Row::Hit(i) => {
                let Some(hit) = self.review.hits.get(*i) else { return line };
                let snippet = &hit.context;
                let to = self
                    .target(*i)
                    .and_then(|j| self.review.new.spellings().get(j))
                    .map(|s| hit.replacement(s))
                    .unwrap_or_default();
                let context = format!("{}{}{}", snippet.before, snippet.matched, snippet.after);
                let start = snippet.before.len();
                let highlight = HighlightStyle {
                    font_weight: Some(FontWeight::BOLD),
                    background_color: Some(cx.theme().yellow.opacity(0.25)),
                    ..Default::default()
                };
                let text =
                    StyledText::new(context).with_highlights([(start..start + snippet.matched.len(), highlight)]);
                line.pl_8()
                    .child(check(self.choices.contains_key(i)))
                    .child(div().flex_1().min_w_0().truncate().child(text))
                    .child(div().flex_none().max_w(px(240.)).truncate().font_medium().child(format!("→ {to}")))
            }
        }
    }

    fn render_rows(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let accent = cx.theme().accent;
        range
            .filter_map(|i| {
                let row = self.rows.get(i)?;
                Some(
                    h_flex()
                        .id(("mention", i))
                        .w_full()
                        .min_w_0()
                        .h(px(31.))
                        .px_2()
                        .rounded_sm()
                        .cursor_pointer()
                        .debug_selector(move || format!("mention-{i}"))
                        .when(i == self.current, |r| r.bg(accent))
                        .hover(move |r| r.bg(accent))
                        .child(self.row(row, cx))
                        .on_click(cx.listener(move |this, _, window, cx| this.toggle(i, window, cx)))
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// A long first book can put the next book thousands of rows away.
    fn book_links(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let links = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| {
                let Row::Group { title, range, count, book: true } = row else { return None };
                let included = self.choices.range(range.clone()).count();
                Some(
                    Button::new(("jump-book", i))
                        .xsmall()
                        .outline()
                        .label(format!("{title}  {included} / {count}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.current = i;
                            this.scroll.scroll_to_item(i, ScrollStrategy::Top);
                            cx.notify();
                        })),
                )
            })
            .collect::<Vec<_>>();
        (links.len() > 1).then(|| h_flex().gap_2().children(links).overflow_x_scrollbar().id("mention-books"))
    }
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = uniform_list("mentions", self.rows.len(), cx.processor(Self::render_rows))
            .track_scroll(&self.scroll)
            .size_full();
        let count = self.choices.len();
        let total = self.total;
        let muted = cx.theme().muted_foreground;
        let summary = if total == 0 {
            "No linked changes. Choose a replacement for an old spelling or check Find in Project.".to_owned()
        } else {
            format!("{count} of {total} selected · Choose a spelling, book, scene or mention below.")
        };
        v_flex()
            .gap_2()
            .text_sm()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .debug_selector(|| "mention-preview".into())
            .child(summary)
            .children(self.book_links(cx))
            .child(
                div()
                    .relative()
                    .h((window.viewport_size().height * 0.46).min(px(460.)))
                    .child(list)
                    .vertical_scrollbar(&self.scroll),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("↑ ↓ Move · Space to choose · F to find · Ctrl+Enter to apply in one checkpoint"),
            )
            .when_some(self.error.clone(), |body, error| {
                body.child(
                    h_flex()
                        .gap_2()
                        .debug_selector(|| "mentions-stale".into())
                        .child(div().flex_1().text_color(cx.theme().warning).child(error))
                        .child(
                            Button::new("review-again")
                                .small()
                                .outline()
                                .label("Review again (R)")
                                .on_click(cx.listener(|this, _, window, cx| this.refresh(window, cx))),
                        ),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("find-old")
                            .ghost()
                            .label("Find in Project")
                            .on_click(cx.listener(|this, _, window, cx| this.find(window, cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("cancel-rename")
                            .ghost()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("apply-rename")
                            .primary()
                            .label(format!("Apply selected ({count})"))
                            .disabled(count == 0 || self.error.is_some())
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                    ),
            )
    }
}
