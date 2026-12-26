//! A finding in the inspector (`docs/design/ui/views/findings.md#issues`):
//! what is wrong, who found it, what the writer decided, its passages and
//! records, and the actions; and, for an open scene, the findings with a
//! passage in it, where a passage that lost its text is placed again.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::issue::{IssueKind, IssueStatus};

use super::render::{SectionOpts, section_stack};
use super::story::Link;
use super::{Colors, Inspector, InspectorEvent, Section};
use crate::story::colors::{finding_color, finding_icon};
use crate::workspace::{DeleteFinding, DismissFinding, ReopenFinding, ResolveFinding};

/// A finding, for the inspector.
#[derive(Debug, Clone, PartialEq)]
pub struct FindingInfo {
    pub id: Slug,
    pub kind: IssueKind,
    pub summary: String,
    pub evidence: Vec<String>,
    pub uncertain: bool,
    pub status: IssueStatus,
    /// Why the writer dismissed it.
    pub reason: Option<String>,
    pub author: String,
    /// When it was made, as shown.
    pub created: String,
    pub passages: Vec<PassageRow>,
    pub records: Vec<Link>,
}

/// One of a finding's passages.
#[derive(Debug, Clone, PartialEq)]
pub struct PassageRow {
    pub scene: String,
    pub quote: String,
    pub note: String,
    /// Its text differs from what it was when the finding was made.
    pub changed: bool,
    pub place: PassagePlace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassagePlace {
    Placed,
    /// Its text is gone from its scene.
    Orphaned,
    /// Its scene is gone.
    NoScene,
}

/// A finding's passage, for the scene that is open.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenePassageRow {
    pub finding: Slug,
    /// Its place among the finding's passages.
    pub passage: usize,
    pub kind: IssueKind,
    pub summary: String,
    pub row: PassageRow,
}

/// What the writer asked for about a finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindingAction {
    Dismiss(Slug),
    Resolve(Slug),
    Reopen(Slug),
    Delete(Slug),
    /// Go to a passage, by its place among the finding's.
    OpenPassage(Slug, usize),
    /// Put a passage at the selection in the open scene.
    Place(Slug, usize),
}

impl Inspector {
    pub(super) fn render_finding(&mut self, info: &FindingInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let open = info.status.is_open();
        let color = if open { finding_color(cx) } else { c.muted };
        let header = v_flex()
            .px_1()
            .gap_1()
            .child(
                h_flex()
                    .gap_1p5()
                    .text_sm()
                    .font_semibold()
                    .child(Icon::new(finding_icon(info.kind)).small().text_color(color))
                    .child(info.kind.label()),
            )
            .child(div().text_base().child(info.summary.clone()))
            .when(info.uncertain, |header| header.child(div().text_sm().font_semibold().child("Uncertain · Verify the evidence")))
            .children(info.evidence.iter().map(|source| div().text_sm().child(format!("Evidence · {source}"))))
            .child(div().text_xs().text_color(c.muted).child(format!("Found by {} · {}", info.author, info.created)));
        let status = v_flex()
            .px_1()
            .gap_0p5()
            .text_sm()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().text_color(c.muted).child("Status"))
                    .child(div().debug_selector(|| "finding-status".into()).child(info.status.label())),
            )
            .children(info.reason.clone().map(|reason| div().text_color(c.muted).child(format!("“{reason}”"))));
        let actions = self.render_finding_actions(info, cx);
        let count = info.passages.len().to_string();
        let passages = self.section(Section::Passages, Some(count), c, cx, |this, cx| {
            let rows: Vec<_> = (info.passages.iter().enumerate())
                .map(|(ix, row)| this.passage_row(&info.id, ix, None, row, c, cx))
                .collect();
            v_flex().gap_1().children(rows).into_any_element()
        });
        let records = (!info.records.is_empty()).then(|| {
            self.section(Section::Records, Some(info.records.len().to_string()), c, cx, |this, cx| {
                let rows: Vec<_> = (info.records.iter().enumerate())
                    .map(|(ix, link)| match &link.target {
                        Some(target) => {
                            this.link_row(format!("finding-record-{ix}"), target.clone(), link.label.clone(), None, c, cx)
                        }
                        None => div().px_1().text_sm().text_color(c.muted).child(link.label.clone()).into_any_element(),
                    })
                    .collect();
                v_flex().children(rows).into_any_element()
            })
        });
        let top = v_flex().gap_2().child(header).child(status).child(actions).into_any_element();
        let mut sections = vec![top, passages];
        if let Some(records) = records {
            sections.push(records);
        }
        section_stack(sections, c)
    }

    fn render_finding_actions(&self, info: &FindingInfo, cx: &mut Context<Self>) -> Div {
        let button = |id: &'static str, label: &'static str, tip: &'static str, key: &dyn Action, action: FindingAction| {
            div().debug_selector(move || id.into()).child(
                Button::new(id)
                    .small()
                    .outline()
                    .label(label)
                    .tooltip(crate::keys::tooltip(tip, key, cx))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(InspectorEvent::Finding(action.clone())))),
            )
        };
        let id = || info.id.clone();
        let delete_id = info.id.clone();
        let danger = cx.theme().danger;
        let delete_btn = div().ml_auto().debug_selector(|| "finding-do-delete".into()).child(
            Button::new("finding-do-delete")
                .small()
                .ghost()
                .text_color(danger)
                .label("Delete…")
                .tooltip(crate::keys::tooltip("Delete the finding", &DeleteFinding, cx))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(InspectorEvent::Finding(FindingAction::Delete(delete_id.clone())))
                })),
        );
        let row = h_flex().w_full().px_1().gap_1().flex_wrap();
        let row = if info.status.is_open() {
            row.child(button("finding-do-resolve", "Resolve", "The problem is fixed", &ResolveFinding, FindingAction::Resolve(id())))
                .child(button(
                    "finding-do-dismiss",
                    "Dismiss…",
                    "It isn't a problem; agents won't raise it again",
                    &DismissFinding,
                    FindingAction::Dismiss(id()),
                ))
        } else {
            row.child(button("finding-do-reopen", "Reopen", "It is a problem after all", &ReopenFinding, FindingAction::Reopen(id())))
        };
        row.child(delete_btn)
    }

    /// The findings with a passage in the open scene, for its subject.
    pub(super) fn render_scene_findings(
        &mut self,
        findings: &[ScenePassageRow],
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if findings.is_empty() {
            return None;
        }
        let opts = SectionOpts {
            detail: Some(findings.len().to_string()),
            tooltip: Some("Open findings with a passage in this scene"),
            alert: true,
            expand_when_alert: true,
        };
        Some(self.section_with(Section::Findings, opts, c, cx, |this, cx| {
            let rows: Vec<_> = (findings.iter())
                .map(|f| {
                    let key=longhand_core::review::ReviewKey::Issue(f.finding.clone());
                    v_flex().child(this.passage_row(&f.finding, f.passage, Some((f.kind, &f.summary)), &f.row, c, cx))
                        .child(Button::new(SharedString::from(format!("issue-{}-{}",f.finding,f.passage))).xsmall().ghost().label("Show in Issues").on_click(cx.listener(move |_,_,_,cx|cx.emit(InspectorEvent::ShowInIssues(key.clone())))))
                })
                .collect();
            v_flex().gap_1().children(rows).into_any_element()
        }))
    }

    /// A passage: click, Enter or Space goes to it. In a scene's own list
    /// (`finding`: its kind and summary) one without a place has a button
    /// that places it.
    fn passage_row(
        &mut self,
        id: &Slug,
        ix: usize,
        finding: Option<(IssueKind, &str)>,
        row: &PassageRow,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let handle = self.next_stop(cx);
        let stop = self.next_stop;
        let selector = format!("passage-{id}-{ix}");
        let title = match finding {
            Some((kind, summary)) => h_flex()
                .items_start()
                .gap_1p5()
                .text_sm()
                .child(div().flex_none().pt(px(2.)).child(Icon::new(finding_icon(kind)).xsmall().text_color(finding_color(cx))))
                .child(div().flex_1().min_w_0().line_clamp(3).child(summary.to_owned())),
            None => h_flex().text_sm().font_medium().child(div().min_w_0().truncate().child(row.scene.clone())),
        };
        let state = match row.place {
            PassagePlace::Placed if row.changed => Some("changed since"),
            PassagePlace::Placed => None,
            PassagePlace::Orphaned => Some("changed since: its text is gone from the scene"),
            PassagePlace::NoScene => Some("changed since: its scene was deleted"),
        };
        let open = (id.clone(), ix);
        let place = (finding.is_some() && row.place != PassagePlace::Placed).then(|| {
            let (id, selector) = (id.clone(), format!("place-passage-{id}-{ix}"));
            div().px_1().debug_selector(move || selector).child(
                Button::new(("place-passage", stop))
                    .xsmall()
                    .outline()
                    .label("Place at selection")
                    .tooltip("Attach the passage to the text selected in the editor")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(InspectorEvent::Finding(FindingAction::Place(id.clone(), ix)));
                    })),
            )
        });
        let body = v_flex()
            .id(("inspector-row", stop))
            .debug_selector(move || selector)
            .track_focus(&handle)
            .px_1()
            .py_0p5()
            .rounded_sm()
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .hover(|s| s.bg(c.hover))
            .focus(|s| s.border_color(c.ring))
            .child(title)
            .child(div().text_sm().line_clamp(3).child(format!("“{}”", row.quote.trim())))
            .when(!row.note.is_empty(), |this| this.child(div().text_xs().text_color(c.muted).child(row.note.clone())))
            .children(state.map(|state| h_flex().gap_1().text_xs().text_color(c.warning).child("●").child(state)))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                cx.emit(InspectorEvent::Finding(FindingAction::OpenPassage(open.0.clone(), open.1)));
            }));
        v_flex().gap_0p5().child(body).children(place).into_any_element()
    }
}
