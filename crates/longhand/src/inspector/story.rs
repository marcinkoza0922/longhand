//! The inspector's story parts (`docs/design/ui/views/README.md`,
//! "Inspector"): a document's threads in its form (its time is in [`super::time`]), the
//! events it shows and the records based on it; an event's, fact's or thread's
//! summary and what refers to it; and staleness, for records and entries.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::Provenance;

use super::render::{SectionOpts, section_stack};
use super::subjects::FILTER_THRESHOLD;
use super::{Colors, Inspector, InspectorEvent, DocumentInfo, Section, empty_note};
use crate::binder::BinderRef;

/// Default row cap for "Based on this document".
const BASED_ON_LIMIT: usize = 8;
/// Default row cap per group in "Referenced by".
const REF_GROUP_LIMIT: usize = 6;

/// A document a stale record was derived from, which changed since or is gone.
#[derive(Debug, Clone, PartialEq)]
pub struct StaleDocument {
    pub id: Slug,
    pub title: String,
    /// The document no longer exists.
    pub missing: bool,
}

/// A document's story time as the inspector shows it under the time field.
#[derive(Debug, Clone, PartialEq)]
pub enum TimeShown {
    /// No time of its own, and no dated event shows it.
    Undated,
    /// Its own time, resolved: "14 Thaw 1182 AC, 18:00".
    Own(String),
    /// No time of its own: the events it shows give it this one.
    FromEvents(String),
    /// Its own time doesn't resolve, and why.
    Wrong(String),
}

/// Something in a record's summary: a name, linked if it leads somewhere.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub target: Option<BinderRef>,
    pub label: String,
}

impl Link {
    pub fn to(target: BinderRef, label: impl Into<String>) -> Self {
        Self { target: Some(target), label: label.into() }
    }

    pub fn text(label: impl Into<String>) -> Self {
        Self { target: None, label: label.into() }
    }
}

/// An event, fact or thread, for the inspector.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordInfo {
    pub target: BinderRef,
    /// "Event", "Fact", "Thread".
    pub kind: &'static str,
    /// A fact's statement.
    pub title: String,
    pub provenance: Provenance,
    /// Rows such as `("When", [14 Thaw 1182 AC])`, `("Participants", […])`.
    pub details: Vec<(&'static str, Vec<Link>)>,
    /// The summary text, if any.
    pub summary: String,
    pub stale: Vec<StaleDocument>,
    /// What refers to it: where to go, its name, and how ("event · leads to").
    pub referenced_by: Vec<(BinderRef, String, String)>,
}

impl Inspector {
    // ---- A document's story records ------------------------------------------

    /// The events the document shows, and the records based on it; each
    /// section only when it has something.
    pub(super) fn render_document_story(
        &mut self,
        info: &DocumentInfo,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = Vec::new();
        if !info.depicted.is_empty() {
            let detail = Some(info.depicted.len().to_string());
            out.push(self.section(Section::Depicts, detail, c, cx, |this, cx| {
                let rows: Vec<_> = (info.depicted.iter())
                    .map(|(id, title)| {
                        this.link_row(format!("depicts-{id}"), BinderRef::Event(id.clone()), title.clone(), None, c, cx)
                    })
                    .collect();
                v_flex().children(rows).into_any_element()
            }));
        }
        if !info.based_on.is_empty() {
            let stale = info.based_on.iter().filter(|(_, _, _, stale)| *stale).count();
            let detail = Some(match stale {
                0 => info.based_on.len().to_string(),
                n => format!("{} · {n} stale", info.based_on.len()),
            });
            let opts = SectionOpts {
                detail,
                tooltip: Some("What an agent wrote from this scene; stale entries were written before it changed."),
                alert: stale > 0,
                expand_when_alert: true,
            };
            out.push(self.section_with(Section::BasedOn, opts, c, cx, |this, cx| {
                let mut ordered: Vec<&(BinderRef, String, String, bool)> = info.based_on.iter().collect();
                ordered.sort_by_key(|(_, _, _, is_stale)| !*is_stale);
                let total = ordered.len();
                let expanded = this.expanded_lists.contains("based-on");
                let limit = if expanded { total } else { BASED_ON_LIMIT.min(total) };
                let rows: Vec<_> = ordered
                    .into_iter()
                    .take(limit)
                    .map(|(target, title, kind, is_stale)| {
                        let trailing = if *is_stale { format!("{kind} · stale") } else { kind.clone() };
                        let selector = format!("based-on-{}", target.id());
                        this.marked_row(selector, target.clone(), title.clone(), trailing, *is_stale, c, cx)
                    })
                    .collect();
                let mut list = v_flex().children(rows);
                if total > BASED_ON_LIMIT {
                    list = list.child(this.list_toggle("based-on", total, "entries", c, cx));
                }
                list.into_any_element()
            }));
        }
        out
    }

    /// A link row with a stale marker.
    #[expect(clippy::too_many_arguments, reason = "a render helper: colors and the GPUI context take two of the slots")]
    fn marked_row(
        &mut self,
        selector: String,
        target: BinderRef,
        label: String,
        trailing: String,
        stale: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = if stale { format!("● {label}") } else { label };
        let row = self.link_row(selector, target, label, Some(trailing), c, cx);
        if stale { div().text_color(c.warning).child(row).into_any_element() } else { row }
    }

    // ---- Records and staleness -------------------------------------------------

    /// "Stale": the documents that changed since the record was written, and
    /// Mark up to date.
    pub(super) fn render_stale(
        &mut self,
        target: &BinderRef,
        stale: &[StaleDocument],
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if stale.is_empty() {
            return None;
        }
        let target = target.clone();
        let opts = SectionOpts {
            detail: Some(stale.len().to_string()),
            tooltip: Some("Scenes changed since this was written; check it against them."),
            alert: true,
            expand_when_alert: true,
        };
        Some(self.section_with(Section::Stale, opts, c, cx, |this, cx| {
            let mut body = v_flex().gap_1().child(
                div()
                    .px_1()
                    .text_xs()
                    .text_color(c.warning)
                    .child("Scenes changed since this was written; check it against them."),
            );
            for scene in stale {
                body = body.child(if scene.missing {
                    h_flex()
                        .px_1()
                        .gap_2()
                        .text_sm()
                        .child(div().flex_1().min_w_0().child(scene.title.clone()))
                        .child(div().flex_none().text_xs().text_color(c.muted).child("deleted"))
                        .into_any_element()
                } else {
                    let target = BinderRef::Document(scene.id.clone());
                    let trailing = Some("changed".to_owned());
                    this.link_row(format!("stale-{}", scene.id), target, scene.title.clone(), trailing, c, cx)
                });
            }
            if let BinderRef::Fact(id) = &target {
                body = body.child(Self::review_fact_button(id, cx));
            }
            body.child(
                div().px_1().pt_1().debug_selector(|| "inspector-mark-up-to-date".into()).child(
                    Button::new("inspector-mark-up-to-date")
                        .small()
                        .outline()
                        .label("Mark up to date")
                        .tooltip("It has been checked against these scenes")
                        .on_click(
                            cx.listener(move |_, _, _, cx| cx.emit(InspectorEvent::MarkUpToDate(target.clone()))),
                        ),
                ),
            )
            .into_any_element()
        }))
    }

    pub(super) fn render_record(&mut self, info: &RecordInfo, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let byline = match info.provenance {
            Provenance::Agent => format!("{} · generated, not reviewed", info.kind),
            Provenance::Confirmed => format!("{} · generated, reviewed", info.kind),
            Provenance::Human => info.kind.to_owned(),
        };
        let show_filter = info.referenced_by.len() > FILTER_THRESHOLD;
        let query = if show_filter { self.list_filter.read(cx).value().trim().to_lowercase() } else { String::new() };
        let header = v_flex()
            .gap_2()
            .child(
                v_flex()
                    .px_1()
                    .child(div().text_base().font_semibold().child(info.title.clone()))
                    .child(div().text_xs().text_color(c.muted).child(byline)),
            )
            .when(show_filter, |this| {
                this.child(
                    div().px_1().debug_selector(|| "inspector-list-filter".into()).child(
                        Input::new(&self.list_filter).small().cleanable(true).aria_label("Filter references"),
                    ),
                )
            })
            .into_any_element();
        let mut sections = vec![header];
        if let Some(stale) = self.render_stale(&info.target, &info.stale, c, cx) {
            sections.push(stale);
        }
        let details = self.section(Section::Details, None, c, cx, |this, cx| {
            let mut body = v_flex().gap_1().px_1();
            for (n, (label, links)) in info.details.iter().enumerate() {
                let mut value = h_flex().flex_1().min_w_0().flex_wrap().gap_x_2().gap_y_0p5();
                if links.is_empty() {
                    value = value.child(div().text_color(c.muted).child("None"));
                }
                for (i, link) in links.iter().enumerate() {
                    let item = match &link.target {
                        Some(target) => {
                            this.inline_link_to(format!("detail-{n}-{i}"), target.clone(), link.label.clone(), c, cx)
                        }
                        None => div().child(link.label.clone()).into_any_element(),
                    };
                    value = value.child(div().max_w_full().child(item));
                }
                body = body.child(
                    h_flex()
                        .items_start()
                        .gap_2()
                        .text_sm()
                        .child(div().flex_none().w(px(84.)).text_color(c.muted).child(*label))
                        .child(value),
                );
            }
            if !info.summary.trim().is_empty() {
                body = body.child(div().pt_1().text_sm().child(info.summary.trim().to_owned()));
            }
            body.into_any_element()
        });
        sections.push(details);
        let referenced = self.render_referenced_by(&info.referenced_by, &query, "Nothing refers to it yet.", c, cx);
        sections.push(referenced);
        section_stack(sections, c)
    }

    /// "Referenced by": grouped by reference kind, with clean labels,
    /// per-group caps, and optional live filtering.
    pub(super) fn render_referenced_by(
        &mut self,
        references: &[(BinderRef, String, String)],
        query: &str,
        empty: &'static str,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        type ReferenceRow = (usize, BinderRef, String, Option<String>);
        let mut groups: Vec<(String, Vec<ReferenceRow>)> = Vec::new();
        let mut matched_total = 0usize;
        for (i, (target, label, how)) in references.iter().enumerate() {
            let (group, row_label, trailing) = self.classify_reference(target, label, how);
            if !query.is_empty() {
                let matches = row_label.to_lowercase().contains(query)
                    || group.to_lowercase().contains(query)
                    || trailing.as_deref().is_some_and(|t| t.to_lowercase().contains(query));
                if !matches {
                    continue;
                }
            }
            matched_total += 1;
            if let Some((_, items)) = groups.iter_mut().find(|(g, _)| g == &group) {
                items.push((i, target.clone(), row_label, trailing));
            } else {
                groups.push((group, vec![(i, target.clone(), row_label, trailing)]));
            }
        }
        let detail = if references.is_empty() {
            None
        } else if !query.is_empty() {
            Some(format!("{matched_total} of {}", references.len()))
        } else {
            Some(references.len().to_string())
        };
        self.section(Section::ReferencedBy, detail, c, cx, |this, cx| {
            if references.is_empty() {
                return empty_note(empty, c);
            }
            if groups.is_empty() {
                return empty_note("No matching references.", c);
            }
            let mut body = v_flex().gap_2();
            for (title, items) in groups {
                let total = items.len();
                let group_key = format!("ref-group-{title}");
                let expanded = !query.is_empty() || this.expanded_lists.contains(&group_key);
                let limit = if expanded { total } else { REF_GROUP_LIMIT.min(total) };
                let heading = if total > 1 { format!("{title} · {total}") } else { title.clone() };
                let mut group = v_flex().child(div().px_1().text_xs().text_color(c.muted).child(heading));
                for (i, target, row_label, trailing) in items.into_iter().take(limit) {
                    group = group.child(this.link_row(format!("reference-{i}"), target, row_label, trailing, c, cx));
                }
                if query.is_empty() && total > REF_GROUP_LIMIT {
                    let toggle_label = if expanded { "Show fewer".to_owned() } else { format!("Show all {total}") };
                    let key_for_click = group_key.clone();
                    group = group.child(
                        h_flex().px_1().child(
                            Button::new(SharedString::from(format!("expand-{group_key}")))
                                .ghost()
                                .xsmall()
                                .text_color(c.muted)
                                .label(toggle_label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !this.expanded_lists.remove(&key_for_click) {
                                        this.expanded_lists.insert(key_for_click.clone());
                                    }
                                    cx.notify();
                                })),
                        ),
                    );
                }
                body = body.child(group);
            }
            body.into_any_element()
        })
    }

    fn classify_reference(
        &self,
        target: &BinderRef,
        label: &str,
        how: &str,
    ) -> (String, String, Option<String>) {
        if matches!(target, BinderRef::Document(_))
            && how.is_empty()
            && let Some(scene) = label.strip_prefix("POV of ")
        {
            return ("POV".into(), scene.to_owned(), None);
        }
        if let BinderRef::Entity(id) = target
            && how.is_empty()
            && let Some((field_part, entity_name)) = label.split_once(" of ")
        {
            let group = self.entity_ref_group(id);
            return (group, entity_name.to_owned(), Some(field_part.to_owned()));
        }
        let group = match target {
            BinderRef::Document(_) => "Scenes".to_owned(),
            BinderRef::Section(_) => "Sections".to_owned(),
            BinderRef::Event(_) => "Events".to_owned(),
            BinderRef::Fact(_) => "Facts".to_owned(),
            BinderRef::Thread(_) => "Threads".to_owned(),
            BinderRef::Issue(_) => "Issues".to_owned(),
            BinderRef::Calendar(_) => "Calendars".to_owned(),
            BinderRef::Entity(id) => self.entity_ref_group(id),
            BinderRef::Group(_)
            | BinderRef::EntityType(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import
            | BinderRef::Note(_)
            | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_)
            | BinderRef::NoteFolder(_) => "Other".to_owned(),
        };
        let trailing = if how.is_empty() {
            None
        } else {
            let detail = how.split_once(" · ").map_or(how, |(_, rest)| rest);
            Some(detail.to_owned())
        };
        (group, label.to_owned(), trailing)
    }

    fn entity_ref_group(&self, id: &Slug) -> String {
        match self.cards.get(id) {
            Some(card) if card.type_name == "Event" => "Events".to_owned(),
            Some(card) => card.type_name.split_once(" › ").map_or(card.type_name.as_str(), |(top, _)| top).to_owned(),
            None => "Codex".to_owned(),
        }
    }
}
