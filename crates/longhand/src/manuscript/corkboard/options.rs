//! Corkboard display options: card size, color-coding stripe, grouping mode,
//! grid vs. column layout, opening-prose fallback, and status badge colors.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use longhand_core::scene::SceneStatus;

use super::{BoardChoice, Corkboard};
use crate::manuscript::dropdown::{Dropdown, Host as _, Kind, Row};
use crate::manuscript::model::SceneRow;
use crate::story::StoryEvent;
use crate::story::colors::thread_color;

/// Three card densities; `Compact` corresponds to the legacy `compact = true` UI state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum CardSize {
    Compact,
    #[default]
    Medium,
    Large,
}

impl CardSize {
    pub(super) fn from_state(state: &toml::Table) -> Self {
        match state.get("size").and_then(toml::Value::as_str) {
            Some("compact") => Self::Compact,
            Some("large") => Self::Large,
            Some("medium") => Self::Medium,
            _ if state.get("compact").and_then(toml::Value::as_bool).unwrap_or(false) => Self::Compact,
            _ => Self::Medium,
        }
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }

    pub(super) fn min_width(self) -> f32 {
        match self {
            Self::Compact => 185.,
            Self::Medium => 232.,
            Self::Large => 300.,
        }
    }

    pub(super) fn is_compact(self) -> bool {
        self == Self::Compact
    }

    pub(super) fn larger(self) -> Self {
        match self {
            Self::Compact => Self::Medium,
            Self::Medium | Self::Large => Self::Large,
        }
    }

    pub(super) fn smaller(self) -> Self {
        match self {
            Self::Compact | Self::Medium => Self::Compact,
            Self::Large => Self::Medium,
        }
    }
}

/// Optional 3 px left edge stripe painted on each scene card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ColorBy {
    #[default]
    None,
    Status,
    Pov,
    Thread,
}

impl ColorBy {
    pub(super) const ALL: [Self; 4] = [Self::None, Self::Status, Self::Pov, Self::Thread];

    pub(super) fn from_state(state: &toml::Table) -> Self {
        match state.get("color_by").and_then(toml::Value::as_str) {
            Some("status") => Self::Status,
            Some("pov") => Self::Pov,
            Some("thread") => Self::Thread,
            _ => Self::None,
        }
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Status => "status",
            Self::Pov => "pov",
            Self::Thread => "thread",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Status => "Status",
            Self::Pov => "POV",
            Self::Thread => "Thread",
        }
    }

    pub(super) fn next(self) -> Self {
        match self {
            Self::None => Self::Status,
            Self::Status => Self::Pov,
            Self::Pov => Self::Thread,
            Self::Thread => Self::None,
        }
    }
}

/// How scenes are grouped on the board (view-only; never changes the manuscript).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum GroupBy {
    #[default]
    Structure,
    Status,
    Pov,
    Thread,
}

impl GroupBy {
    pub(super) const ALL: [Self; 4] = [Self::Structure, Self::Status, Self::Pov, Self::Thread];

    pub(super) fn from_state(state: &toml::Table) -> Self {
        match state.get("group_by").and_then(toml::Value::as_str) {
            Some("status") => Self::Status,
            Some("pov") => Self::Pov,
            Some("thread") => Self::Thread,
            _ => Self::Structure,
        }
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Structure => "structure",
            Self::Status => "status",
            Self::Pov => "pov",
            Self::Thread => "thread",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Structure => "Structure",
            Self::Status => "Status",
            Self::Pov => "POV",
            Self::Thread => "Thread",
        }
    }
}

/// Horizontal card rows (default) vs. vertical swimlane columns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum LayoutMode {
    #[default]
    Grid,
    Columns,
}

impl LayoutMode {
    pub(super) fn from_state(state: &toml::Table) -> Self {
        match state.get("layout").and_then(toml::Value::as_str) {
            Some("columns") => Self::Columns,
            _ => Self::Grid,
        }
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Columns => "columns",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Grid => "Rows",
            Self::Columns => "Columns",
        }
    }
}

/// Semantic color for a scene status badge or edge stripe.
pub(super) fn status_color(status: SceneStatus, cx: &App) -> Hsla {
    match status {
        SceneStatus::Idea => cx.theme().muted_foreground,
        SceneStatus::Outline => crate::theme::semantic_color("thread-7", cx),
        SceneStatus::Draft => crate::theme::semantic_color("thread-1", cx),
        SceneStatus::Revised => crate::theme::semantic_color("thread-4", cx),
        SceneStatus::Final => crate::theme::semantic_color("thread-3", cx),
    }
}

/// Optional accent color for a card's left edge stripe under the active `ColorBy`.
pub(super) fn card_stripe(scene: &SceneRow, mode: ColorBy, cx: &App) -> Option<Hsla> {
    match mode {
        ColorBy::None => None,
        ColorBy::Status => Some(status_color(scene.meta.status, cx)),
        ColorBy::Pov => scene.pov_index.map(|ix| crate::theme::semantic_color_at(ix, cx)),
        ColorBy::Thread => scene.threads.first().map(|t| thread_color(t.color.as_deref(), t.index, cx)),
    }
}

#[derive(Clone)]
pub(super) enum OptionAction {
    Contents,
    Level(Option<longhand_core::Slug>),
    Size(CardSize),
    Color(ColorBy),
    Group(GroupBy),
    Layout(LayoutMode),
    ToggleOpening,
    ToggleNumbers,
    ToggleMetadata,
    ToggleLegend,
    CardDetails,
}

impl Corkboard {
    /// The consolidated "Display" dropdown: card size, color coding, grouping,
    /// rows vs. columns, opening-prose fallback, scene numbers, thread legend,
    /// and card details.
    pub(super) fn options_menu(&self, menu: &Dropdown, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        if self.structured_rows() {
            let mut row = Row::new("Show Contents", OptionAction::Contents).checked(self.showing_contents());
            row.detail = "Cards".into();
            rows.push(row);
            let active_level = self.active_card_level().cloned();
            for entry in &self.manuscript.board_levels {
                let mut row = Row::new(format!("Show {}", entry.plural), OptionAction::Level(entry.level.clone()))
                    .checked(!self.showing_contents() && active_level == entry.level);
                row.detail = "Cards".into();
                rows.push(row);
            }
        }
        let had_levels = !rows.is_empty();
        for (ix, size) in [CardSize::Compact, CardSize::Medium, CardSize::Large].into_iter().enumerate() {
            let mut row = Row::new(format!("{} cards", size.label()), OptionAction::Size(size)).checked(self.size == size);
            row.detail = "Size".into();
            row.separator = had_levels && ix == 0;
            rows.push(row);
        }
        for (ix, layout) in [LayoutMode::Grid, LayoutMode::Columns].into_iter().enumerate() {
            let mut row =
                Row::new(format!("Layout: {}", layout.label()), OptionAction::Layout(layout)).checked(self.layout == layout);
            row.detail = "Layout".into();
            row.separator = ix == 0;
            rows.push(row);
        }
        for (ix, group) in GroupBy::ALL.into_iter().enumerate() {
            let mut row =
                Row::new(format!("Group by {}", group.label()), OptionAction::Group(group)).checked(self.group_by == group);
            row.detail = "Group".into();
            row.separator = ix == 0;
            rows.push(row);
        }
        for (ix, mode) in ColorBy::ALL.into_iter().enumerate() {
            let mut row =
                Row::new(format!("Color by {}", mode.label()), OptionAction::Color(mode)).checked(self.color_by == mode);
            row.detail = "Stripe".into();
            row.separator = ix == 0;
            rows.push(row);
        }
        let mut opening = Row::new("Show opening prose when blank", OptionAction::ToggleOpening)
            .checked(self.show_opening);
        opening.separator = true;
        rows.push(opening);
        rows.push(Row::new("Show scene metadata", OptionAction::ToggleMetadata).checked(self.show_metadata));
        rows.push(Row::new("Show scene numbers", OptionAction::ToggleNumbers).checked(self.show_numbers));
        rows.push(Row::new("Show thread legend", OptionAction::ToggleLegend).checked(self.legend));
        let mut details = Row::new("Card details…", OptionAction::CardDetails);
        details.separator = true;
        rows.push(details);

        menu.render(
            Some("Corkboard display".into()),
            rows,
            |this, action, window, cx| {
                match action {
                    OptionAction::Contents => this.set_card_level(BoardChoice::Contents, cx),
                    OptionAction::Level(level) => this.set_card_level(BoardChoice::Level(level), cx),
                    OptionAction::Size(size) => this.set_card_size(size, cx),
                    OptionAction::Color(color) => {
                        this.color_by = color;
                        cx.emit(StoryEvent::StateChanged);
                    }
                    OptionAction::Group(group) => {
                        this.group_by = group;
                        this.rebuild(None, true, cx);
                        cx.emit(StoryEvent::StateChanged);
                    }
                    OptionAction::Layout(layout) => {
                        this.layout = layout;
                        this.rebuild(None, true, cx);
                        cx.emit(StoryEvent::StateChanged);
                    }
                    OptionAction::ToggleOpening => {
                        this.show_opening = !this.show_opening;
                        cx.emit(StoryEvent::StateChanged);
                    }
                    OptionAction::ToggleMetadata => {
                        this.show_metadata = !this.show_metadata;
                        cx.emit(StoryEvent::StateChanged);
                    }
                    OptionAction::ToggleNumbers => {
                        this.show_numbers = !this.show_numbers;
                        cx.emit(StoryEvent::StateChanged);
                    }
                    OptionAction::ToggleLegend => {
                        this.legend = !this.legend;
                        this.scroll_to_selection();
                        cx.emit(StoryEvent::StateChanged);
                    }
                    OptionAction::CardDetails => {
                        this.show(Kind::Details, window, cx);
                    }
                }
                this.list.remeasure();
                cx.notify();
            },
            cx,
        )
    }
}
