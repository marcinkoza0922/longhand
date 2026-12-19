//! The inspector's story parts (`docs/design/ui/views/README.md`,
//! "Inspector"): a scene's threads in its form (its time is in [`super::time`]), the
//! events it shows and the records based on it; an event's, fact's or thread's
//! summary and what refers to it; and staleness, for records and entities.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::Provenance;

use super::{Colors, Inspector, InspectorEvent, SceneInfo, Section, Subject, empty_note, field};
use crate::binder::BinderRef;
use crate::create::What;
use crate::picker::{Picked, Picker, PickerItem};

/// A scene a stale record was derived from, which changed since or is gone.
#[derive(Debug, Clone, PartialEq)]
pub struct StaleScene {
    pub id: Slug,
    pub title: String,
    /// The scene no longer exists.
    pub missing: bool,
}

/// A scene's story time as the inspector shows it under the time field.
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
    pub stale: Vec<StaleScene>,
    /// What refers to it: where to go, its name, and how ("event · leads to").
    pub referenced_by: Vec<(BinderRef, String, String)>,
}

impl Inspector {
    // ---- A scene's threads ------------------------------------------------

    fn set_threads(&mut self, threads: Vec<Slug>, cx: &mut Context<Self>) {
        self.apply(|meta| meta.threads = threads, cx);
    }

    fn add_thread(&mut self, id: Slug, cx: &mut Context<Self>) {
        let Some(mut threads) = self.scene_meta().map(|m| m.threads.clone()) else { return };
        threads.push(id);
        self.set_threads(threads, cx);
    }

    /// Ask for a thread to add to the scene: the threads it isn't in yet.
    fn pick_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Scene(info) = &self.subject else { return };
        let available: Vec<(Slug, String)> =
            info.threads.iter().filter(|(id, _)| !info.meta.threads.contains(id)).cloned().collect();
        let items = available.iter().map(|(id, title)| PickerItem::new(title.clone()).detail(id.to_string())).collect();
        self.ask_for_thread("Add the scene to a thread…", available, items, window, cx);
    }

    /// Ask for a thread to add the scene to or take it out of, for the
    /// outline, which has no list to take one off.
    pub(crate) fn pick_threads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Scene(info) = &self.subject else { return };
        let detail = |id: &Slug| if info.meta.threads.contains(id) { "in it: take it out" } else { "add it" };
        let items = info.threads.iter().map(|(id, title)| PickerItem::new(title.clone()).detail(detail(id))).collect();
        self.ask_for_thread("The scene's threads…", info.threads.clone(), items, window, cx);
    }

    fn ask_for_thread(
        &mut self,
        ask: &'static str,
        available: Vec<(Slug, String)>,
        items: Vec<PickerItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            ask,
            items,
            "New thread",
            move |picked, _, cx| {
                let asked = this.update(cx, |this, cx| match picked {
                    Picked::Item(ix) => {
                        let Some((id, _)) = available.get(ix).cloned() else { return };
                        match this.scene_meta().map(|meta| meta.threads.clone()) {
                            Some(mut threads) if threads.contains(&id) => {
                                threads.retain(|thread| *thread != id);
                                this.set_threads(threads, cx);
                            }
                            Some(_) | None => this.add_thread(id, cx),
                        }
                    }
                    Picked::New(title) => this.create(What::Thread, title, Self::add_thread, cx),
                });
                asked.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    /// The form's Threads field: a chip per thread (opens it, or removes
    /// it), "Add…", and the threads its events put it in.
    pub(super) fn render_threads_field(&mut self, info: &SceneInfo, c: Colors, cx: &mut Context<Self>) -> Div {
        let name = |id: &Slug| info.threads.iter().find(|(t, _)| t == id).map(|(_, title)| title.clone());
        let chips = info.meta.threads.iter().enumerate().map(|(n, id)| {
            let (label, found) = match name(id) {
                Some(title) => (title, true),
                None => (format!("{id} (missing)"), false),
            };
            let (open, remove) = (id.clone(), id.clone());
            h_flex()
                .debug_selector({
                    let id = id.clone();
                    move || format!("scene-thread-{id}")
                })
                .gap_0p5()
                .pl_1()
                .rounded(px(4.))
                .border_1()
                .border_color(c.bar_track)
                .child(
                    Button::new(SharedString::from(format!("inspector-thread-{n}")))
                        .ghost()
                        .xsmall()
                        .label(label)
                        .when(!found, |this| this.text_color(c.danger))
                        .tooltip("Open the thread")
                        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                            cx.emit(InspectorEvent::Open(BinderRef::Thread(open.clone())))
                        })),
                )
                .child(
                    div().debug_selector(move || format!("scene-thread-remove-{n}")).child(
                        Button::new(SharedString::from(format!("inspector-thread-remove-{n}")))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip("Take the scene out of this thread")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                let Some(mut threads) = this.scene_meta().map(|m| m.threads.clone()) else { return };
                                threads.retain(|t| t != &remove);
                                this.set_threads(threads, cx);
                            })),
                    ),
                )
        });
        let add = div().debug_selector(|| "scene-thread-add".into()).child(
            Button::new("inspector-thread-add")
                .ghost()
                .xsmall()
                .icon(IconName::Plus)
                .label("Add…")
                .tooltip("Add to a thread, or make one")
                .on_click(cx.listener(|this, _, window, cx| this.pick_thread(window, cx))),
        );
        let inherited: Vec<String> =
            info.inherited_threads.iter().map(|id| name(id).unwrap_or_else(|| id.to_string())).collect();
        let through_events: Vec<String> =
            info.event_threads.iter().map(|id| name(id).unwrap_or_else(|| id.to_string())).collect();
        let control = v_flex()
            .gap_0p5()
            .child(h_flex().flex_wrap().gap_1().children(chips).child(add))
            .when(!inherited.is_empty(), |this| {
                this.child(div().text_xs().text_color(c.muted).child(format!("Inherited · {}", inherited.join(", "))))
            })
            .when(!through_events.is_empty(), |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(c.muted)
                        .child(format!("From events · {}", through_events.join(", "))),
                )
            });
        field("Threads", control, None, c)
    }

    // ---- A scene's story records ------------------------------------------

    /// The events the scene shows, and the records based on it; each
    /// section only when it has something.
    pub(super) fn render_scene_story(
        &mut self,
        info: &SceneInfo,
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
            out.push(self.section(Section::BasedOn, detail, c, cx, |this, cx| {
                let rows: Vec<_> = (info.based_on.iter())
                    .map(|(target, title, kind, stale)| {
                        let trailing = if *stale { format!("{kind} · stale") } else { kind.clone() };
                        let selector = format!("based-on-{}", target.id());
                        this.marked_row(selector, target.clone(), title.clone(), trailing, *stale, c, cx)
                    })
                    .collect();
                v_flex()
                    .gap_1()
                    .child(
                        div().px_1().text_xs().text_color(c.muted).child(
                            "What an agent wrote from this scene; stale ones were written before it changed.",
                        ),
                    )
                    .child(v_flex().children(rows))
                    .into_any_element()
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

    /// "Stale": the scenes that changed since the record was written, and
    /// Mark up to date.
    pub(super) fn render_stale(
        &mut self,
        target: &BinderRef,
        stale: &[StaleScene],
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if stale.is_empty() {
            return None;
        }
        let target = target.clone();
        Some(self.section(Section::Stale, Some(stale.len().to_string()), c, cx, |this, cx| {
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
                    let target = BinderRef::Scene(scene.id.clone());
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
        let header = v_flex()
            .px_1()
            .child(div().text_base().font_semibold().child(info.title.clone()))
            .child(div().text_xs().text_color(c.muted).child(byline));
        let stale = self.render_stale(&info.target, &info.stale, c, cx);
        let details = self.section(Section::Details, None, c, cx, |this, cx| {
            let mut body = v_flex().gap_1().px_1();
            for (n, (label, links)) in info.details.iter().enumerate() {
                // Links are underlined, so they need no commas between them.
                // A value longer than the column wraps inside it rather than
                // running past the panel's edge.
                let mut value = h_flex().flex_1().min_w_0().flex_wrap().gap_x_2();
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
        let referenced = self.render_referenced_by(&info.referenced_by, "Nothing refers to it yet.", c, cx);
        v_flex().gap_3().child(header).children(stale).child(details).child(referenced).into_any_element()
    }

    /// "Referenced by": grouped by reference kind, with clean labels and
    /// muted field/role details.
    pub(super) fn render_referenced_by(
        &mut self,
        references: &[(BinderRef, String, String)],
        empty: &'static str,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let detail = (!references.is_empty()).then(|| references.len().to_string());
        self.section(Section::ReferencedBy, detail, c, cx, |this, cx| {
            if references.is_empty() {
                return empty_note(empty, c);
            }
            type ReferenceRow = (usize, BinderRef, String, Option<String>);
            let mut groups: Vec<(String, Vec<ReferenceRow>)> = Vec::new();
            for (i, (target, label, how)) in references.iter().enumerate() {
                let (group, row_label, trailing) = this.classify_reference(target, label, how);
                if let Some((_, items)) = groups.iter_mut().find(|(g, _)| g == &group) {
                    items.push((i, target.clone(), row_label, trailing));
                } else {
                    groups.push((group, vec![(i, target.clone(), row_label, trailing)]));
                }
            }
            let mut body = v_flex().gap_2();
            for (title, items) in groups {
                let mut group = v_flex().child(div().px_1().text_xs().text_color(c.muted).child(title));
                for (i, target, row_label, trailing) in items {
                    group = group.child(this.link_row(format!("reference-{i}"), target, row_label, trailing, c, cx));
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
        if matches!(target, BinderRef::Scene(_))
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
            BinderRef::Scene(_) => "Scenes".to_owned(),
            BinderRef::Section(_) => "Sections".to_owned(),
            BinderRef::Event(_) => "Events".to_owned(),
            BinderRef::Fact(_) => "Facts".to_owned(),
            BinderRef::Thread(_) => "Threads".to_owned(),
            BinderRef::Finding(_) => "Findings".to_owned(),
            BinderRef::Calendar(_) => "Calendars".to_owned(),
            BinderRef::Entity(id) => self.entity_ref_group(id),
            BinderRef::Group(_)
            | BinderRef::EntityType(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Editorial(_)
            | BinderRef::Manual
            | BinderRef::Settings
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
            Some(card) => card.type_name.clone(),
            None => "Codex".to_owned(),
        }
    }
}
