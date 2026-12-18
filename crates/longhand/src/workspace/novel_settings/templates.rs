//! Templates in Project settings. Definitions are shared by all books,
//! while availability and the default follow the footer's selection.

use std::cell::Cell;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::SelectState;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::templates::{Heading, Kind, Template};
use longhand_core::{Project, Slug};

use super::super::{Workspace, templates::marker_label};
use crate::export::BookChoice;
use crate::picker::{Picker, PickerItem};

mod form;

use form::{TemplateEditor, template_summary};

pub(in crate::workspace) struct Page {
    workspace: WeakEntity<Workspace>,
    books: Entity<SelectState<Vec<BookChoice>>>,
    error: Option<String>,
}

impl Page {
    pub(super) fn new(
        workspace: WeakEntity<Workspace>,
        books: Entity<SelectState<Vec<BookChoice>>>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&books, |_, _, cx| cx.notify()).detach();
        Self { workspace, books, error: None }
    }

    fn book(&self, cx: &App) -> Option<Slug> {
        self.books.read(cx).selected_value().cloned().flatten()
    }

    fn edit(&mut self, kind: Kind, original: Option<Template>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let title = if let Some(orig) = &original {
            format!("Edit template — {}", orig.name)
        } else if kind == Kind::Chapter {
            format!("New {} template", ws.read(cx).project.levels().chapter_level().lower())
        } else {
            "New scene template".to_owned()
        };
        let book = self.book(cx);
        let new = original.is_none();
        let editor = cx.new(|cx| TemplateEditor::new(self.workspace.clone(), book, kind, original, window, cx));
        let editor_for_dialog = editor.clone();
        let page = cx.entity().downgrade();
        let first = Cell::new(true);
        self.error = None;
        let dialog_id = window.open_dialog(cx, move |dialog, window, cx| {
            let editor = editor_for_dialog.clone();
            if first.replace(false) {
                editor.update(cx, |ed, cx| ed.focus(window, cx));
            }
            let max_h = (window.viewport_size().height * 0.72).min(px(580.));
            let (page_ok, editor_ok) = (page.clone(), editor.clone());
            let mut footer = DialogFooter::new().child(
                DialogClose::new()
                    .trigger(|button| button.debug_selector(|| "cancel-template".into()).label("Cancel")),
            );
            if new {
                let (page_only, editor_only) = (page.clone(), editor.clone());
                footer = footer.child(
                    Button::new("use-only")
                        .debug_selector(|| "use-only-template".into())
                        .outline()
                        .label("Use only this")
                        .on_click(move |_, window, cx| {
                            let dialog_id = editor_only.read(cx).dialog;
                            match save_template(&page_only, &editor_only, true, cx) {
                                Ok(()) => {
                                    if let Some(id) = dialog_id {
                                        window.close_dialog_by_id(id, cx);
                                    }
                                }
                                Err(e) => editor_only.update(cx, |ed, cx| ed.set_error(Some(e), cx)),
                            }
                        }),
                );
            }
            footer = footer.child(
                DialogAction::new().child(
                    Button::new("save-template")
                        .debug_selector(|| "save-template".into())
                        .primary()
                        .label(if new { "Keep both" } else { "Save" }),
                ),
            );
            dialog
                .title(title.clone())
                .w(px(560.))
                .child(
                    div()
                        .debug_selector(|| "template-editor-modal".into())
                        .max_h(max_h)
                        .pr_3()
                        .child(editor.clone())
                        .overflow_y_scrollbar()
                        .id("template-editor-scroll"),
                )
                .footer(footer)
                .on_ok(move |_, _, cx| match save_template(&page_ok, &editor_ok, false, cx) {
                    Ok(()) => true,
                    Err(e) => {
                        editor_ok.update(cx, |ed, cx| ed.set_error(Some(e), cx));
                        false
                    }
                })
        });
        editor.update(cx, |ed, _| ed.dialog = Some(dialog_id));
    }

    fn apply_change(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Project) -> longhand_core::Result<()>,
    ) -> Result<(), String> {
        let ws = self.workspace.upgrade().ok_or("Project closed.")?;
        ws.update(cx, |ws, cx| {
            ws.save_both(cx)?;
            change(&mut ws.project).map_err(|e| e.to_string())?;
            ws.structure_changed(cx);
            ws.refresh_styles(cx);
            Ok::<(), String>(())
        })?;
        self.error = None;
        cx.notify();
        Ok(())
    }

    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Project) -> longhand_core::Result<()>) {
        self.error = self.apply_change(cx, change).err();
        cx.notify();
    }

    fn save_from_editor(
        &mut self,
        kind: Kind,
        original: Option<Template>,
        mut t: Template,
        use_marker: bool,
        only: bool,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if t.name.is_empty()
            || (t.heading == Heading::Custom && t.custom.trim().is_empty())
            || (use_marker && t.marker.as_deref() == Some(""))
        {
            return Err("Enter a name and fill in the selected text fields.".into());
        }
        let book = self.book(cx);
        self.apply_change(cx, move |p| {
            let templates = &p.manifest.templates;
            let mut offer = p.template_offer(kind, book.as_ref()).to_vec();
            if let Some(old) = original {
                if templates.find(kind, &old.id) != Some(&old) {
                    return Err(longhand_core::Error::Invalid(
                        "This template changed. Reopen it to see the changes.".into(),
                    ));
                }
            } else {
                let base = Slug::from_title(&t.name).unwrap_or_else(|| t.id.clone());
                t.id = Slug::unique(base, |id| templates.find(kind, id).is_some());
                if only {
                    offer = vec![t.id.clone()];
                } else if !offer.is_empty() || book.is_some() {
                    offer = p.editable_offer(kind, book.as_ref());
                    offer.push(t.id.clone());
                }
            }
            p.save_template(kind, Some(t), book.as_ref(), offer)
        })
    }

    fn offer(&mut self, kind: Kind, id: Option<&Slug>, first: bool, cx: &mut Context<Self>) {
        let book = self.book(cx);
        self.change(cx, |p| {
            let mut ids = Vec::new();
            if let Some(id) = id {
                ids = p.editable_offer(kind, book.as_ref());
                let offered = ids.contains(id);
                ids.retain(|key| key != id);
                if first {
                    ids.insert(0, id.clone());
                } else if !offered {
                    ids.push(id.clone());
                }
            }
            p.save_template(kind, None, book.as_ref(), ids)
        });
    }

    fn remove(&mut self, kind: Kind, t: &Template, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let project = &ws.read(cx).project;
        let uses = project.template_uses(kind, &t.id);
        let (ids, items): (Vec<_>, Vec<_>) = project
            .manifest
            .templates
            .list(kind)
            .iter()
            .filter(|other| other.id != t.id)
            .map(|other| (other.id.clone(), PickerItem::new(other.name.clone())))
            .unzip();
        let this = cx.entity().downgrade();
        let old = t.id.clone();
        let heading = format!("Replace “{}” across the project · {} uses", t.name, uses.len());
        let labels = if uses.is_empty() { "No current uses.".to_owned() } else { uses.join(" · ") };
        let choices = ids;
        let names: Vec<_> = items.iter().map(|i| i.label.clone()).collect();
        Picker::open(
            "Choose a replacement template",
            items,
            move |ix, window, cx| {
                let Some((id, name)) = choices.get(ix).zip(names.get(ix)) else { return };
                let description = format!("Replace with “{name}” and remove the old template? {labels}");
                let new = id.clone();
                window.open_alert_dialog(cx, move |alert, _, _| {
                    let (this, old, new, uses) = (this.clone(), old.clone(), new.clone(), uses.clone());
                    alert
                        .confirm()
                        .title(heading.clone())
                        .description(
                            div()
                                .max_h(px(220.))
                                .pr_3()
                                .child(description.clone())
                                .overflow_y_scrollbar()
                                .id("template-uses"),
                        )
                        .ok_text("Replace and remove")
                        .on_ok(move |_, _, cx| {
                            this.update(cx, |this, cx| {
                                this.change(cx, |p| {
                                    if p.template_uses(kind, &old) != uses {
                                        return Err(longhand_core::Error::Invalid(
                                            "Template uses changed. Check them again.".into(),
                                        ));
                                    }
                                    p.replace_template(kind, &old, &new)
                                })
                            })
                            .ok(); // the dialog's window closed
                            true
                        })
                });
            },
            window,
            cx,
        );
    }

    fn list(&self, kind: Kind, project: &Project, cx: &Context<Self>) -> Div {
        let book = self.book(cx);
        let available = project.templates(kind, book.as_ref());
        let templates = &project.manifest.templates;
        let custom = !project.template_offer(kind, book.as_ref()).is_empty();
        let word = kind.label();
        let button = |action: &str, title: &str| {
            Button::new(SharedString::from(format!("{word}-{action}"))).xsmall().outline().label(title.to_owned())
        };
        let heading = match kind {
            Kind::Chapter => project.levels().chapter_level().name.clone(),
            Kind::Scene => "Scene".to_owned(),
        };
        let mut list = v_flex().gap_2().pt_3().child(
            h_flex()
                .gap_2()
                .child(div().font_semibold().child(heading))
                .child(
                    button("add", "Add template")
                        .debug_selector(move || format!("add-{word}-template"))
                        .on_click(cx.listener(move |this, _, w, cx| this.edit(kind, None, w, cx))),
                )
                .when(custom, |row| {
                    row.child(
                        button("reset", if book.is_some() { "Use project choices" } else { "Offer all" })
                            .on_click(cx.listener(move |this, _, _, cx| this.offer(kind, None, false, cx))),
                    )
                }),
        );
        for t in templates.list(kind) {
            let first = available.first().is_some_and(|a| a.id == t.id);
            let visible = available.contains(&t);
            let (edit, remove, toggle, default) = (t.clone(), t.clone(), t.id.clone(), t.id.clone());
            let edit_selector = format!("{word}-edit-{}", t.id);
            let status = if visible { "Offered" } else { "Offer" };
            let label = if first { "Default" } else { "Set default" };
            let summary = template_summary(t, kind, &self.workspace, book.as_ref(), project, cx);
            list = list.child(
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_1()
                            .flex_wrap()
                            .child(div().flex_1().min_w_0().truncate().text_sm().child(t.name.clone()))
                            .child(
                                button(&format!("offer-{}", t.id), status)
                                    .selected(visible)
                                    .disabled(visible && available.len() == 1)
                                    .on_click(
                                        cx.listener(move |this, _, _, cx| this.offer(kind, Some(&toggle), false, cx)),
                                    ),
                            )
                            .child(button(&format!("default-{}", t.id), label).disabled(first).on_click(
                                cx.listener(move |this, _, _, cx| this.offer(kind, Some(&default), true, cx)),
                            ))
                            .child(
                                button(&format!("edit-{}", t.id), "Edit")
                                    .debug_selector(move || edit_selector)
                                    .on_click(
                                        cx.listener(move |this, _, w, cx| this.edit(kind, Some(edit.clone()), w, cx)),
                                    ),
                            )
                            .child(
                                button(&format!("remove-{}", t.id), "Remove…")
                                    .disabled(templates.list(kind).len() < 2)
                                    .on_click(cx.listener(move |this, _, w, cx| this.remove(kind, &remove, w, cx))),
                            ),
                    )
                    .child(div().text_xs().text_color(cx.theme().muted_foreground).child(summary)),
            );
        }
        list
    }
}

fn save_template(
    page: &WeakEntity<Page>,
    editor: &Entity<TemplateEditor>,
    only: bool,
    cx: &mut App,
) -> Result<(), String> {
    let (kind, original, value, use_marker) =
        editor.read_with(cx, |ed, cx| (ed.kind, ed.original.clone(), ed.value(cx), ed.use_marker));
    match page.update(cx, |page, cx| page.save_from_editor(kind, original, value, use_marker, only, cx)) {
        Ok(res) => res,
        Err(_) => Ok(()),
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(ws) = self.workspace.upgrade() else { return v_flex() };
        let project = &ws.read(cx).project;
        v_flex()
            .gap_2()
            .child(self.list(Kind::Chapter, project, cx))
            .child(self.list(Kind::Scene, project, cx))
            .children(self.error.clone().map(|msg| div().text_sm().text_color(cx.theme().warning).child(msg)))
    }
}
