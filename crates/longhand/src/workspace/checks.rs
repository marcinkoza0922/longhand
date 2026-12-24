//! Prepare a scoped editorial brief, manage the checks and record a
//! concern by hand. Longhand never starts a review on its own.

use std::collections::BTreeSet;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::AUTHOR_HUMAN;
use longhand_core::editorial::{Check, Evidence};
use longhand_core::finding::{FindingKind, MAX_SUMMARY};
use longhand_core::{Project, Slug};

use super::{Doc, Workspace};

mod form;
use form::Draft;

actions!(workspace, [OpenEditorialChecks]);

#[derive(Clone)]
struct Passage {
    scene: Slug,
    range: std::ops::Range<usize>,
    quote: String,
}

impl Passage {
    fn validate(&self, ws: &Workspace, cx: &App) -> Result<(), String> {
        ws.still_there(&self.scene, &self.range, &self.quote)?;
        for open in ws.panes().filter_map(|p| p.open.as_ref()) {
            if open.scene_id() == Some(&self.scene)
                && let Doc::Scene(editor) = &open.doc
                && editor.read(cx).text(cx).get(self.range.clone()) != Some(&self.quote)
            {
                return Err("The selected passage changed. Select the new text and reopen Checks.".into());
            }
        }
        Ok(())
    }
}

impl Workspace {
    pub(super) fn checks_view(&self, cx: &mut Context<Self>) -> Entity<Checks> {
        let source = self.panes().filter_map(|p| p.open.as_ref()).find(|o| o.scene_id().is_some());
        let current = self.editorial_source(cx);
        let passage = source.and_then(|o| {
            let Doc::Scene(editor) = &o.doc else { return None };
            if o.scene_id() != current.as_ref() {
                return None;
            }
            let range = editor.read(cx).selection(cx);
            if range.is_empty() {
                return None;
            }
            let quote = editor.read(cx).text(cx).get(range.clone())?.to_owned();
            Some(Passage { scene: current.clone()?, range, quote })
        });
        let scope = current.iter().map(|id| format!("scene:{id}")).collect();
        let ws = cx.entity();
        let checks = cx.new(|cx| {
            cx.observe(&ws, |_, _, cx| cx.notify()).detach();
            Checks {
                workspace: ws.downgrade(),
                scope,
                current,
                passage,
                selected: BTreeSet::new(),
                draft: None,
                message: String::new(),
                focus: cx.focus_handle(),
                narrow: false,
                show_scope: false,
            }
        });
        // During session restore the lead document opens before its neighbour.
        let view = checks.clone();
        cx.defer(move |cx| {
            if view.read(cx).current.is_none()
                && let Some(id) = ws.read(cx).editorial_source(cx)
            {
                view.update(cx, |v, cx| {
                    v.scope.insert(format!("scene:{id}"));
                    v.current = Some(id);
                    cx.notify();
                });
            }
        });
        checks
    }

    fn note_concern(&mut self, check: Check, source: Passage, window: &mut Window, cx: &mut Context<Self>) {
        let title = format!("Finding · {}", check.name);
        let detail = format!("What concerns you about “{}”?", crate::editor::annotations::excerpt(&source.quote, 110));
        self.prompt_text(
            title,
            detail,
            String::new(),
            "Add finding",
            move |ws, summary, window, cx| {
                if summary.trim().is_empty() || summary.chars().count() > MAX_SUMMARY {
                    return Err(format!("Enter a summary up to {MAX_SUMMARY} characters."));
                }
                ws.refresh_from_disk(window, cx);
                source.validate(ws, cx)?;
                if ws.project.editorial_checks().get(&check.id) != Some(&check) {
                    return Err("This check changed. Review it before adding a finding.".into());
                }
                let passage = (source.scene.clone(), source.range.clone(), String::new());
                let review = Evidence { check: Some(check.id.clone()), ..Default::default() };
                ws.project
                    .create_review_finding(FindingKind::Other, &summary, AUTHOR_HUMAN, &[passage], Vec::new(), review)
                    .map_err(|e| e.to_string())?;
                ws.findings_changed(cx);
                Ok(())
            },
            window,
            cx,
        );
    }
}

pub(super) struct Checks {
    workspace: WeakEntity<Workspace>,
    focus: FocusHandle,
    current: Option<Slug>,
    passage: Option<Passage>,
    selected: BTreeSet<Slug>,
    scope: BTreeSet<String>,
    draft: Option<Draft>,
    message: String,
    narrow: bool,
    show_scope: bool,
}

impl Checks {
    fn scope(&self) -> String {
        self.scope.iter().cloned().collect::<Vec<_>>().join(", ")
    }

    fn ids(&self) -> String {
        self.selected.iter().map(Slug::as_str).collect::<Vec<_>>().join(", ")
    }

    fn copy_brief(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        self.message = match ws.read(cx).project.editorial_brief(&self.ids(), &self.scope()) {
            Ok(brief) => {
                cx.write_to_clipboard(ClipboardItem::new_string(brief.text));
                format!("Copied the brief · {}", brief.summary)
            }
            Err(error) => error.to_string(),
        };
        cx.notify();
    }

    fn finding(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.first().filter(|_| self.selected.len() == 1) else { return };
        let Some(ws) = self.workspace.upgrade() else { return };
        let project = &ws.read(cx).project;
        let check = project.enabled_check(id).cloned();
        let scenes = project.review_scope(&self.scope()).unwrap_or_default();
        if let Ok(check) = check
            && let Some(passage) = self.passage.clone().filter(|p| scenes.contains(&p.scene))
        {
            if let Err(error) = passage.validate(ws.read(cx), cx) {
                self.message = error;
                return cx.notify();
            }
            ws.update(cx, |ws, cx| ws.note_concern(check, passage, window, cx));
        } else {
            self.message = "Select one enabled check and include the open scene in the scope.".into();
            cx.notify();
        }
    }

    fn target(&self, ix: usize, key: String, title: String, cx: &Context<Self>) -> AnyElement {
        Checkbox::new(("review-scope", ix))
            .checked(self.scope.contains(&key))
            .label(title)
            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                if *checked {
                    if key == "all" {
                        this.scope.clear();
                    }
                    this.scope.remove("all");
                    this.scope.insert(key.clone());
                } else {
                    this.scope.remove(&key);
                }
                this.message.clear();
                cx.notify();
            }))
            .into_any_element()
    }

    fn targets(&self, ws: &Workspace, cx: &Context<Self>) -> Div {
        let project = &ws.project;
        let mut targets = vec![self.target(0, "all".into(), "Whole project".into(), cx)];
        let name = |id: &Slug| {
            if self.current.as_ref() == Some(id) {
                format!("Current · {}", ws.scene_label(id))
            } else {
                ws.scene_label(id)
            }
        };
        for section in &project.structure.sections {
            let level = if project.manuscript(&section.id).is_some() { "Book" } else { section.level.as_str() };
            targets.push(self.target(
                targets.len(),
                format!("section:{}", section.id),
                format!("{level} · {}", section.title),
                cx,
            ));
            for id in &section.scenes {
                targets.push(self.target(targets.len(), format!("scene:{id}"), format!("    {}", name(id)), cx));
            }
        }
        for id in project.unplaced_scenes() {
            targets.push(self.target(targets.len(), format!("scene:{id}"), format!("Unplaced · {}", name(id)), cx));
        }
        v_flex()
            .flex_1()
            .h_full()
            .min_w_0()
            .gap_2()
            .child(div().font_semibold().child("Scenes, sections or books"))
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .gap_1p5()
                    .pr_3()
                    .children(targets)
                    .overflow_y_scrollbar()
                    .id("check-scope"),
            )
    }

    fn row(&self, ix: usize, check: &Check, cx: &Context<Self>) -> Div {
        let id = check.id.clone();
        let edit = check.clone();
        let duplicate = check.clone();
        let copy = check.text.clone();
        let title = if check.enabled { check.name.clone() } else { format!("{} (disabled)", check.name) };
        let label = Checkbox::new(("check-choice", ix))
            .checked(self.selected.contains(&id))
            .disabled(!check.enabled)
            .label(title)
            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                if *checked {
                    this.selected.insert(id.clone());
                } else {
                    this.selected.remove(&id);
                }
                this.message.clear();
                cx.notify();
            }));
        v_flex()
            .gap_1()
            .pb_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().debug_selector(move || format!("check-choice-{ix}")).child(label))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(check.id.to_string()))
            .child(div().text_sm().child(check.instructions().trim().to_owned()))
            .child(
                h_flex()
                    .gap_1()
                    .flex_wrap()
                    .child(
                        Button::new(("check-edit", ix))
                            .small()
                            .outline()
                            .label("Edit")
                            .on_click(cx.listener(move |this, _, w, cx| this.edit(Some(edit.clone()), true, w, cx))),
                    )
                    .child(
                        Button::new(("check-duplicate", ix)).small().ghost().label("Duplicate").on_click(
                            cx.listener(move |this, _, w, cx| this.edit(Some(duplicate.clone()), false, w, cx)),
                        ),
                    )
                    .child(Button::new(("check-copy", ix)).small().ghost().label("Copy check").on_click(cx.listener(
                        move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                            this.message =
                                "Copied. Open Editorial › Checks in another project and choose Paste check.".into();
                            cx.notify();
                        },
                    ))),
            )
    }

    fn questions(&self, project: &Project, cx: &Context<Self>) -> Div {
        let mut rows = v_flex().flex_1().min_h_0().gap_2().pr_3();
        if project.editorial_checks().is_empty() {
            rows = rows.child("Create a question or start with an example. Select checks and scenes to share a brief.");
        }
        for (ix, check) in project.editorial_checks().values().enumerate() {
            rows = rows.child(self.row(ix, check, cx));
        }
        v_flex()
            .flex_1()
            .h_full()
            .min_w_0()
            .gap_2()
            .child(
                h_flex()
                    .gap_1()
                    .flex_wrap()
                    .child(
                        div().debug_selector(|| "check-new".into()).child(
                            Button::new("check-new")
                                .small()
                                .outline()
                                .label("New check")
                                .on_click(cx.listener(|this, _, w, cx| this.edit(None, false, w, cx))),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "check-paste".into()).child(
                            Button::new("check-paste")
                                .small()
                                .ghost()
                                .label("Paste check")
                                .on_click(cx.listener(Self::paste)),
                        ),
                    ),
            )
            .child(rows.overflow_y_scrollbar().id("check-rows"))
            .child(self.examples(cx))
    }

    fn choices(&self, ws: &Workspace, cx: &Context<Self>) -> Div {
        let mut page = v_flex().flex_1().min_h_0().gap_2();
        if self.narrow {
            let mut tabs = h_flex().gap_1();
            for (scope, label) in [(false, "Questions"), (true, "Scope")] {
                let tab = Button::new(label)
                    .small()
                    .label(label)
                    .when(self.show_scope == scope, |b| b.primary())
                    .when(self.show_scope != scope, |b| b.ghost())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.show_scope = scope;
                        cx.notify();
                    }));
                tabs = tabs.child(tab);
            }
            page = page.child(tabs);
        }
        page.child(
            h_flex()
                .flex_1()
                .min_h_0()
                .gap_5()
                .when(!self.narrow || !self.show_scope, |row| row.child(self.questions(&ws.project, cx)))
                .when(!self.narrow || self.show_scope, |row| row.child(self.targets(ws, cx))),
        )
    }
}

impl Focusable for Checks {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Checks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(ws) = self.workspace.upgrade() else { return div() };
        let ws = ws.read(cx);
        let body = if let Some(draft) = &self.draft {
            self.form(draft, cx)
        } else {
            let summary = ws
                .project
                .review_scope(&self.scope())
                .map(|ids| {
                    if let [scene] = ids.as_slice() {
                        format!("{} · {}", ws.project.review_summary(&ids), ws.scene_label(scene))
                    } else {
                        ws.project.review_summary(&ids)
                    }
                })
                .unwrap_or_else(|e| {
                    if self.scope.is_empty() { "Choose a scope for the review.".into() } else { e.to_string() }
                });
            v_flex()
                .size_full()
                .gap_2()
                .child(self.choices(ws, cx))
                .child(div().text_sm().font_semibold().child(summary))
                .child(div().text_xs().child("The brief includes saved guidance. Nothing is sent."))
                .when_some(self.passage.as_ref(), |panel, p| {
                    panel.child(div().text_sm().child(p.validate(ws, cx).map_or_else(
                        |error| error,
                        |()| {
                            format!(
                                "{} · “{}”",
                                ws.scene_label(&p.scene),
                                crate::editor::annotations::excerpt(&p.quote, 64)
                            )
                        },
                    )))
                })
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(div().flex_1())
                        .child(
                            div().debug_selector(|| "check-finding".into()).child(
                                Button::new("check-finding")
                                    .small()
                                    .outline()
                                    .label(if self.narrow { "New finding…" } else { "New finding from selection…" })
                                    .tooltip("Select a passage in a scene before opening Checks")
                                    .disabled(self.selected.len() != 1 || self.passage.is_none())
                                    .on_click(cx.listener(Self::finding)),
                            ),
                        )
                        .child(
                            div().debug_selector(|| "copy-brief".into()).child(
                                Button::new("copy-brief")
                                    .small()
                                    .primary()
                                    .label("Copy brief")
                                    .disabled(self.selected.is_empty() || self.scope.is_empty())
                                    .on_click(cx.listener(Self::copy_brief)),
                            ),
                        ),
                )
        };
        let (view, narrow) = (cx.entity().downgrade(), self.narrow);
        let measure = canvas(
            move |bounds, _, cx| {
                let compact = bounds.size.width < px(500.);
                if compact != narrow {
                    cx.defer(move |cx| {
                        // The pane may have closed before its next frame.
                        view.update(cx, |v, cx| {
                            v.narrow = compact;
                            cx.notify();
                        })
                        .ok();
                    });
                }
            },
            |_, (), _, _| (),
        );
        v_flex()
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .gap_2()
            .child(measure.absolute().size_full())
            .child(div().flex_1().min_h_0().child(body))
            .when(!self.message.is_empty(), |panel| panel.child(div().text_sm().child(self.message.clone())))
    }
}
