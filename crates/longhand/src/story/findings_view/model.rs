//! What the Findings view lists: a row per finding, the filters, and the
//! list they leave (`docs/design/ui/views/findings.md#the-findings-view`).

use std::collections::BTreeSet;

use longhand_core::finding::{FindingKind, FindingStatus, PlacedFinding};
use longhand_core::{Project, Slug};

use crate::editor::annotations::author_label;

/// How many scenes a row names before "+1".
const NAMED_SCENES: usize = 2;

/// A finding as the list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: Slug,
    pub kind: FindingKind,
    pub status: FindingStatus,
    pub summary: String,
    /// Why the writer dismissed it.
    pub reason: Option<String>,
    /// The scenes of its passages, each once, in the passages' order.
    pub scenes: Vec<(Slug, String)>,
    pub author: String,
    /// A passage changed since the finding was made.
    pub changed: bool,
    pub check: Option<(Slug, String)>,
    pub check_changed: bool,
    pub uncertain: bool,
}

impl Row {
    fn new(project: &Project, placed: &PlacedFinding) -> Self {
        let finding = placed.finding();
        let mut scenes: Vec<(Slug, String)> = Vec::new();
        for passage in &finding.passages {
            if !scenes.iter().any(|(id, _)| id == &passage.scene) {
                let title = project.scene(&passage.scene).map(|s| s.meta().title.clone());
                scenes.push((passage.scene.clone(), title.unwrap_or_else(|| format!("{} (missing)", passage.scene))));
            }
        }
        Self {
            id: finding.id.clone(),
            kind: finding.kind,
            status: finding.status,
            summary: finding.summary.clone(),
            reason: finding.reason.clone(),
            scenes,
            author: author_label(&finding.author),
            changed: placed.changed(),
            check: finding.check.as_ref().map(|c| (c.id.clone(), c.name.clone())),
            check_changed: finding.check.as_ref().is_some_and(|c| c.changed(project)),
            uncertain: finding.uncertain,
        }
    }

    /// "The Letter, Arrival +1".
    pub fn scene_names(&self) -> String {
        let named: Vec<&str> = self.scenes.iter().take(NAMED_SCENES).map(|(_, title)| title.as_str()).collect();
        match self.scenes.len().saturating_sub(NAMED_SCENES) {
            0 => named.join(", "),
            more => format!("{} +{more}", named.join(", ")),
        }
    }
}

/// Every finding: open ones first, each status in reading order.
pub fn rows(project: &Project) -> Vec<Row> {
    project.findings().into_iter().map(|f| Row::new(project, f)).collect()
}

/// Which findings the list is about. **Open** has the closed ones under
/// their headings, collapsed; **All** has them expanded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StatusFilter {
    #[default]
    Open,
    Dismissed,
    Resolved,
    All,
}

impl StatusFilter {
    pub const ALL: [Self; 4] = [Self::Open, Self::Dismissed, Self::Resolved, Self::All];

    pub fn key(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Dismissed => "dismissed",
            Self::Resolved => "resolved",
            Self::All => "all",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Dismissed => "Dismissed",
            Self::Resolved => "Resolved",
            Self::All => "All",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::Open => "Open findings, with the others collapsed below them",
            Self::Dismissed => "Only findings you dismissed",
            Self::Resolved => "Only findings you resolved",
            Self::All => "Every finding",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Open => Self::Dismissed,
            Self::Dismissed => Self::Resolved,
            Self::Resolved => Self::All,
            Self::All => Self::Open,
        }
    }

    fn lists(self, status: FindingStatus) -> bool {
        match self {
            Self::Open | Self::All => true,
            Self::Dismissed => status == FindingStatus::Dismissed,
            Self::Resolved => status == FindingStatus::Resolved,
        }
    }

    /// The closed findings' headings that start expanded.
    pub fn expanded(self) -> BTreeSet<FindingStatus> {
        match self {
            Self::Open => BTreeSet::new(),
            Self::Dismissed => BTreeSet::from([FindingStatus::Dismissed]),
            Self::Resolved => BTreeSet::from([FindingStatus::Resolved]),
            Self::All => BTreeSet::from([FindingStatus::Dismissed, FindingStatus::Resolved]),
        }
    }
}

/// The header's filters.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filter {
    pub status: StatusFilter,
    pub kind: Option<FindingKind>,
    pub check: Option<Slug>,
    /// Only findings with a passage in this scene.
    pub scene: Option<Slug>,
}

impl Filter {
    fn keeps(&self, row: &Row) -> bool {
        self.status.lists(row.status)
            && self.kind.is_none_or(|kind| row.kind == kind)
            && self.check.as_ref().is_none_or(|check| row.check.as_ref().is_some_and(|(id, _)| id == check))
            && self.scene.as_ref().is_none_or(|scene| row.scenes.iter().any(|(id, _)| id == scene))
    }
}

/// A line of the list.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// The heading over the dismissed or the resolved findings.
    Heading { status: FindingStatus, count: usize, expanded: bool },
    /// A finding, by its place in [`rows`].
    Finding(usize),
}

/// The list: open findings, then the dismissed and the resolved ones, each
/// under a heading that shows them when `expanded`.
pub fn items(rows: &[Row], filter: &Filter, expanded: &BTreeSet<FindingStatus>) -> Vec<Item> {
    let mut items = Vec::new();
    for status in FindingStatus::ALL {
        let kept: Vec<usize> =
            rows.iter().enumerate().filter(|(_, r)| r.status == status && filter.keeps(r)).map(|(ix, _)| ix).collect();
        let shown = status.is_open() || expanded.contains(&status);
        if !status.is_open() && !kept.is_empty() {
            items.push(Item::Heading { status, count: kept.len(), expanded: shown });
        }
        if shown {
            items.extend(kept.into_iter().map(Item::Finding));
        }
    }
    items
}
