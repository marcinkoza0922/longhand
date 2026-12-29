//! Automatic and manual entity links in the scene editor
//! (`docs/design/editor/entity-links.md`).
//!
//! With [`Links`] set, every change finds the entity names in the text
//! again (a [`Linker`] pass is linear in the text), consolidates adjacent
//! links that point to the same Codex entry (such as `first_name` +
//! `last_name`), and underlines them:
//!
//! - a **linked** span gets a thin underline in a muted accent color;
//! - an **ambiguous** name (one that more than one entity uses) gets an
//!   underline in a muted warning color over a faint tint of the same, so the
//!   two differ by more than color.
//!
//! Resting the mouse on a linked span shows a consolidated summary card: the
//! entity's name, type, aliases, summary, any linked field value (with drift
//! notification if a manual field link no longer matches the Codex), or for
//! an ambiguous name the candidates.

use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui_base::{Align, Placement, Positioner};
use gpui_kit::component::input::{InputHitArea, TextDecoration};
use gpui_kit::component::theme::Theme;
use gpui_kit::component::{ActiveTheme as _, ThemeStyled as _, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::mentions::{Ambiguous, AmbiguousMention, LinkOverride, Mention, consolidated_groups};

use super::{GoToEntity, Links, SceneEditor};

mod card;
mod finder;
mod opening;
#[cfg(test)]
mod tests;

pub(super) use finder::Finder;

/// How long the mouse rests on a name before its card shows.
pub(super) const HOVER_DELAY: Duration = Duration::from_millis(300);
/// How long a card stays after the mouse leaves its name, so that the mouse
/// can move onto the card.
pub(super) const HIDE_DELAY: Duration = Duration::from_millis(150);
pub(super) const CARD_WIDTH: f32 = 360.;

/// Something in the text that a hover card can show: a linked (possibly
/// consolidated) or ambiguous name, an annotation (`super::annotations`), a
/// finding's passage (`super::findings`) or a diagnostic (`super::diagnostics`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    Entity { range: Range<usize>, id: Slug, mentions: Vec<Mention> },
    /// `name` indexes [`Finder::ambiguous`].
    Ambiguous { range: Range<usize>, name: usize },
    /// A comment, suggestion or link override, by id.
    Annotation { range: Range<usize>, id: String },
    /// A finding's passage, by its place among the finding's
    /// (`super::findings`).
    Issue { range: Range<usize>, id: Slug, passage: usize },
    /// `index` indexes the editor's diagnostics.
    Diagnostic { range: Range<usize>, index: usize },
}

impl Target {
    pub(super) fn range(&self) -> &Range<usize> {
        match self {
            Self::Entity { range, .. }
            | Self::Ambiguous { range, .. }
            | Self::Annotation { range, .. }
            | Self::Issue { range, .. }
            | Self::Diagnostic { range, .. } => range,
        }
    }

    /// A name of one or more entries.
    pub(super) fn is_name(&self) -> bool {
        matches!(self, Self::Entity { .. } | Self::Ambiguous { .. })
    }
}

/// One consolidated range of adjacent mentions pointing to the same entity.
#[derive(Debug, Clone)]
struct ConsolidatedGroup {
    range: Range<usize>,
    entity: Slug,
    mentions: Range<usize>,
}

/// The links set on an editor and the names found in its text.
pub(super) struct LinkState {
    pub(super) links: Links,
    pub(super) finder: Rc<dyn Finder>,
    /// Linked mentions, sorted and non-overlapping, without `links.exclude`.
    mentions: Vec<Mention>,
    /// Adjacent same-entity mentions merged into consolidated ranges.
    groups: Vec<ConsolidatedGroup>,
    /// Ambiguous names, sorted and non-overlapping.
    ambiguous: Vec<AmbiguousMention>,
}

impl LinkState {
    /// Find the names in `text` again, with the annotations' `link` and
    /// `no-link` overrides (sorted by start).
    pub(super) fn refresh(&mut self, text: &str, overrides: &[LinkOverride]) {
        let exclude = self.links.exclude.as_ref();
        let (found, ambiguous) = self.finder.find_all_with(text, overrides);
        self.mentions = found.into_iter().filter(|m| Some(&m.entity) != exclude).collect();
        self.groups = consolidated_groups(&self.mentions, text)
            .into_iter()
            .filter_map(|group| {
                let first = self.mentions.get(group.start)?;
                let last = self.mentions.get(group.end.saturating_sub(1))?;
                Some(ConsolidatedGroup {
                    range: first.range.start..last.range.end,
                    entity: first.entity.clone(),
                    mentions: group,
                })
            })
            .collect();
        self.ambiguous = ambiguous;
    }

    /// Underlines for the consolidated spans, to add to the Markdown styles.
    /// Decorations merge property by property, so a name in italics stays italic.
    pub(super) fn decorations(&self, theme: &Theme) -> impl Iterator<Item = TextDecoration> + '_ {
        let linked = link_style(theme);
        let ambiguous = ambiguous_style(theme);
        let mentions = self.groups.iter().map(move |g| TextDecoration::new(g.range.clone(), linked));
        mentions.chain(self.ambiguous.iter().map(move |m| TextDecoration::new(m.range.clone(), ambiguous)))
    }

    /// The consolidated group at `offset`, counting both edges. Where two
    /// touch, the one starting there wins.
    fn group_at(&self, offset: usize) -> Option<&ConsolidatedGroup> {
        name_at(&self.groups, |g| &g.range, offset)
    }

    fn ambiguous_at(&self, offset: usize) -> Option<&AmbiguousMention> {
        name_at(&self.ambiguous, |m| &m.range, offset)
    }

    /// The consolidated entity link or ambiguous name at `offset`.
    pub(super) fn target_at(&self, offset: usize) -> Option<Target> {
        let linked = self.group_at(offset).map(|g| Target::Entity {
            range: g.range.clone(),
            id: g.entity.clone(),
            mentions: self.mentions.get(g.mentions.clone()).unwrap_or_default().to_vec(),
        });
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

pub(super) fn link_style(theme: &Theme) -> HighlightStyle {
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
    /// Pointer is over a linked/ambiguous name while Ctrl/Cmd is held.
    ctrl_link: bool,
    task: Option<Task<()>>,
}

impl SceneEditor {
    /// Link entity names from now on; `None` turns links off.
    pub fn set_links(&mut self, links: Option<Links>, cx: &mut Context<Self>) {
        if let (Some(current), Some(next)) = (&self.links, &links)
            && Rc::ptr_eq(&current.links.linker, &next.linker)
            && current.links.cards.ptr_eq(&next.cards)
            && current.links.exclude == next.exclude
        {
            return;
        }
        if self.links.is_none() && links.is_none() {
            return;
        }
        let links = links.map(|links| {
            let finder: Rc<dyn Finder> = links.linker.clone();
            (links, finder)
        });
        self.install_links(links, cx);
    }

    /// Ambiguous names already found in the editor's current text, if links are active.
    pub fn ambiguous_mentions(&self) -> Option<(&[Ambiguous], &[AmbiguousMention])> {
        let links = self.links.as_ref()?;
        Some((links.finder.ambiguous(), &links.ambiguous))
    }

    pub(super) fn install_links(&mut self, links: Option<(Links, Rc<dyn Finder>)>, cx: &mut Context<Self>) {
        self.links = links.map(|(links, finder)| {
            let mut state =
                LinkState { links, finder, mentions: Vec::new(), groups: Vec::new(), ambiguous: Vec::new() };
            if !self.defer_sync {
                state.refresh(&self.text, &self.link_overrides());
            }
            state
        });
        if self.defer_sync {
            return;
        }
        self.hide_card(cx);
        self.restyle(cx);
    }

    /// The entity linked at a byte offset into the Markdown source, counting
    /// the edges of its consolidated span.
    pub fn mention_at(&self, offset: usize) -> Option<Slug> {
        self.links.as_ref()?.group_at(offset).map(|g| g.entity.clone())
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
        self.show_diagnostics().then(|| self.diagnostic_target_at(offset)).flatten()
            .or_else(|| self.links.as_ref().filter(|_| self.visibility.links()).and_then(|l| l.target_at(offset)))
            .or_else(|| self.annotation_target_at(offset))
            .or_else(|| self.finding_target_at(offset))
    }

    /// What is under a window position, if the pointer is over its glyphs.
    pub(super) fn target_at_point(&self, position: Point<Pixels>, cx: &App) -> Option<Target> {
        let state = self.state.read(cx);
        let InputHitArea::Text { offset, .. } = state.hit_test(position)?.area else {
            return None;
        };
        let target = self.target_at(offset)?;
        let range = target.range();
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
        if self.highlighting(cx) || event.pressed_button.is_some() || self.marks.over_gutter() {
            return;
        }
        let web = self.web_hit(event.position, cx).is_some();
        let target = if web { None } else { self.target_at_point(event.position, cx) };
        let ctrl_link = event.modifiers.secondary(cx) && (web || target.as_ref().is_some_and(Target::is_name));
        if self.hover.ctrl_link != ctrl_link {
            self.hover.ctrl_link = ctrl_link;
            cx.notify();
        }
        self.pointer_moved(target, cx);
    }

    /// Update pointer cursor if Ctrl/Cmd is pressed or released while hovering a linked name.
    pub(super) fn on_link_modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ctrl_link = event.modifiers.secondary(cx) && (self.hover.pointer.as_ref().is_some_and(Target::is_name)
            || self.web_hit(window.mouse_position(), cx).is_some());
        if self.hover.ctrl_link != ctrl_link {
            self.hover.ctrl_link = ctrl_link;
            cx.notify();
        }
    }

    /// Whether the pointer is hovering a Codex link while Ctrl/Cmd is held.
    pub(super) fn ctrl_link_hover(&self) -> bool {
        self.hover.ctrl_link
    }

    /// The pointer left the text, for somewhere else or for the card.
    pub(super) fn on_text_hover(&mut self, hovered: &bool, _: &mut Window, cx: &mut Context<Self>) {
        if !*hovered {
            if std::mem::take(&mut self.hover.ctrl_link) {
                cx.notify();
            }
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

    pub(super) fn pointer_moved(&mut self, target: Option<Target>, cx: &mut Context<Self>) {
        if target == self.hover.pointer {
            return;
        }
        self.hover.pointer = target;
        if self.hover.pointer.is_some() && self.hover.pointer == self.hover.card {
            self.hover.task = None;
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

    /// Where to anchor a name's card: the span, or its first character if it
    /// wraps onto a second row.
    fn anchor_bounds(&self, range: &Range<usize>, cx: &App) -> Option<Bounds<Pixels>> {
        let state = self.state.read(cx);
        let first = state.range_to_bounds(&(range.start..next_boundary(&self.text, range.start).min(range.end)))?;
        let whole = state
            .range_to_bounds(range)
            .filter(|b| b.size.height <= first.size.height + px(0.5) && b.size.width >= first.size.width);
        Some(whole.unwrap_or(first))
    }

    /// The key that opens the entity under the cursor, as the writer types it.
    pub(super) fn open_hint(&self, window: &Window, cx: &App) -> SharedString {
        let focus = self.state.read(cx).focus_handle(cx);
        let mod_click = if cfg!(target_os = "macos") { "⌘+click" } else { "Ctrl+click" };
        match window.highest_precedence_binding_for_action_in(&GoToEntity, &focus) {
            Some(binding) => format!(
                "Click, {mod_click} in prose, or {} at the cursor to open",
                crate::picker::format_binding(&binding)
            )
            .into(),
            None => format!("Click, or {mod_click} in prose, to open").into(),
        }
    }

    /// The hover card, positioned under its name, if one is shown.
    pub(super) fn render_card(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let target = self.hover.card.as_ref()?;
        let anchor = self.anchor_bounds(target.range(), cx)?;
        let card = match target {
            Target::Annotation { id, .. } => self.render_annotation_card(id, window, cx)?,
            Target::Issue { id, passage, .. } => self.render_finding_card(id, *passage, window, cx)?,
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

pub(super) fn prev_boundary(text: &str, offset: usize) -> usize {
    text.get(..offset).and_then(|t| t.char_indices().next_back()).map_or(0, |(i, _)| i)
}

pub(super) fn next_boundary(text: &str, offset: usize) -> usize {
    text.get(offset..).and_then(|t| t.chars().next()).map_or(text.len(), |c| offset + c.len_utf8())
}
