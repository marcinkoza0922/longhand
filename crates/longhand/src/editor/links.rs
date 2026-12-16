//! Automatic entity links in the scene editor
//! (`docs/design/editor/entity-links.md`).
//!
//! With [`Links`] set, every change finds the entity names in the text
//! again (a [`Linker`] pass is linear in the text) and underlines them:
//!
//! - a **linked** name gets a thin underline in a muted accent color;
//! - an **ambiguous** name (one that more than one entity uses) gets an
//!   underline in a muted warning color over a faint tint of the same, so the
//!   two differ by more than color.
//!
//! Resting the mouse on a name shows a card: the entity's name, type,
//! aliases and summary, or for an ambiguous name the candidates. Clicking
//! the card, or `GoToEntity` with the cursor on a name, emits
//! [`SceneEditorEvent::OpenEntity`].
//!
//! The text input only reports hovers over inline tokens, so the pointer is
//! mapped to a text offset with the input's own `hit_test`, and the card is
//! anchored to the name's `range_to_bounds`.

use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui_base::{Align, Placement, Positioner};
use gpui_kit::component::input::{InputHitArea, TextDecoration};
use gpui_kit::component::theme::Theme;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, ThemeStyled as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::mentions::{Ambiguous, AmbiguousMention, LinkOverride, Linker, Mention};

use super::{GoToEntity, Links, SceneEditor, SceneEditorEvent};

#[cfg(test)]
mod tests;

/// How long the mouse rests on a name before its card shows.
pub(super) const HOVER_DELAY: Duration = Duration::from_millis(300);
/// How long a card stays after the mouse leaves its name, so that the mouse
/// can move onto the card.
pub(super) const HIDE_DELAY: Duration = Duration::from_millis(150);
const CARD_WIDTH: f32 = 360.;

/// Finds entity names in text: the [`Linker`], or a stand-in in tests.
pub(super) trait Finder {
    fn find(&self, text: &str) -> Vec<Mention>;
    fn find_ambiguous(&self, text: &str) -> Vec<AmbiguousMention>;
    fn ambiguous(&self) -> &[Ambiguous];

    /// [`Self::find`] with `link` and `no-link` overrides applied (see
    /// [`Linker::find_with`]).
    fn find_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<Mention> {
        let covered = |r: &Range<usize>| overrides.iter().any(|o| o.range.start < r.end && r.start < o.range.end);
        let mut out: Vec<Mention> = self.find(text).into_iter().filter(|m| !covered(&m.range)).collect();
        out.extend(overrides.iter().filter_map(|o| Some(Mention { range: o.range.clone(), entity: o.target.clone()? })));
        out.sort_by_key(|m| (m.range.start, m.range.end));
        out
    }

    /// [`Self::find_ambiguous`] without the names an override covers.
    fn find_ambiguous_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<AmbiguousMention> {
        let covered = |r: &Range<usize>| overrides.iter().any(|o| o.range.start < r.end && r.start < o.range.end);
        self.find_ambiguous(text).into_iter().filter(|m| !covered(&m.range)).collect()
    }
}

impl Finder for Linker {
    fn find(&self, text: &str) -> Vec<Mention> {
        Linker::find(self, text)
    }

    fn find_ambiguous(&self, text: &str) -> Vec<AmbiguousMention> {
        Linker::find_ambiguous(self, text)
    }

    fn ambiguous(&self) -> &[Ambiguous] {
        Linker::ambiguous(self)
    }

    fn find_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<Mention> {
        Linker::find_with(self, text, overrides)
    }

    fn find_ambiguous_with(&self, text: &str, overrides: &[LinkOverride]) -> Vec<AmbiguousMention> {
        Linker::find_ambiguous_with(self, text, overrides)
    }
}

/// Something in the text that a hover card can show: a linked or ambiguous
/// name, an annotation (`super::annotations`), a finding's passage
/// (`super::findings`) or a diagnostic (`super::diagnostics`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    Entity { range: Range<usize>, id: Slug },
    /// `name` indexes [`Finder::ambiguous`].
    Ambiguous { range: Range<usize>, name: usize },
    /// A comment, suggestion or link override, by id.
    Annotation { range: Range<usize>, id: String },
    /// A finding's passage, by its place among the finding's
    /// (`super::findings`).
    Finding { range: Range<usize>, id: Slug, passage: usize },
    /// `index` indexes the editor's diagnostics.
    Diagnostic { range: Range<usize>, index: usize },
}

impl Target {
    pub(super) fn range(&self) -> &Range<usize> {
        match self {
            Self::Entity { range, .. }
            | Self::Ambiguous { range, .. }
            | Self::Annotation { range, .. }
            | Self::Finding { range, .. }
            | Self::Diagnostic { range, .. } => range,
        }
    }

    /// A name of one or more entries.
    pub(super) fn is_name(&self) -> bool {
        matches!(self, Self::Entity { .. } | Self::Ambiguous { .. })
    }
}

/// The links set on an editor and the names found in its text.
pub(super) struct LinkState {
    links: Links,
    finder: Rc<dyn Finder>,
    /// Linked names, sorted and non-overlapping, without `links.exclude`.
    mentions: Vec<Mention>,
    /// Ambiguous names, sorted and non-overlapping.
    ambiguous: Vec<AmbiguousMention>,
}

impl LinkState {
    /// Find the names in `text` again, with the annotations' `link` and
    /// `no-link` overrides (sorted by start).
    pub(super) fn refresh(&mut self, text: &str, overrides: &[LinkOverride]) {
        let exclude = self.links.exclude.as_ref();
        let found = self.finder.find_with(text, overrides);
        self.mentions = found.into_iter().filter(|m| Some(&m.entity) != exclude).collect();
        self.ambiguous = self.finder.find_ambiguous_with(text, overrides);
    }

    /// Underlines for the names, to add to the Markdown styles. Decorations
    /// merge property by property, so a name in italics stays italic.
    pub(super) fn decorations(&self, theme: &Theme) -> impl Iterator<Item = TextDecoration> + '_ {
        let linked = link_style(theme);
        let ambiguous = ambiguous_style(theme);
        let mentions = self.mentions.iter().map(move |m| TextDecoration::new(m.range.clone(), linked));
        mentions.chain(self.ambiguous.iter().map(move |m| TextDecoration::new(m.range.clone(), ambiguous)))
    }

    /// The linked name at `offset`, counting both edges. Where two names
    /// touch, the one starting there wins.
    fn mention_at(&self, offset: usize) -> Option<&Mention> {
        name_at(&self.mentions, |m| &m.range, offset)
    }

    fn ambiguous_at(&self, offset: usize) -> Option<&AmbiguousMention> {
        name_at(&self.ambiguous, |m| &m.range, offset)
    }

    /// The name at `offset`, linked or ambiguous.
    pub(super) fn target_at(&self, offset: usize) -> Option<Target> {
        let linked = self.mention_at(offset).map(|m| Target::Entity { range: m.range.clone(), id: m.entity.clone() });
        let ambiguous = || self.ambiguous_at(offset).map(|m| Target::Ambiguous { range: m.range.clone(), name: m.name });
        linked.or_else(ambiguous)
    }
}

/// The item of a sorted, non-overlapping list whose range holds `offset`,
/// counting both edges; where two touch, the one starting at `offset`.
fn name_at<T>(items: &[T], range: impl Fn(&T) -> &Range<usize>, offset: usize) -> Option<&T> {
    let from = items.partition_point(|m| range(m).end < offset);
    items.get(from..)?.iter().take(2).rev().find(|m| range(m).start <= offset && offset <= range(m).end)
}

fn link_style(theme: &Theme) -> HighlightStyle {
    HighlightStyle {
        underline: Some(UnderlineStyle { thickness: px(1.), color: Some(theme.blue.opacity(0.6)), wavy: false }),
        ..Default::default()
    }
}

fn ambiguous_style(theme: &Theme) -> HighlightStyle {
    HighlightStyle {
        underline: Some(UnderlineStyle { thickness: px(1.), color: Some(theme.warning.opacity(0.7)), wavy: false }),
        background_color: Some(theme.warning.opacity(0.08)),
        ..Default::default()
    }
}

/// The hover card: what is under the mouse, and what the card shows.
#[derive(Default)]
pub(super) struct Hover {
    /// The name under the mouse pointer.
    pointer: Option<Target>,
    /// The name whose card is shown.
    card: Option<Target>,
    /// Whether the pointer is over the card.
    over_card: bool,
    task: Option<Task<()>>,
}

impl SceneEditor {
    /// Link entity names from now on; `None` turns links off.
    pub fn set_links(&mut self, links: Option<Links>, cx: &mut Context<Self>) {
        let links = links.map(|links| {
            let finder: Rc<dyn Finder> = links.linker.clone();
            (links, finder)
        });
        self.install_links(links, cx);
    }

    pub(super) fn install_links(&mut self, links: Option<(Links, Rc<dyn Finder>)>, cx: &mut Context<Self>) {
        self.links = links.map(|(links, finder)| {
            let mut state = LinkState { links, finder, mentions: Vec::new(), ambiguous: Vec::new() };
            state.refresh(&self.text, &self.link_overrides());
            state
        });
        self.hide_card(cx);
        self.restyle(cx);
    }

    /// The entity linked at a byte offset into the Markdown source, counting
    /// the edges of its name.
    pub fn mention_at(&self, offset: usize) -> Option<Slug> {
        self.links.as_ref()?.mention_at(offset).map(|m| m.entity.clone())
    }

    /// `GoToEntity`: open the entity named at the cursor (the start of the
    /// selection). On an ambiguous name, show its candidates instead.
    pub(super) fn on_go_to_entity(&mut self, _: &GoToEntity, _: &mut Window, cx: &mut Context<Self>) {
        let offset = self.state.read(cx).selected_range().start;
        if let Some(id) = self.mention_at(offset) {
            self.hide_card(cx);
            cx.emit(SceneEditorEvent::OpenEntity(id));
        } else if let Some(target) = self.links.as_ref().and_then(|l| l.target_at(offset)) {
            self.hover.task = None;
            self.hover.card = Some(target);
            cx.notify();
        }
    }

    /// Every entity's card, when links are set.
    pub(super) fn entity_cards(&self) -> Option<crate::codex::Cards> {
        self.links.as_ref().map(|l| l.links.cards.clone())
    }

    /// The entities that use an ambiguous name (by its index).
    pub(super) fn ambiguous_entities(&self, name: usize) -> Vec<Slug> {
        let ambiguous = self.links.as_ref().and_then(|l| l.finder.ambiguous().get(name).cloned());
        ambiguous.map(|a| a.entities).unwrap_or_default()
    }

    // ---- Hover card -------------------------------------------------------

    /// What the shown card is for, if one is shown.
    pub(super) fn shown_card(&self) -> Option<&Target> {
        self.hover.card.as_ref()
    }

    /// Show the card for `target` now, as `GoToEntity` does on an ambiguous name.
    pub(super) fn show_card(&mut self, target: Target, cx: &mut Context<Self>) {
        self.hover.task = None;
        self.hover.card = Some(target);
        cx.notify();
    }

    pub(super) fn hide_card(&mut self, cx: &mut Context<Self>) {
        self.hover.task = None;
        self.hover.pointer = None;
        self.hover.over_card = false;
        if self.hover.card.take().is_some() {
            cx.notify();
        }
    }

    /// What a card can show at `offset`, smallest first: a diagnostic (a
    /// word), a name, then an annotation (often a phrase or more), then a
    /// finding's passage (often a sentence).
    pub(super) fn target_at(&self, offset: usize) -> Option<Target> {
        self.diagnostic_target_at(offset)
            .or_else(|| self.links.as_ref().and_then(|l| l.target_at(offset)))
            .or_else(|| self.annotation_target_at(offset))
            .or_else(|| self.finding_target_at(offset))
    }

    /// What is under a window position, if the pointer is over its glyphs.
    fn target_at_point(&self, position: Point<Pixels>, cx: &App) -> Option<Target> {
        let state = self.state.read(cx);
        let InputHitArea::Text { offset, .. } = state.hit_test(position)?.area else {
            return None;
        };
        let target = self.target_at(offset)?;
        // The hit is the nearest caret position, also past the end of a line
        // or beside a name: check that the pointer is on one of the
        // characters on either side of it.
        let range = target.range();
        // An empty target (a revision mark where text was
        // deleted) is hovered a few pixels either side of its caret.
        if range.is_empty() {
            let caret = state.range_to_bounds(range)?;
            return caret.dilate(px(4.)).contains(&position).then_some(target);
        }
        let before = prev_boundary(&self.text, offset).max(range.start)..offset;
        let after = offset..next_boundary(&self.text, offset).min(range.end);
        [before, after]
            .into_iter()
            .filter(|r| !r.is_empty())
            .any(|r| state.range_to_bounds(&r).is_some_and(|b| b.contains(&position)))
            .then_some(target)
    }

    pub(super) fn on_pointer_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.pressed_button.is_some() {
            return;
        }
        let target = self.target_at_point(event.position, cx);
        self.pointer_moved(target, cx);
    }

    /// The pointer left the text, for somewhere else or for the card.
    pub(super) fn on_text_hover(&mut self, hovered: &bool, _: &mut Window, cx: &mut Context<Self>) {
        if !*hovered {
            self.pointer_moved(None, cx);
        }
    }

    fn on_card_hover(&mut self, hovered: &bool, _: &mut Window, cx: &mut Context<Self>) {
        self.hover.over_card = *hovered;
        if *hovered {
            self.hover.pointer = None;
            self.hover.task = None;
        } else {
            self.schedule_card(HIDE_DELAY, cx);
        }
    }

    fn pointer_moved(&mut self, target: Option<Target>, cx: &mut Context<Self>) {
        if target == self.hover.pointer {
            return;
        }
        self.hover.pointer = target;
        if self.hover.pointer.is_some() && self.hover.pointer == self.hover.card {
            self.hover.task = None; // Back on the name whose card is shown.
            return;
        }
        let delay = if self.hover.pointer.is_some() { HOVER_DELAY } else { HIDE_DELAY };
        self.schedule_card(delay, cx);
    }

    /// After `delay`, show the card of the name under the pointer, or none.
    fn schedule_card(&mut self, delay: Duration, cx: &mut Context<Self>) {
        self.hover.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update(cx, |this, cx| {
                if this.hover.over_card || this.hover.pointer == this.hover.card {
                    return;
                }
                this.hover.card = this.hover.pointer.clone();
                cx.notify();
            }).ok();
        }));
    }

    fn open_from_card(&mut self, id: Slug, cx: &mut Context<Self>) {
        self.hide_card(cx);
        cx.emit(SceneEditorEvent::OpenEntity(id));
    }

    /// Where to anchor a name's card: the name, or its first character if
    /// the name wraps onto a second row.
    fn anchor_bounds(&self, range: &Range<usize>, cx: &App) -> Option<Bounds<Pixels>> {
        let state = self.state.read(cx);
        let first = state.range_to_bounds(&(range.start..next_boundary(&self.text, range.start).min(range.end)))?;
        let whole = state
            .range_to_bounds(range)
            .filter(|b| b.size.height <= first.size.height + px(0.5) && b.size.width >= first.size.width);
        Some(whole.unwrap_or(first))
    }

    /// The key that opens the entity under the cursor, as the writer types it.
    fn open_hint(&self, window: &Window, cx: &App) -> SharedString {
        let focus = self.state.read(cx).focus_handle(cx);
        match window.highest_precedence_binding_for_action_in(&GoToEntity, &focus) {
            Some(binding) => format!("Click, or {} at the cursor, to open", crate::picker::format_binding(&binding)).into(),
            None => "Click to open".into(),
        }
    }

    /// The hover card, positioned under its name, if one is shown.
    pub(super) fn render_card(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let target = self.hover.card.as_ref()?;
        let anchor = self.anchor_bounds(target.range(), cx)?;
        let card = match target {
            Target::Annotation { id, .. } => self.render_annotation_card(id, window, cx)?,
            Target::Finding { id, passage, .. } => self.render_finding_card(id, *passage, window, cx)?,
            Target::Diagnostic { index, .. } => self.render_diagnostic_card(*index, window, cx)?,
            Target::Entity { .. } | Target::Ambiguous { .. } => self.render_link_card(target, window, cx)?,
        };
        let positioned = Positioner::side(anchor)
            .placement(Placement::Bottom)
            .align(Align::Start)
            .offset(px(4.))
            .occlude()
            .child(card);
        Some(deferred(positioned).with_priority(1).into_any_element())
    }

    /// The card for a linked or ambiguous name.
    fn render_link_card(&self, target: &Target, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let links = self.links.as_ref()?;
        let card = self.card_frame("entity-card", cx);
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let card = match target {
            Target::Entity { id, range } => {
                let (name, type_name, aliases, summary) = match links.links.cards.get(id) {
                    Some(c) => (c.name.clone(), c.type_name.clone(), c.aliases.clone(), c.summary.clone()),
                    None => (id.to_string(), String::new(), Vec::new(), String::new()),
                };
                let id = id.clone();
                card.cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.open_from_card(id.clone(), cx)))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_baseline()
                            .child(div().font_semibold().child(name))
                            .child(div().text_xs().text_color(muted).child(type_name)),
                    )
                    .when(!aliases.is_empty(), |card| {
                        card.child(div().text_xs().text_color(muted).child(format!("Also {}", aliases.join(", "))))
                    })
                    .when(!summary.is_empty(), |card| card.child(div().pt_1().line_height(relative(1.4)).child(summary)))
                    .child(div().pt_1().text_xs().text_color(muted).child(self.open_hint(window, cx)))
                    .children(self.render_link_override_footer(range, window, cx))
            }
            Target::Ambiguous { name, .. } => {
                let ambiguous = links.finder.ambiguous().get(*name)?;
                let candidates = ambiguous.entities.iter().enumerate().map(|(ix, id)| {
                    let info = links.links.cards.get(id);
                    let name = info.map_or_else(|| id.to_string(), |c| c.name.clone());
                    let type_name = info.map(|c| c.type_name.clone()).unwrap_or_default();
                    let id = id.clone();
                    h_flex()
                        .id(("entity-candidate", ix))
                        .debug_selector(move || format!("entity-candidate-{ix}"))
                        .gap_2()
                        .items_baseline()
                        .px_2()
                        .py_0p5()
                        .rounded(theme.radius)
                        .cursor_pointer()
                        .hover(|s| s.bg(theme.accent))
                        .on_click(cx.listener(move |this, _, _, cx| this.open_from_card(id.clone(), cx)))
                        .child(div().font_medium().child(name))
                        .child(div().text_xs().text_color(muted).child(type_name))
                });
                card.child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("“{}” is not linked: more than one entry uses it.", ambiguous.name)),
                )
                .children(candidates)
            }
            Target::Annotation { .. } | Target::Finding { .. } | Target::Diagnostic { .. } => return None,
        };
        Some(card.into_any_element())
    }

    /// The common frame of every hover card: hovering it keeps it open.
    pub(super) fn card_frame(&self, id: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        v_flex()
            .id(id)
            .debug_selector(move || id.into())
            .w(px(CARD_WIDTH))
            .max_w(px(CARD_WIDTH))
            .p_3()
            .gap_1()
            .popover_style(cx)
            .font_family(theme.font_family.clone())
            .text_sm()
            .on_hover(cx.listener(Self::on_card_hover))
    }
}

fn prev_boundary(text: &str, offset: usize) -> usize {
    text.get(..offset).and_then(|t| t.char_indices().next_back()).map_or(0, |(i, _)| i)
}

fn next_boundary(text: &str, offset: usize) -> usize {
    text.get(offset..).and_then(|t| t.chars().next()).map_or(text.len(), |c| offset + c.len_utf8())
}
