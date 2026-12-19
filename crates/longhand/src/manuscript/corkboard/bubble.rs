//! Seamless rounded section bubbles across virtualized corkboard list rows:
//! computes which ancestor bubbles enclose or close on each row, and paints
//! their continuous borders and backgrounds around section headings and cards.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{CardItem, Corkboard, PADDING, Row};

/// Inner padding inside a section bubble.
pub(super) const BUBBLE_PAD: f32 = 12.;
/// Vertical spacing below a closing section bubble.
pub(super) const BUBBLE_GAP: f32 = 12.;

/// How enclosing section bubbles wrap a virtualized [`Row`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct BubbleFrame {
    /// Number of open ancestor bubbles wrapping this row (`0` = top-level).
    pub(super) ancestors: u8,
    /// Bit `level` is set when ancestor `level` (`0` = outermost) is a
    /// card-holding tray rather than an outer structural group (Part/Act).
    pub(super) ancestor_trays: u8,
    /// For [`Row::SectionHeading`]: whether this heading's own bubble closes
    /// immediately on this row (folded, or empty with no child rows below it).
    pub(super) closes_self: bool,
    /// Number of innermost enclosing ancestor bubbles that close at the bottom
    /// of this row (`0..=ancestors`).
    pub(super) closes_ancestors: u8,
}

impl BubbleFrame {
    pub(super) fn is_tray_at(self, level: usize) -> bool {
        level < 8 && (self.ancestor_trays & (1u8 << level)) != 0
    }

    pub(super) fn closes_innermost(self) -> bool {
        self.closes_ancestors > 0
    }
}

/// Consistent `(fill, border)` colors for a section bubble.
pub(super) fn bubble_colors(is_tray: bool, marked: bool, selected: bool, cx: &App) -> (Hsla, Hsla) {
    let theme = cx.theme();
    let desk = crate::theme::page_colors(cx).desk;
    if marked {
        return (theme.drop_target, theme.primary);
    }
    let fill = if is_tray { desk.blend(theme.background.opacity(0.44)) } else { desk.blend(theme.background.opacity(0.20)) };
    let border = if selected {
        theme.primary.opacity(0.55)
    } else if is_tray {
        theme.border.opacity(0.75)
    } else {
        theme.border.opacity(0.55)
    };
    (fill, border)
}

/// Wrap `content` in its enclosing ancestor bubbles (innermost outward),
/// painting continuous side borders and closing bottom borders where needed.
pub(super) fn wrap_ancestors(mut content: AnyElement, frame: BubbleFrame, cx: &App) -> AnyElement {
    let ancestors = usize::from(frame.ancestors);
    if ancestors == 0 {
        return content;
    }
    let closes = usize::from(frame.closes_ancestors).min(ancestors);
    let first_closing = ancestors - closes;
    let radius = cx.theme().radius;

    for level in (0..ancestors).rev() {
        let is_closing = level >= first_closing;
        let parent_also_closing = level > 0 && (level - 1) >= first_closing;
        let (fill, stroke) = bubble_colors(frame.is_tray_at(level), false, false, cx);

        let mut slice = div()
            .w_full()
            .border_l_1()
            .border_r_1()
            .border_color(stroke)
            .bg(fill)
            .px(px(BUBBLE_PAD))
            .when(is_closing, |d| d.border_b_1().rounded_b(radius).pb(px(BUBBLE_PAD)))
            .child(content);

        if is_closing && !parent_also_closing {
            slice = div().w_full().pb(px(BUBBLE_GAP)).child(slice);
        }
        if level == 0 {
            slice = div().w_full().px(px(PADDING)).child(slice);
        }
        content = slice.into_any_element();
    }
    content
}

impl Corkboard {
    /// Whether section `sec_ix` directly holds cards at the current card level
    /// (as opposed to wrapping nested section bubbles).
    pub(super) fn section_is_tray(&self, sec_ix: usize) -> bool {
        let Some(sec) = self.manuscript.sections.get(sec_ix) else {
            return true;
        };
        match self.active_card_level() {
            None => sec.holds_scenes,
            Some(target) => sec.child_levels.iter().any(|c| &c.id == target),
        }
    }

    fn row_owner_depth(&self, row: Option<&Row>) -> Option<usize> {
        match row? {
            Row::Empty(sec_id, _) => self.manuscript.section(sec_id).map(|s| s.depth),
            Row::Cards(cards, _) => match cards.first()? {
                CardItem::Scene(ix) => self
                    .manuscript
                    .scenes
                    .get(*ix)
                    .and_then(|s| s.section.as_ref())
                    .and_then(|id| self.manuscript.section(id))
                    .map(|s| s.depth),
                CardItem::Section(ix) => self
                    .manuscript
                    .sections
                    .get(*ix)
                    .and_then(|s| s.parent.as_ref())
                    .and_then(|id| self.manuscript.section(id))
                    .map(|s| s.depth),
                CardItem::GhostAdd { section, .. } => self.manuscript.section(section).map(|s| s.depth),
            },
            Row::SectionHeading { .. } | Row::LaneHeading { .. } | Row::Unplaced(_) | Row::Gap(..) => None,
        }
    }

    /// Assign [`BubbleFrame`] to every row so virtualized list rows paint
    /// seamless rounded bubbles around each section and its cards.
    pub(super) fn assign_frames(&self, rows: &mut [Row]) {
        // Open section stack: `(section_depth, heading_row_ix, is_tray)`.
        let mut open: Vec<(usize, usize, bool)> = Vec::new();
        let tray_mask = |open: &[(usize, usize, bool)]| -> u8 {
            let mut mask = 0u8;
            for (level, &(_, _, is_tray)) in open.iter().enumerate().take(8) {
                if is_tray {
                    mask |= 1u8 << level;
                }
            }
            mask
        };
        let close_down_to =
            |rows: &mut [Row], open: &mut Vec<(usize, usize, bool)>, target_len: usize, prev_ix: Option<usize>| {
                let mut closed_ancestors = 0u8;
                while open.len() > target_len {
                    let Some((_, heading_ix, _)) = open.pop() else { break };
                    if prev_ix == Some(heading_ix) {
                        if let Some(Row::SectionHeading { frame, .. }) = rows.get_mut(heading_ix) {
                            frame.closes_self = true;
                        }
                    } else {
                        closed_ancestors = closed_ancestors.saturating_add(1);
                    }
                }
                if closed_ancestors > 0
                    && let Some(prev) = prev_ix
                    && let Some(frame) = rows.get_mut(prev).and_then(Row::frame_mut)
                {
                    frame.closes_ancestors = frame.closes_ancestors.saturating_add(closed_ancestors);
                }
            };

        for ix in 0..rows.len() {
            let prev = ix.checked_sub(1);
            match rows.get(ix) {
                Some(Row::SectionHeading { ix: sec_ix, folded, .. }) => {
                    let (sec_ix, folded) = (*sec_ix, *folded);
                    let depth = self.manuscript.sections.get(sec_ix).map_or(0, |s| s.depth);
                    let keep = open.iter().take_while(|(d, _, _)| *d < depth).count();
                    close_down_to(rows, &mut open, keep, prev);
                    let ancestors = u8::try_from(open.len()).unwrap_or(u8::MAX);
                    let ancestor_trays = tray_mask(&open);
                    if let Some(Row::SectionHeading { frame, .. }) = rows.get_mut(ix) {
                        *frame = BubbleFrame { ancestors, ancestor_trays, closes_self: folded, closes_ancestors: 0 };
                    }
                    if !folded {
                        open.push((depth, ix, self.section_is_tray(sec_ix)));
                    }
                }
                Some(Row::Cards(..) | Row::Empty(..)) => {
                    let owner_depth = self.row_owner_depth(rows.get(ix));
                    let keep = match owner_depth {
                        Some(d) => open.iter().take_while(|(od, _, _)| *od <= d).count(),
                        None => 0,
                    };
                    close_down_to(rows, &mut open, keep, prev);
                    let ancestors = u8::try_from(open.len()).unwrap_or(u8::MAX);
                    let ancestor_trays = tray_mask(&open);
                    if let Some(frame) = rows.get_mut(ix).and_then(Row::frame_mut) {
                        *frame = BubbleFrame { ancestors, ancestor_trays, closes_self: false, closes_ancestors: 0 };
                    }
                }
                Some(Row::Gap(..)) => {
                    let next_depth = match rows.get(ix + 1) {
                        Some(Row::SectionHeading { ix: sec_ix, .. }) => {
                            self.manuscript.sections.get(*sec_ix).map(|s| s.depth).and_then(|d| d.checked_sub(1))
                        }
                        other => self.row_owner_depth(other),
                    };
                    let keep = match next_depth {
                        Some(d) => open.iter().take_while(|(od, _, _)| *od <= d).count(),
                        None => 0,
                    };
                    close_down_to(rows, &mut open, keep, prev);
                    let ancestors = u8::try_from(open.len()).unwrap_or(u8::MAX);
                    let ancestor_trays = tray_mask(&open);
                    if let Some(frame) = rows.get_mut(ix).and_then(Row::frame_mut) {
                        *frame = BubbleFrame { ancestors, ancestor_trays, closes_self: false, closes_ancestors: 0 };
                    }
                }
                Some(Row::Unplaced(_) | Row::LaneHeading { .. }) | None => {
                    close_down_to(rows, &mut open, 0, prev);
                }
            }
        }
        close_down_to(rows, &mut open, 0, rows.len().checked_sub(1));
    }
}
