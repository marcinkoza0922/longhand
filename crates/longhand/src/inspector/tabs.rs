//! The inspector's scene tabs (**Details**, **Story**, **Scene review**) and
//! collapsible sections: their defaults, saved overrides and merged header bar.

use std::collections::HashMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::story::continuity::Answer;

use super::{Colors, Inspector, InspectorEvent, SceneInfo, TimeShown};
use crate::workspace::ToggleInspector;

/// Tabs for a scene in the inspector.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InspectorTab {
    #[default]
    Details,
    Story,
    Review,
}

impl InspectorTab {
    pub const ALL: [Self; 3] = [Self::Details, Self::Story, Self::Review];

    pub fn key(self) -> &'static str {
        match self {
            Self::Details => "details",
            Self::Story => "story",
            Self::Review => "review",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Details => "Details",
            Self::Story => "Story",
            Self::Review => "Scene review",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "details" => Some(Self::Details),
            "story" => Some(Self::Story),
            "review" | "notes" => Some(Self::Review),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Details => Self::Story,
            Self::Story => Self::Review,
            Self::Review => Self::Details,
        }
    }

    pub fn previous(self) -> Self {
        match self {
            Self::Details => Self::Review,
            Self::Story => Self::Details,
            Self::Review => Self::Story,
        }
    }
}

/// The panel's collapsible sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Section {
    Scene,
    Fields,
    Continuity,
    Mentions,
    Ambiguous,
    MentionedIn,
    ReferencedBy,
    Annotations,
    Orphaned,
    Closed,
    Depicts,
    BasedOn,
    Details,
    Stale,
    /// Revision marks, by pass.
    Revisions,
    /// Saved scene cuts and named versions.
    Cuts,
    /// The open scene's findings.
    Findings,
    /// A finding's passages and records.
    Passages,
    Records,
}

impl Section {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Scene => "Scene",
            Self::Fields => "Fields",
            Self::Continuity => "Continuity",
            Self::Mentions => "Mentioned in this scene",
            Self::Ambiguous => "Ambiguous names",
            Self::MentionedIn => "Mentioned in",
            Self::ReferencedBy => "Referenced by",
            Self::Annotations => "Comments & suggestions",
            Self::Orphaned => "Orphaned",
            Self::Closed => "Closed",
            Self::Depicts => "Events shown",
            Self::BasedOn => "Based on this scene",
            Self::Details => "Details",
            Self::Stale => "Stale",
            Self::Revisions => "Revision marks",
            Self::Cuts => "Scene cuts",
            Self::Findings => "Findings",
            Self::Passages => "Passages",
            Self::Records => "Involved",
        }
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Scene => "scene",
            Self::Fields => "fields",
            Self::Continuity => "continuity",
            Self::Mentions => "mentions",
            Self::Ambiguous => "ambiguous",
            Self::MentionedIn => "mentioned-in",
            Self::ReferencedBy => "referenced-by",
            Self::Annotations => "annotations",
            Self::Orphaned => "orphaned",
            Self::Closed => "closed",
            Self::Depicts => "depicts",
            Self::BasedOn => "based-on",
            Self::Details => "details",
            Self::Stale => "stale",
            Self::Revisions => "revisions",
            Self::Cuts => "cuts",
            Self::Findings => "findings",
            Self::Passages => "passages",
            Self::Records => "records",
        }
    }

    pub(super) fn from_key(key: &str) -> Option<Self> {
        const ALL: [Section; 19] = [
            Section::Scene,
            Section::Fields,
            Section::Continuity,
            Section::Mentions,
            Section::Ambiguous,
            Section::MentionedIn,
            Section::ReferencedBy,
            Section::Annotations,
            Section::Orphaned,
            Section::Closed,
            Section::Depicts,
            Section::BasedOn,
            Section::Details,
            Section::Stale,
            Section::Revisions,
            Section::Cuts,
            Section::Findings,
            Section::Passages,
            Section::Records,
        ];
        ALL.into_iter().find(|s| s.key() == key)
    }

    /// Low-frequency or bookkeeping sections start collapsed so high-signal
    /// content stays above the fold.
    pub(super) fn default_collapsed(self) -> bool {
        matches!(self, Self::Closed | Self::BasedOn | Self::Revisions)
    }
}

/// Parse saved collapse overrides (`"key"` = collapsed, `"+key"` = expanded)
/// and apply `LONGHAND_INSPECTOR_COLLAPSE` on top (used by `cargo xtask shot`).
pub(super) fn initial_overrides(saved: &[String]) -> HashMap<Section, bool> {
    let mut map = HashMap::new();
    let mut apply = |entry: &str| {
        let entry = entry.trim();
        if let Some(key) = entry.strip_prefix('+') {
            if let Some(section) = Section::from_key(key) {
                map.insert(section, false);
            }
        } else if let Some(section) = Section::from_key(entry) {
            map.insert(section, true);
        }
    };
    for entry in saved {
        apply(entry);
    }
    for entry in std::env::var("LONGHAND_INSPECTOR_COLLAPSE").unwrap_or_default().split(',') {
        apply(entry);
    }
    map
}

/// Serialize user collapse overrides deterministically for `ui.toml`.
pub(super) fn serialize_overrides(overrides: &HashMap<Section, bool>) -> Vec<String> {
    let mut entries: Vec<String> = overrides
        .iter()
        .map(|(section, collapsed)| {
            if *collapsed {
                section.key().to_owned()
            } else {
                format!("+{}", section.key())
            }
        })
        .collect();
    entries.sort();
    entries
}

impl Inspector {
    pub fn tab(&self) -> InspectorTab {
        self.tab
    }

    pub fn collapsed_overrides(&self) -> Vec<String> {
        serialize_overrides(&self.section_overrides)
    }

    pub(super) fn is_collapsed(&self, section: Section, expand_when_alert: bool) -> bool {
        self.section_overrides
            .get(&section)
            .copied()
            .unwrap_or(section.default_collapsed() && !expand_when_alert)
    }

    pub(super) fn toggle_section(&mut self, section: Section, expand_when_alert: bool, cx: &mut Context<Self>) {
        let next = !self.is_collapsed(section, expand_when_alert);
        self.section_overrides.insert(section, next);
        cx.emit(InspectorEvent::SectionsChanged);
        cx.notify();
    }

    pub(super) fn on_next_tab(&mut self, _: &super::NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(self.tab.next(), cx);
        self.focus.focus(window, cx);
    }

    pub(super) fn on_previous_tab(&mut self, _: &super::PreviousTab, window: &mut Window, cx: &mut Context<Self>) {
        self.switch_tab(self.tab.previous(), cx);
        self.focus.focus(window, cx);
    }

    fn switch_tab(&mut self, tab: InspectorTab, cx: &mut Context<Self>) {
        if self.tab != tab {
            self.tab = tab;
            cx.emit(InspectorEvent::TabChanged(tab));
            cx.notify();
        }
    }

    /// Scene tabs and the hide button share one header.
    pub(super) fn render_scene_header(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let details_alert = self.time_error.is_some()
            || matches!(info.time, TimeShown::Wrong(_))
            || self.fields.iter().any(|f| f.error.is_some());

        let story_alert = !info.continuity.anachronisms.is_empty()
            || !info.ambiguous.is_empty()
            || info.based_on.iter().any(|(_, _, _, stale)| *stale)
            || info.continuity.facts.iter().any(|f| {
                !f.stale.is_empty() || f.states.iter().any(|s| s.answer == Answer::Conflict)
            });

        let (open_notes, orphaned) = self
            .annotations
            .as_ref()
            .map_or((0, 0), |list| (list.open.len(), list.orphaned.len()));
        let review_count = open_notes + info.findings.len() + orphaned;
        let review_alert = !info.findings.is_empty() || orphaned > 0;

        let active_border = cx.theme().list_active_border;
        let mut tabs = h_flex().flex_1().min_w_0().h_full().gap_0p5();

        for tab in InspectorTab::ALL {
            let active = self.tab == tab;
            let (count, alert_color) = match tab {
                InspectorTab::Details => (0, details_alert.then_some(c.danger)),
                InspectorTab::Story => (0, story_alert.then_some(c.warning)),
                InspectorTab::Review => (review_count, review_alert.then_some(c.warning)),
            };
            let tip = match tab {
                InspectorTab::Details if details_alert => "Scene metadata and fields — check validation errors",
                InspectorTab::Details => "Scene metadata and fields",
                InspectorTab::Story if story_alert => "Continuity, mentions and derived entries — warnings or stale items need attention",
                InspectorTab::Story => "Continuity, Codex mentions, events and derived entries",
                InspectorTab::Review if review_alert => "Check this scene’s findings and orphaned comments or suggestions",
                InspectorTab::Review => "Findings, comments, suggestions and revision marks in this scene",
            };
            let btn = h_flex()
                .id((ElementId::from("inspector-tab"), tab.key()))
                .debug_selector(move || format!("inspector-tab-{}", tab.key()))
                .flex_auto()
                .justify_center()
                .items_center()
                .h_full()
                .px_0p5()
                .gap_0p5()
                .border_b_2()
                .border_color(if active { active_border } else { transparent_black() })
                .text_xs()
                .when(active, |s| s.font_semibold().text_color(c.fg))
                .when(!active, |s| s.text_color(c.muted))
                .cursor_pointer()
                .hover(|s| s.text_color(c.fg))
                .tooltip(crate::keys::tip(tip))
                .child(div().min_w_0().text_center().child(tab.label()))
                .when(count > 0, |s| {
                    s.child(div().flex_none().font_normal().text_color(c.muted).child(count.to_string()))
                })
                .when_some(alert_color, |s, color| {
                    s.child(div().flex_none().size(px(6.)).rounded_full().bg(color))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.switch_tab(tab, cx)));
            tabs = tabs.child(btn);
        }

        h_flex()
            .flex_none()
            .h(px(36.))
            .px_1()
            .gap_0p5()
            .items_center()
            .border_b_1()
            .border_color(c.border)
            .child(tabs)
            .child(
                div().debug_selector(|| "inspector-hide".into()).flex_none().child(
                    Button::new("inspector-hide")
                        .ghost()
                        .xsmall()
                        .icon(IconName::PanelRightClose)
                        .tooltip(crate::keys::tooltip("Hide inspector", &ToggleInspector, cx))
                        .on_click(|_, window, cx| window.dispatch_action(ToggleInspector.boxed_clone(), cx)),
                ),
            )
            .into_any_element()
    }
}
