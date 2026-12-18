//! Editing, duplication and clipboard transfer of a single check.
//! A colliding import is shown beside the existing text and gets a
//! fresh ID. It cannot overwrite the existing file.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::editorial::Check;

use super::Checks;
use crate::workspace::editorial::Dirty;

const EXAMPLES: &[(&str, &str)] = &[
    (
        "Earth references",
        "Flag names or expressions that depend on Earth’s geography or history, such as “a Trojan horse”. Ignore dialogue in the traveller’s journal and places established in the Codex.",
    ),
    (
        "Voice",
        "Flag phrases that depart from this character’s usual register. Cite examples of their ordinary speech. Allow deliberate mimicry and quoted dialogue.",
    ),
    (
        "Science",
        "Identify factual claims in conflict with the established setting. Record sources consulted and say what remains uncertain. Respect fictional premises.",
    ),
];

pub(super) struct Draft {
    source: Option<Check>,
    editing: bool,
    name: Entity<InputState>,
    body: Entity<TextareaState>,
    id: Option<Slug>,
    existing: Option<Check>,
    enabled: bool,
    confirm_delete: bool,
}

impl Checks {
    pub(super) fn examples(&self, cx: &Context<Self>) -> Div {
        let mut examples = h_flex().gap_1().flex_wrap().child("Examples");
        for (ix, &(name, body)) in EXAMPLES.iter().enumerate() {
            let button = Button::new(("check-example", ix)).small().outline().label(name).on_click(cx.listener(
                move |this, _, window, cx| {
                    let Some(id) = Slug::from_title(name) else { return };
                    match Check::compose(None, id, name, true, body) {
                        Ok(check) => this.edit(Some(check), false, window, cx),
                        Err(e) => {
                            this.message = e.to_string();
                            cx.notify();
                        }
                    }
                },
            ));
            examples = examples.child(div().debug_selector(move || format!("check-example-{ix}")).child(button));
        }
        examples
    }

    pub(super) fn paste(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
        match Check::parse(&text) {
            Ok(check) => self.edit(Some(check), false, window, cx),
            Err(e) => {
                self.message = format!("Cannot paste this check. {e}");
                cx.notify();
            }
        }
    }

    pub(super) fn edit(&mut self, source: Option<Check>, editing: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let project = &ws.read(cx).project;
        let id = source.as_ref().map(|c| if editing { c.id.clone() } else { project.fresh_check_id(c.id.clone()) });
        let existing =
            source.as_ref().filter(|_| !editing).and_then(|c| project.editorial_checks().get(&c.id)).cloned();
        let enabled = source.as_ref().is_none_or(|c| c.enabled);
        let name = source.as_ref().map(|c| c.name.clone()).unwrap_or_default();
        let body = source.as_ref().map(|c| c.instructions().to_owned()).unwrap_or_default();
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name").default_value(name));
        let body = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(10)
                .placeholder("What to check, examples and exceptions…")
                .default_value(body)
        });
        name.read(cx).focus_handle(cx).focus(window, cx);
        self.draft = Some(Draft { source, editing, name, body, id, existing, enabled, confirm_delete: false });
        cx.emit(Dirty(true));
        self.message.clear();
        cx.notify();
    }

    pub(in crate::workspace) fn save(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(draft) = &self.draft else { return true };
        let Some(ws) = self.workspace.upgrade() else { return false };
        let name = draft.name.read(cx).value();
        let id = draft.id.clone().or_else(|| Slug::from_title(&name).map(|id| ws.read(cx).project.fresh_check_id(id)));
        let Some(id) = id else {
            self.message = "Give this check a name with letters or digits.".into();
            cx.notify();
            return false;
        };
        let before = draft.source.as_ref().filter(|_| draft.editing);
        let check =
            Check::compose(draft.source.as_ref(), id.clone(), &name, draft.enabled, &draft.body.read(cx).value());
        let result = check.and_then(|check| {
            ws.update(cx, |ws, cx| {
                ws.project.save_check(before, &check)?;
                ws.findings_changed(cx);
                Ok(())
            })
        });
        match result {
            Ok(()) => {
                if draft.enabled {
                    self.selected.insert(id);
                } else {
                    self.selected.remove(&id);
                }
                self.draft = None;
                cx.emit(Dirty(false));
                self.message = "Check saved.".into();
            }
            Err(error) => self.message = error.to_string(),
        }
        cx.notify();
        self.draft.is_none()
    }

    fn delete(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.draft else { return };
        let Some(check) = draft.source.as_ref().filter(|_| draft.editing) else { return };
        if !draft.confirm_delete {
            draft.confirm_delete = true;
            self.message = "Delete this check and discard edits? All findings stay in the project.".into();
            cx.notify();
            return;
        }
        let Some(ws) = self.workspace.upgrade() else { return };
        let result = ws.update(cx, |ws, cx| {
            ws.project.delete_check(check)?;
            ws.findings_changed(cx);
            longhand_core::Result::<()>::Ok(())
        });
        match result {
            Ok(()) => {
                self.selected.remove(&check.id);
                self.draft = None;
                cx.emit(Dirty(false));
                self.message = "Check deleted.".into();
            }
            Err(error) => self.message = error.to_string(),
        }
        cx.notify();
    }

    pub(super) fn form(&self, draft: &Draft, cx: &mut Context<Self>) -> Div {
        let id = draft.id.as_ref().map_or_else(|| "ID from name on first save".to_owned(), |id| format!("ID · {id}"));
        let editor = v_flex()
            .gap_2()
            .flex_1()
            .h_full()
            .min_w_0()
            .child(Input::new(&draft.name).aria_label("Name"))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(id))
            .child(Checkbox::new("enabled").checked(draft.enabled).label("Enabled").on_click(cx.listener(
                |this, checked: &bool, _, cx| {
                    if let Some(draft) = &mut this.draft {
                        draft.enabled = *checked;
                    }
                    cx.notify();
                },
            )))
            .child("Instructions, examples and exceptions")
            .child(div().flex_1().min_h_0().child(Textarea::new(&draft.body).h_full().aria_label("Instructions")));
        let existing = draft.existing.as_ref().map(|check| {
            v_flex()
                .gap_2()
                .flex_1()
                .h_full()
                .min_w_0()
                .child("This ID is in use. Saving the new version creates a separate check.")
                .child(div().font_semibold().child(format!("Existing · {} ({})", check.name, check.id)))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .pr_3()
                        .child(check.instructions().to_owned())
                        .overflow_y_scrollbar()
                        .id("existing-check"),
                )
        });
        let save = if existing.is_some() { "Save with new ID" } else { "Save check" };
        v_flex().size_full().gap_3().child(h_flex().gap_4().flex_1().min_h_0().children(existing).child(editor)).child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .when(draft.editing, |bar| {
                    bar.child(
                        Button::new("check-delete")
                            .small()
                            .ghost()
                            .label(if draft.confirm_delete { "Confirm deletion" } else { "Delete…" })
                            .on_click(cx.listener(Self::delete)),
                    )
                })
                .child(div().flex_1())
                .child(Button::new("check-cancel").small().ghost().label("Cancel").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.draft = None;
                        cx.emit(Dirty(false));
                        this.message.clear();
                        cx.notify();
                    },
                )))
                .child(div().debug_selector(|| "check-save".into()).child(
                    Button::new("check-save").small().primary().label(save).on_click(cx.listener(|this, _, _, cx| {
                        this.save(cx);
                    })),
                )),
        )
    }
}
