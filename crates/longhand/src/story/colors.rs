//! Colors and icons shared by the story views, so a thread, a knowledge
//! state or a finding looks the same everywhere. Color is never the only signal: every
//! knowledge state also has an icon (`docs/design/file-formats/knowledge.md`).

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, Hsla};
use longhand_core::finding::FindingKind;
use longhand_core::story::fact_groups::GroupKnowledgeStatus;
use longhand_core::story::records::{KnowledgeState, THREAD_COLORS};

/// A thread's color: its `color` key (`thread-1` … `thread-8`), or by its
/// index among the threads if it has none. From the theme's semantic
/// palette (`docs/design/ui/themes.md`).
pub fn thread_color(key: Option<&str>, index: usize, cx: &App) -> Hsla {
    let slot = key.and_then(|k| THREAD_COLORS.iter().position(|c| *c == k)).unwrap_or(index % THREAD_COLORS.len());
    crate::theme::semantic_color_at(slot, cx)
}

/// A knowledge state's color, from the semantic palette; unaware is muted.
pub fn state_color(state: KnowledgeState, cx: &App) -> Hsla {
    let slot = match state {
        KnowledgeState::Unaware => return cx.theme().muted_foreground,
        KnowledgeState::Suspects => "thread-7",
        KnowledgeState::Knows => "thread-3",
        KnowledgeState::BelievesFalse => "thread-2",
        KnowledgeState::Forgot => "thread-4",
    };
    crate::theme::semantic_color(slot, cx)
}

/// A knowledge state's icon, a character that reads in any font.
pub fn state_icon(state: KnowledgeState) -> &'static str {
    match state {
        KnowledgeState::Unaware => "○",
        KnowledgeState::Suspects => "?",
        KnowledgeState::Knows => "●",
        KnowledgeState::BelievesFalse => "✗",
        KnowledgeState::Forgot => "◐",
    }
}

/// A Fact Group knowledge rollup's color (Green / Yellow / Orange / Red / muted).
/// Always paired with [`GroupKnowledgeStatus::icon`] and label.
pub fn group_status_color(status: GroupKnowledgeStatus, cx: &App) -> Hsla {
    let slot = match status {
        GroupKnowledgeStatus::Unaware => return cx.theme().muted_foreground,
        GroupKnowledgeStatus::Full => "thread-3",
        GroupKnowledgeStatus::Incomplete => "thread-7",
        GroupKnowledgeStatus::Mixed => "thread-6",
        GroupKnowledgeStatus::Wrong => "thread-2",
        GroupKnowledgeStatus::Forgot => "thread-4",
    };
    crate::theme::semantic_color(slot, cx)
}

/// Findings' color wherever they are marked: orange, which no annotation,
/// diagnostic or link uses. Their kinds differ by icon ([`finding_icon`]).
pub fn finding_color(cx: &App) -> Hsla {
    crate::theme::semantic_color("thread-6", cx)
}

/// A finding kind's icon, in the Findings view, the gutter and the cards.
pub fn finding_icon(kind: FindingKind) -> IconName {
    match kind {
        FindingKind::Contradiction => IconName::GitCompareArrows,
        FindingKind::PlotHole => IconName::CircleDashed,
        FindingKind::LooseEnd => IconName::Unlink,
        FindingKind::Unexplained => IconName::CircleQuestionMark,
        FindingKind::Continuity => IconName::Shuffle,
        FindingKind::Other => IconName::Flag,
    }
}
