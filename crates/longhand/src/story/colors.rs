//! Colors and icons shared by the story views, so a thread or a knowledge
//! state looks the same everywhere. Color is never the only signal: every
//! knowledge state also has an icon (`docs/design.md` §3, "Knowledge").

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, Hsla};
use longhand_core::story::records::{KnowledgeState, THREAD_COLORS};

/// A thread's color: its `color` key (`thread-1` … `thread-8`), or by its
/// index among the threads if it has none.
pub fn thread_color(key: Option<&str>, index: usize, cx: &App) -> Hsla {
    let theme = cx.theme();
    let palette = [
        theme.blue,
        theme.magenta,
        theme.green,
        theme.yellow,
        theme.cyan,
        theme.red,
        theme.chart_3,
        theme.chart_5,
    ];
    let slot = key.and_then(|k| THREAD_COLORS.iter().position(|c| *c == k)).unwrap_or(index % palette.len());
    palette[slot]
}

/// A knowledge state's color.
pub fn state_color(state: KnowledgeState, cx: &App) -> Hsla {
    let theme = cx.theme();
    match state {
        KnowledgeState::Unaware => theme.muted_foreground,
        KnowledgeState::Suspects => theme.yellow,
        KnowledgeState::Knows => theme.green,
        KnowledgeState::BelievesFalse => theme.red,
        KnowledgeState::Forgot => theme.magenta,
    }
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
