//! Prepare a scoped editorial brief, manage the checks and record a
//! concern by hand. Longhand never starts a review on its own.

use std::collections::BTreeSet;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::AUTHOR_HUMAN;
use longhand_core::editorial::{Check, Evidence};
use longhand_core::finding::{FindingKind, MAX_SUMMARY};
use longhand_core::{Project, Slug};

use super::Workspace;

mod form;
use form::Draft;

actions!(workspace, [OpenEditorialChecks]);

impl Workspace {
    pub(super) fn open_checks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let scope = self.open_scene_id().map(|id| format!("scene:{id}")).into_iter().collect();
        let workspace = cx.entity().downgrade();
        let panel = cx.new(|cx| {
            if let Some(ws) = workspace.upgrade() {
                cx.observe(&ws, |_, _, cx| cx.notify()).detach();
            }
            Checks { workspace, scope, selected: BTreeSet::new(), draft: None, message: String::new() }
        });
        window.open_dialog(cx, move |dialog, window, _| {
            let size = window.viewport_size();
            let panel = panel.clone();
            let cancel = panel.clone();
            dialog.title("Editorial checks")
                .w((size.width - px(46.)).min(px(940.)))
                .overlay_closable(false)
                .close_button(false)
                .on_ok(|_, _, cx| { cx.propagate(); false })
                .on_cancel(move |_, _, cx| cancel.update(cx, |this, cx| {
                    if this.draft.is_none() { return true; }
                    this.message = "Save or cancel the check before closing.".into();
                    cx.notify();
                    false
                }))
                .child(div().h(size.height * 0.66).child(panel))
        });
    }

    fn note_concern(&mut self, check: Check, window: &mut Window, cx: &mut Context<Self>) {
        let Some((scene, range, quote)) = self.selected_passage("Select the passage to flag first.", cx) else { return };
        let title = format!("Finding · {}", check.name);
        let detail = format!("What concerns you about “{}”?", crate::editor::annotations::excerpt(&quote, 110));
        self.prompt_text(title, detail, String::new(), "Add finding", move |ws, summary, _, cx| {
            if summary.trim().is_empty() || summary.chars().count() > MAX_SUMMARY {
                return Err(format!("Enter a summary up to {MAX_SUMMARY} characters."));
            }
            ws.still_there(&scene, &range, &quote)?;
            if ws.project.editorial_checks().get(&check.id) != Some(&check) {
                return Err("This check changed. Review it before adding a finding.".into());
            }
            let passage = (scene.clone(), range.clone(), String::new());
            let review = Evidence { check: Some(check.id.clone()), ..Default::default() };
            ws.project.create_review_finding(FindingKind::Other, &summary, AUTHOR_HUMAN, &[passage], Vec::new(), review)
                .map_err(|e| e.to_string())?;
            ws.findings_changed(cx);
            Ok(())
        }, window, cx);
    }
}

struct Checks {
    workspace: WeakEntity<Workspace>,
    selected: BTreeSet<Slug>,
    scope: BTreeSet<String>,
    draft: Option<Draft>,
    message: String,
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
        if let Ok(check) = check && ws.read(cx).open_scene_id().is_some_and(|id| scenes.contains(id)) {
            window.close_dialog(cx);
            ws.update(cx, |ws, cx| ws.note_concern(check, window, cx));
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
                    if key == "all" { this.scope.clear(); }
                    this.scope.remove("all");
                    this.scope.insert(key.clone());
                } else {
                    this.scope.remove(&key);
                }
                this.message.clear();
                cx.notify();
            })).into_any_element()
    }

    fn targets(&self, ws: &Workspace, cx: &Context<Self>) -> Div {
        let project = &ws.project;
        let mut targets = vec![self.target(0, "all".into(), "Whole project".into(), cx)];
        if let Some(scene) = ws.open_scene_id() {
            targets.push(self.target(1, format!("scene:{scene}"), format!("Current · {}", ws.scene_title(scene)), cx));
        }
        for section in &project.structure.sections {
            let level = if project.manuscript(&section.id).is_some() { "Book" } else { section.level.as_str() };
            targets.push(self.target(targets.len(), format!("section:{}", section.id),
                format!("{level} · {}", section.title), cx));
            for id in &section.scenes {
                targets.push(self.target(targets.len(), format!("scene:{id}"), format!("    {}", ws.scene_title(id)), cx));
            }
        }
        for id in project.unplaced_scenes() {
            targets.push(self.target(targets.len(), format!("scene:{id}"), format!("Unplaced · {}", ws.scene_title(id)), cx));
        }
        v_flex().flex_1().h_full().min_w_0().gap_2()
            .child(div().font_semibold().child("Scenes, sections or books"))
            .child(v_flex().id("check-scope").flex_1().min_h_0().gap_1p5().overflow_y_scroll().children(targets))
    }

    fn row(&self, ix: usize, check: &Check, cx: &Context<Self>) -> Div {
        let id = check.id.clone();
        let edit = check.clone();
        let duplicate = check.clone();
        let copy = check.text.clone();
        let title = if check.enabled { check.name.clone() } else { format!("{} (disabled)", check.name) };
        let label = Checkbox::new(("check-choice", ix)).checked(self.selected.contains(&id))
            .disabled(!check.enabled).label(title).on_click(cx.listener(move |this, checked: &bool, _, cx| {
                if *checked { this.selected.insert(id.clone()); } else { this.selected.remove(&id); }
                this.message.clear();
                cx.notify();
            }));
        v_flex().gap_1().pb_2().border_b_1().border_color(cx.theme().border)
            .child(div().debug_selector(move || format!("check-choice-{ix}")).child(label))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(check.id.to_string()))
            .child(div().text_sm().child(check.instructions().trim().to_owned()))
            .child(h_flex().gap_1().flex_wrap()
                .child(Button::new(("check-edit", ix)).small().outline().label("Edit")
                    .on_click(cx.listener(move |this, _, w, cx| this.edit(Some(edit.clone()), true, w, cx))))
                .child(Button::new(("check-duplicate", ix)).small().ghost().label("Duplicate")
                    .on_click(cx.listener(move |this, _, w, cx| this.edit(Some(duplicate.clone()), false, w, cx))))
                .child(Button::new(("check-copy", ix)).small().ghost().label("Copy check")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                        this.message = "Copied. Open Editorial › Checks in another project and choose Paste check.".into();
                        cx.notify();
                    }))))
    }

    fn questions(&self, project: &Project, cx: &Context<Self>) -> Div {
        let mut rows = v_flex().id("check-rows").flex_1().min_h_0().gap_2().overflow_y_scroll();
        if project.editorial_checks().is_empty() {
            rows = rows.child("Create a question or start with an example. Select checks and scenes to share a brief.");
        }
        for (ix, check) in project.editorial_checks().values().enumerate() {
            rows = rows.child(self.row(ix, check, cx));
        }
        v_flex().flex_1().h_full().min_w_0().gap_2()
            .child(h_flex().gap_1().flex_wrap()
                .child(div().debug_selector(|| "check-new".into()).child(
                    Button::new("check-new").small().outline().label("New check")
                        .on_click(cx.listener(|this, _, w, cx| this.edit(None, false, w, cx)))))
                .child(div().debug_selector(|| "check-paste".into()).child(
                    Button::new("check-paste").small().ghost().label("Paste check")
                        .on_click(cx.listener(Self::paste)))))
            .child(rows)
            .child(self.examples(cx))
    }
}

impl Render for Checks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(ws) = self.workspace.upgrade() else { return div() };
        let ws = ws.read(cx);
        let body = if let Some(draft) = &self.draft {
            self.form(draft, cx)
        } else {
            let summary = ws.project.review_scope(&self.scope()).map(|ids| ws.project.review_summary(&ids))
                .unwrap_or_else(|e| e.to_string());
            v_flex().size_full().gap_2()
                .child(h_flex().flex_1().min_h_0().gap_5().child(self.questions(&ws.project, cx)).child(self.targets(ws, cx)))
                .child(div().text_sm().font_semibold().child(summary))
                .child(div().text_xs().child("The brief includes standing instructions and the style sheet. Nothing is sent."))
                .child(h_flex().gap_2().flex_wrap()
                    .child(Button::new("checks-close").small().ghost().label("Close").on_click(|_, window, cx| window.close_dialog(cx)))
                    .child(div().flex_1())
                    .child(div().debug_selector(|| "check-finding".into()).child(
                        Button::new("check-finding").small().outline().label("Add finding from selection…")
                            .disabled(self.selected.len() != 1).on_click(cx.listener(Self::finding))))
                    .child(div().debug_selector(|| "copy-brief".into()).child(
                        Button::new("copy-brief").small().primary().label("Copy brief")
                            .disabled(self.selected.is_empty() || self.scope.is_empty()).on_click(cx.listener(Self::copy_brief)))))
        };
        v_flex().size_full().gap_2().child(div().flex_1().min_h_0().child(body))
            .when(!self.message.is_empty(), |panel| panel.child(div().text_sm().child(self.message.clone())))
    }
}
