//! Project palette working copy and the nested color editor.

use super::*;
use gpui_kit::component::Disableable as _;
use longhand_core::Slug;
use longhand_core::color_palette::PaletteColor;

pub(super) struct Manager {
    original: ColorPalette,
    working: ColorPalette,
    edit: Option<Edit>,
    error: String,
    conflict: bool,
    focus: FocusHandle,
    moved: Option<(Slug, &'static str)>,
}

struct Edit {
    id: Option<Slug>,
    name: Entity<InputState>,
    pending: State,
}

impl Manager {
    fn new(original: ColorPalette, cx: &mut Context<Picker>) -> Self {
        Self {
            working: original.clone(),
            original,
            edit: None,
            error: String::new(),
            conflict: false,
            focus: cx.focus_handle().tab_stop(true),
            moved: None,
        }
    }

    fn resume(&mut self) {
        if self.working.colors.is_empty() {
            self.working.colors = ColorPalette::defaults();
        }
        self.working.use_project = true;
    }
}

fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id).label(label)
}

fn control(id: &'static str, button: Button) -> Div {
    div().debug_selector(move || id.into()).child(button)
}

impl Picker {
    pub fn manage_dialog(picker: Entity<Self>, w: &mut Window, cx: &mut App) {
        picker.update(cx, |p, cx| p.manage(w, cx));
        w.open_dialog(cx, move |dialog, _, _| {
            let cancel = picker.clone();
            let save = picker.clone();
            dialog
                .title("Manage palette")
                .w(px(520.))
                .child(picker.clone())
                .on_cancel(move |_, w, cx| !cancel.update(cx, |p, cx| p.back(w, cx)))
                .on_ok(move |_, w, cx| {
                    save.update(cx, |p, cx| p.apply(w, cx));
                    false
                })
        });
    }

    fn manage(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.drag = None;
        let manager = Manager::new(self.palette.read(cx).colors.clone(), cx);
        manager.focus.focus(w, cx);
        self.manager = Some(manager);
        cx.notify();
    }

    pub(super) fn manage_button(&self, cx: &mut Context<Self>) -> Div {
        control(
            "manage-palette",
            button("manage-palette", "Manage palette…")
                .when(self.quick && !self.row, |button| button.w_full())
                .on_click(cx.listener(|p, _, w, cx| {
                    if p.quick {
                        cx.emit(Custom::Manage);
                    } else {
                        p.manage(w, cx);
                    }
                })),
        )
    }

    pub(super) fn add_button(&self, cx: &mut Context<Self>) -> Div {
        control(
            "add-to-palette",
            button("add-to-palette", "Add to palette…")
                .disabled(parse_hex(&self.state.raw).is_none())
                .on_click(cx.listener(|p, _, w, cx| {
                    p.manage(w, cx);
                    p.edit_row(None, true, w, cx);
                })),
        )
    }

    fn edit_row(&mut self, id: Option<Slug>, seed: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = &mut self.manager else { return };
        m.resume();
        m.error.clear();
        let row = m.working.colors.iter().find(|r| Some(&r.id) == id.as_ref());
        let mut color = self.state.last;
        if let Some(row) = row {
            color = Color::parse(&row.hex).expect("validated palette");
        } else if seed
            && let Some(existing) = m
                .working
                .colors
                .iter()
                .find(|r| r.hex.eq_ignore_ascii_case(&color.to_hex()))
        {
            m.moved = Some((existing.id.clone(), "edit"));
            m.focus.focus(w, cx);
            cx.notify();
            return;
        }
        let name = cx.new(|cx| InputState::new(w, cx).default_value(row.map_or("", |r| &r.name)));
        name.update(cx, |i, cx| {
            i.focus(w, cx);
            i.select_all(w, cx);
        });
        let pending = std::mem::replace(&mut self.state, State::new(Choice::Rgb(color), color));
        m.edit = Some(Edit { id, name, pending });
        self.row = true;
        self.sync(w, cx);
    }

    pub fn back(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(m) = &mut self.manager else {
            return false;
        };
        self.drag = None;
        if let Some(edit) = m.edit.take() {
            self.state = edit.pending;
            self.row = false;
            m.error.clear();
            m.focus.focus(w, cx);
            self.sync(w, cx);
        } else {
            self.manager = None;
            if self.quick {
                w.close_dialog(cx);
            } else {
                self.focus(w, cx);
            }
            cx.notify();
        }
        true
    }

    fn finish_row(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = &mut self.manager else { return };
        let Some(edit) = &m.edit else { return };
        if self.state.submit().is_none() {
            self.focus(w, cx);
            cx.notify();
            return;
        }
        let name = edit.name.read(cx).value().trim().to_owned();
        let hex = self.state.last.to_hex().to_uppercase();
        let id = edit.id.clone().unwrap_or_else(|| m.working.new_id(&name));
        let others = || m.working.colors.iter().filter(|r| r.id != id);
        let error = if name.is_empty() || name.contains(['\r', '\n']) {
            "Enter a name on one line."
        } else if others().any(|r| r.name.to_lowercase() == name.to_lowercase()) {
            "Choose a different name. This name is already in the palette."
        } else if others().any(|r| r.hex.eq_ignore_ascii_case(&hex)) {
            "Choose a different color. This color is already in the palette."
        } else {
            ""
        };
        if !error.is_empty() {
            m.error = error.into();
            edit.name.update(cx, |i, cx| i.focus(w, cx));
            cx.notify();
            return;
        }
        if let Some(row) = m.working.colors.iter_mut().find(|r| r.id == id) {
            row.name = name;
            row.hex = hex;
        } else {
            m.working.colors.push(PaletteColor {
                id: id.clone(),
                name,
                hex,
                extra: Default::default(),
            });
        }
        m.moved = Some((id, "edit"));
        self.back(w, cx);
    }

    pub(super) fn save_palette(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = &mut self.manager else { return };
        if m.edit.is_some() {
            self.finish_row(w, cx);
            return;
        }
        let Some(workspace) = self.palette.read(cx).workspace.upgrade() else {
            return;
        };
        let result = workspace.update(cx, |ws, cx| {
            ws.project
                .set_color_palette(&m.original, m.working.clone())?;
            ws.refresh_palette(cx);
            if m.original != m.working {
                ws.schedule_commit(cx);
            }
            Ok::<_, longhand_core::Error>(())
        });
        match result {
            Ok(()) => {
                self.back(w, cx);
            }
            Err(error) => {
                m.conflict = matches!(error, longhand_core::Error::ChangedOnDisk(_));
                m.error = if m.conflict {
                    "The palette changed on disk. Reload to discard your edits.".into()
                } else {
                    "Couldn’t save the palette. Check longhand.toml and try again.".into()
                };
                cx.notify();
            }
        }
    }

    fn reload(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(ws) = self.palette.read(cx).workspace.upgrade() {
            ws.update(cx, |ws, cx| ws.refresh_from_disk(w, cx));
            self.manage(w, cx);
        }
    }

    fn move_row(&mut self, id: &Slug, up: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = &mut self.manager else { return };
        m.resume();
        let rows = &mut m.working.colors;
        let Some(index) = rows.iter().position(|r| &r.id == id) else {
            return;
        };
        let next = if up {
            index.checked_sub(1)
        } else {
            Some(index + 1)
        };
        if let Some(next) = next.filter(|n| *n < rows.len()) {
            rows.swap(index, next);
            m.moved = Some((id.clone(), if up { "up" } else { "down" }));
            m.focus.focus(w, cx);
            cx.notify();
        }
    }

    fn row_button(
        &self,
        row: &PaletteColor,
        action: &'static str,
        label: &'static str,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = row.id.clone();
        let selector = format!("palette-{action}-{id}");
        let focus = self
            .manager
            .as_ref()
            .filter(|m| m.moved.as_ref() == Some(&(id.clone(), action)));
        div().debug_selector(move || selector.clone()).child(
            button(action, label)
                .disabled(disabled)
                .when_some(focus, |b, m| b.track_focus(&m.focus))
                .on_click(cx.listener(move |p, _, w, cx| match action {
                    "edit" => p.edit_row(Some(id.clone()), false, w, cx),
                    "remove" => {
                        if let Some(m) = &mut p.manager {
                            m.resume();
                            m.working.colors.retain(|r| r.id != id);
                            m.moved = None;
                            cx.notify();
                        }
                    }
                    "up" | "down" => p.move_row(&id, action == "up", w, cx),
                    _ => {}
                })),
        )
    }

    pub(super) fn management(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let Some(m) = &self.manager else { return div() };
        let active = m.working.use_project;
        let editable = active || m.working.colors.is_empty();
        let rows = m.working.active();
        let mut list = v_flex()
            .id("palette-list")
            .max_h((w.viewport_size().height - px(330.)).max(px(120.)))
            .overflow_y_scrollbar()
            .gap_2();
        for (index, row) in rows.iter().enumerate() {
            let color = Color::parse(&row.hex).expect("validated palette");
            list = list.child(
                h_flex()
                    .id(SharedString::from(row.id.to_string()))
                    .gap_1()
                    .flex_none()
                    .child(
                        div()
                            .size_6()
                            .rounded_sm()
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(crate::theme::hsla(color)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(row.name.clone()))
                            .child(row.hex.clone()),
                    )
                    .child(self.row_button(row, "edit", "Edit…", !editable, cx))
                    .child(self.row_button(row, "up", "Move up", !editable || index == 0, cx))
                    .child(self.row_button(
                        row,
                        "down",
                        "Move down",
                        !editable || index + 1 == rows.len(),
                        cx,
                    ))
                    .child(self.row_button(
                        row,
                        "remove",
                        "Remove",
                        !editable || rows.len() == 1,
                        cx,
                    )),
            );
        }
        let add = button("add-color", "Add color…")
            .disabled(!editable)
            .when(m.moved.is_none(), |b| b.track_focus(&m.focus))
            .on_click(cx.listener(|p, _, w, cx| p.edit_row(None, false, w, cx)));
        v_flex()
            .gap_2()
            .text_sm()
            .child(
                h_flex()
                    .gap_2()
                    .child(control("add-color", add))
                    .child(control(
                        "restore-palette",
                        button("restore-palette", "Restore default palette")
                            .disabled(!active)
                            .on_click(cx.listener(|p, _, _, cx| {
                                if let Some(m) = &mut p.manager {
                                    m.working.use_project = false;
                                    m.moved = None;
                                    cx.notify();
                                }
                            })),
                    ))
                    .children((!active && !m.working.colors.is_empty()).then(|| {
                        control(
                            "use-project",
                            button("use-project", "Use project palette").on_click(cx.listener(
                                |p, _, _, cx| {
                                    if let Some(m) = &mut p.manager {
                                        m.resume();
                                        m.moved = None;
                                        cx.notify();
                                    }
                                },
                            )),
                        )
                    })),
            )
            .child(list)
            .child(div().text_color(cx.theme().danger).child(m.error.clone()))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .children(m.conflict.then(|| {
                        control(
                            "reload-palette",
                            button("reload-palette", "Reload")
                                .on_click(cx.listener(|p, _, w, cx| p.reload(w, cx))),
                        )
                    }))
                    .child(control(
                        "cancel-palette",
                        button("cancel-palette", "Cancel").on_click(cx.listener(|p, _, w, cx| {
                            p.back(w, cx);
                        })),
                    ))
                    .child(control(
                        "save-palette",
                        button("save-palette", "Save")
                            .primary()
                            .on_click(cx.listener(|p, _, w, cx| p.save_palette(w, cx))),
                    )),
            )
    }

    pub(super) fn name_field(&self, cx: &App) -> Option<Div> {
        let m = self.manager.as_ref()?;
        let edit = m.edit.as_ref()?;
        Some(
            v_flex()
                .gap_1()
                .child("Name*")
                .child(Input::new(&edit.name))
                .child(div().text_color(cx.theme().danger).child(m.error.clone())),
        )
    }
}
