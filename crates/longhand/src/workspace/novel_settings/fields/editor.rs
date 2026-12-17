//! Field list, field editor form, reordering and impact-reviewed removal.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent};
use gpui_kit::component::{
    ActiveTheme as _, Selectable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::fields::{Field, FieldKind};
use longhand_core::project::FieldCopies;
use longhand_core::{Project, Slug};

use super::{Page, preview};
use crate::sheet::{Choice, ChoiceState, choice_state, form_row};

pub(super) struct Edit {
    pub(super) original: Option<Field>,
    pub(super) target: String,
    kind: Entity<ChoiceState>,
    pub(super) name: Entity<InputState>,
    key: Entity<InputState>,
    help: Entity<InputState>,
    options: Entity<InputState>,
    min: Entity<InputState>,
    max: Entity<InputState>,
    codex: Entity<ChoiceState>,
    level: Entity<ChoiceState>,
    multiple: bool,
    sample: Entity<InputState>,
}

impl Edit {
    pub(super) fn kind(&self, cx: &App) -> FieldKind {
        let label = self.kind.read(cx).selected_value().and_then(Option::as_deref);
        FieldKind::ALL.into_iter().find(|k| Some(k.label()) == label).unwrap_or(FieldKind::Text)
    }

    pub(super) fn value(&self, cx: &App) -> Result<Field, String> {
        let kind = self.kind(cx);
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
        let name = text(&self.name);
        let mut key = text(&self.key);
        if key.is_empty() {
            key = Slug::from_title(&name).map(|s| s.as_str().replace('-', "_")).unwrap_or_default();
        }
        let mut field = Field::new(&self.target, key, name, kind);
        if let Some(old) = &self.original {
            field.extra.clone_from(&old.extra);
        }
        field.help = text(&self.help);
        field.multiple = self.multiple && kind.supports_multiple();
        if kind == FieldKind::Enum {
            field.options = text(&self.options)
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
        }
        if kind == FieldKind::Number {
            let bound = |s: String| {
                (!s.is_empty())
                    .then(|| s.parse::<f64>())
                    .transpose()
                    .map_err(|_| format!("“{s}” isn't a number"))
            };
            field.min = bound(text(&self.min))?;
            field.max = bound(text(&self.max))?;
        }
        if matches!(kind, FieldKind::Section | FieldKind::Ref) {
            let choice = if kind == FieldKind::Ref { &self.codex } else { &self.level };
            field.to = choice.read(cx).selected_value().cloned().flatten().and_then(|id| Slug::new(id).ok());
        }
        Ok(field)
    }

    /// Best-effort draft field for live previews while typing (never fails).
    fn draft_for_preview(&self, cx: &App) -> Field {
        self.value(cx).unwrap_or_else(|_| {
            let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
            let name = text(&self.name);
            let mut f = Field::new(&self.target, text(&self.key), name, self.kind(cx));
            f.help = text(&self.help);
            f.multiple = self.multiple && f.kind.supports_multiple();
            f
        })
    }
}

impl Page {
    pub(super) fn edit(&mut self, target: String, original: Option<Field>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let p = &ws.read(cx).project;
        let mut types = vec![Choice::new("Any entry", None)];
        types.extend(p.entity_types().map(|(id, t)| Choice::new(t.name.clone(), Some(id.to_string()))));
        let mut levels = vec![Choice::new("Any section", None)];
        levels.extend(p.levels().iter().map(|l| Choice::new(l.name.clone(), Some(l.id.to_string()))));
        let f = original.clone().unwrap_or_else(|| Field::new(&target, "", "", FieldKind::Text));
        if let Some(to) = &f.to {
            let choices = if f.kind == FieldKind::Section { &mut levels } else { &mut types };
            if !choices.iter().any(|c| c.value.as_deref() == Some(to.as_str())) {
                choices.push(Choice::new(format!("{to} (missing)"), Some(to.to_string())));
            }
        }
        let selected = |kind| (kind == f.kind).then(|| f.to.as_ref().map(Slug::to_string)).flatten();
        let kinds = FieldKind::ALL.map(|k| Choice::new(k.label(), Some(k.label().into()))).to_vec();
        let kind = choice_state(kinds, Some(f.kind.label().into()), window, cx);
        let codex = choice_state(types, selected(FieldKind::Ref), window, cx);
        let level = choice_state(levels, selected(FieldKind::Section), window, cx);
        for choice in [&kind, &codex, &level] {
            cx.subscribe(choice, |_, _, _: &SelectEvent<Vec<Choice>>, cx| cx.notify()).detach();
        }
        let mut input = |initial: String, placeholder| {
            let input = cx.new(|cx| InputState::new(window, cx).default_value(initial).placeholder(placeholder));
            cx.subscribe(&input, |_, _, _: &InputEvent, cx| cx.notify()).detach();
            input
        };
        let name = input(f.name, "Field name");
        self.editing = Some(Edit {
            original,
            target,
            kind,
            codex,
            level,
            multiple: f.multiple,
            name: name.clone(),
            key: input(f.key, "Leave empty to use the name"),
            help: input(f.help, "Optional instructions"),
            options: input(f.options.join(", "), "Separate choices with commas"),
            min: input(f.min.map(|v| v.to_string()).unwrap_or_default(), "Minimum"),
            max: input(f.max.map(|v| v.to_string()).unwrap_or_default(), "Maximum"),
            sample: input(String::new(), "Try an answer here"),
        });
        self.details = None;
        self.error = None;
        name.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn apply(
        &mut self,
        before: &[Field],
        fields: Vec<Field>,
        checkpoint: bool,
        copies: Option<&FieldCopies>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws) = self.workspace.upgrade() else { return };
        self.error = ws
            .update(cx, |ws, cx| {
                ws.save_both(cx)?;
                if self.definitions(&ws.project) != before {
                    return Err("The fields changed. Reopen this page and try again.".to_owned());
                }
                if checkpoint && !ws.commit_first("The fields weren't changed", cx) {
                    return Err("Could not save the previous fields in History.".into());
                }
                if let Some(copies) = copies {
                    ws.project.copy_field_answers(copies).map_err(|e| e.to_string())?;
                }
                if let Some(id) = self.codex_id() {
                    let mut ty = ws.project.entity_type(&id).ok_or("This type was removed.")?.clone();
                    ty.fields = fields
                        .into_iter()
                        .map(|field| {
                            // Preserve explicit names even when they match the default label.
                            if let Some(def) = ty.fields.iter().find(|d| d.key == field.key)
                                && def.field(&field.target) == field
                            {
                                return def.clone();
                            }
                            field.into()
                        })
                        .collect();
                    ws.save_schema(&id, ty, window, cx)?;
                } else {
                    ws.project.set_fields(fields).map_err(|e| e.to_string())?;
                    ws.structure_changed(cx);
                    ws.refresh_planning(cx);
                    ws.search_changed(cx);
                }
                if checkpoint {
                    ws.commit(Some("Change schema fields".into()), cx);
                }
                Ok(())
            })
            .err();
        if self.error.is_none() {
            self.editing = None;
        }
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = &self.editing else { return };
        match edit.value(cx) {
            Ok(field) => self.change(edit.original.clone(), Some(field), window, cx),
            Err(e) => {
                self.error = Some(e);
                cx.notify();
            }
        }
    }

    pub(super) fn change(&mut self, old: Option<Field>, next: Option<Field>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let p = &ws.read(cx).project;
        let before = self.definitions(p);
        let mut fields = before.clone();
        if let Some(field) = &next {
            let checked = match self.codex_id() {
                Some(id) => field.check_settings(p, Some(&id)),
                None => field.check_definition(p),
            };
            if let Err(e) = checked {
                self.error = Some(e.to_string());
                cx.notify();
                return;
            }
        }
        let Some(old) = old else {
            fields.extend(next);
            return self.apply(&before, fields, false, None, window, cx);
        };
        let Some(i) = fields.iter().position(|f| f == &old) else {
            self.error = Some("This field has changed. Cancel and reopen it.".into());
            cx.notify();
            return;
        };
        let removal = next.is_none();
        let review = next.as_ref().is_none_or(|f| {
            f.kind != old.kind
                || f.to != old.to
                || f.multiple != old.multiple
                || f.min != old.min
                || f.max != old.max
                || old.options.iter().any(|o| !f.options.contains(o))
        });
        fields.remove(i);
        if let Some(field) = next {
            fields.insert(i, field);
        }
        let uses = p.field_uses(&old);
        let views = p.views_using_field(&old);
        let field_id = crate::manuscript::model::custom::id(&old);
        let filtered = ws.read(cx).planning.filters.custom.contains_key(&field_id);
        if !review || (uses.is_empty() && views.is_empty() && !removal && !filtered) {
            return self.apply(&before, fields, false, None, window, cx);
        }
        let action = if removal { "Remove" } else { "Change" };
        let title = format!("{action} “{}”?", old.name);
        let copies = if removal {
            fields.iter().filter_map(|f| p.field_copies(&old, f)).collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let mut detail = if removal {
            format!("{} answers remain in the files under “{}” for recovery.", uses.len(), old.key)
        } else {
            format!(
                "{} answers. Compatible answers stay available. Others remain under “{}” for recovery.",
                uses.len(),
                old.key
            )
        };
        if !views.is_empty() {
            detail.push_str(&format!(" Used in views · {}.", views.join(", ")));
        }
        if filtered {
            detail.push_str(" This field is in an active filter.");
        }
        let destination = (!copies.is_empty()).then(|| {
            detail.push_str(" You can also copy compatible answers to an empty field on the same item.");
            let mut choices = vec![Choice::new("Keep for recovery only", None)];
            choices.extend(copies.iter().map(|plan| {
                let field = plan.destination();
                Choice::new(
                    format!("Copy {} to {} · {}", plan.count(), field.name, field.key),
                    Some(field.key.clone()),
                )
            }));
            choice_state(choices, None, window, cx)
        });
        detail.push_str(&format!(" The current project will be saved in History first.\n\n{}", uses.join("\n")));
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, before, fields) = (this.clone(), before.clone(), fields.clone());
            let (copies, destination) = (copies.clone(), destination.clone());
            alert
                .confirm()
                .title(title.clone())
                .ok_text(action)
                .description(
                    v_flex()
                        .gap_2()
                        .child(div().id("field-impact").max_h(px(230.)).overflow_y_scroll().child(detail.clone()))
                        .children(destination.as_ref().map(|choice| Select::new(choice).small())),
                )
                .on_ok(move |_, window, cx| {
                    let key = destination
                        .as_ref()
                        .and_then(|state| state.read(cx).selected_value())
                        .and_then(Option::as_ref);
                    let plan = key.and_then(|key| copies.iter().find(|c| c.destination().key == *key));
                    this.update(cx, |this, cx| this.apply(&before, fields.clone(), true, plan, window, cx)).ok();
                    true
                })
        });
    }

    pub(super) fn render_field_editor(&self, edit: &Edit, p: &Project, cx: &Context<Self>) -> Div {
        let kind = edit.kind(cx);
        let parent_title = self.target_title(&edit.target, p);
        let row = |label, input| form_row(label, cx).child(Input::new(input).small());
        let heading = h_flex()
            .gap_2()
            .items_center()
            .child(
                Button::new("field-back")
                    .xsmall()
                    .ghost()
                    .label(format!("← {parent_title}"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.editing = None;
                        this.error = None;
                        cx.notify();
                    })),
            )
            .child(div().text_sm().font_semibold().child(if edit.original.is_some() {
                "Edit field"
            } else {
                "New field"
            }));

        let mut form = v_flex()
            .gap_2()
            .child(row("Name", &edit.name))
            .child(form_row("Key", cx).child(Input::new(&edit.key).small().disabled(edit.original.is_some())))
            .child(form_row("Kind", cx).child(Select::new(&edit.kind).small()))
            .child(row("Help", &edit.help));
        match kind {
            FieldKind::Number => form = form.child(row("Minimum", &edit.min)).child(row("Maximum", &edit.max)),
            FieldKind::Enum => form = form.child(row("Choices", &edit.options)),
            FieldKind::Ref => form = form.child(form_row("Type", cx).child(Select::new(&edit.codex).small())),
            FieldKind::Section => form = form.child(form_row("Level", cx).child(Select::new(&edit.level).small())),
            FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::List
            | FieldKind::Date
            | FieldKind::Bool
            | FieldKind::Scene => {}
        }
        form = form.when(kind.supports_multiple(), |form| {
            form.child(
                form_row("Multiple", cx).child(
                    Button::new("allow-many")
                        .small()
                        .outline()
                        .selected(edit.multiple)
                        .label(if edit.multiple { "Yes" } else { "No" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(edit) = &mut this.editing {
                                edit.multiple = !edit.multiple;
                            }
                            cx.notify();
                        })),
                ),
            )
        });
        let input = edit.sample.read(cx).value();
        let test_result = edit.value(cx).and_then(|f| {
            if input.is_empty() {
                let options = f.choices(p);
                if !options.is_empty() {
                    let ids = options.into_iter().take(4).map(|(v, _)| v).collect::<Vec<_>>().join(", ");
                    return Ok(format!("Try one of these values — {ids}"));
                }
                return Ok("A preview only. This answer won't be saved.".to_owned());
            }
            f.parse(p, &input).map(|v| f.display(p, &v)).map_err(|e| e.to_string())
        });
        let remove = edit.original.clone().map(|orig| {
            Button::new("remove-editing-field")
                .small()
                .outline()
                .label("Remove…")
                .on_click(cx.listener(move |this, _, w, cx| this.change(Some(orig.clone()), None, w, cx)))
        });
        let actions = h_flex()
            .gap_2()
            .child(
                Button::new("save-field")
                    .debug_selector(|| "save-field".into())
                    .small()
                    .primary()
                    .label("Save field")
                    .on_click(cx.listener(|this, _, w, cx| this.save(w, cx))),
            )
            .child(
                Button::new("cancel-field")
                    .debug_selector(|| "cancel-field".into())
                    .small()
                    .outline()
                    .label("Cancel")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.editing = None;
                        this.error = None;
                        cx.notify();
                    })),
            )
            .children(remove);

        // Live form preview with the unsaved field merged in place.
        let draft = edit.draft_for_preview(cx);
        let mut live_fields = self.definitions_for(&edit.target, p);
        if let Some(orig) = &edit.original
            && let Some(slot) = live_fields.iter_mut().find(|f| *f == orig)
        {
            *slot = draft.clone();
        } else {
            live_fields.push(draft.clone());
        }
        let live_preview = if let Some(cid) = self.codex_id()
            && let Some(ty) = p.entity_type(&cid)
        {
            preview::codex_type_preview(self, &cid, ty, &live_fields, Some(&draft.key), cx)
        } else {
            let builtin: &[(&str, &str)] = if edit.target == "scene" {
                &[("Title", "Opening scene"), ("Status", "Draft ▾"), ("POV", "Choose entry…")]
            } else {
                &[]
            };
            preview::form_preview(
                &format!("Live form preview — {parent_title}"),
                builtin,
                &live_fields,
                Some(&draft.key),
                cx,
            )
        };

        v_flex()
            .gap_3()
            .child(heading)
            .child(
                form.child(row("Test value", &edit.sample))
                    .child(
                        div()
                            .text_xs()
                            .text_color(if test_result.is_ok() {
                                cx.theme().muted_foreground
                            } else {
                                cx.theme().warning
                            })
                            .child(test_result.unwrap_or_else(|e| e)),
                    )
                    .child(actions),
            )
            .child(live_preview)
    }
}
