//! Modal editor for defining a species's custom appearance table.

use std::cell::Cell;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{
    APPEARANCE_TABLE_KEY, AppearanceTraitDef, appearance_table_to_json, default_human_appearance_table,
};

use super::initial_traits_for_species;
use crate::sheet::{EntitySheet, tab_moves_focus};
use crate::workspace::{Doc, Workspace};

struct TraitEditRow {
    uid: usize,
    key: String,
    label: Entity<InputState>,
    placeholder: Entity<InputState>,
}

struct AppearanceTableEditor {
    rows: Vec<TraitEditRow>,
    next_uid: usize,
}

impl AppearanceTableEditor {
    fn new(traits: Vec<AppearanceTraitDef>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self { rows: Vec::new(), next_uid: 0 };
        for def in traits {
            this.push_row(def, false, window, cx);
        }
        this
    }

    fn push_row(&mut self, def: AppearanceTraitDef, focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let uid = self.next_uid;
        self.next_uid += 1;
        let label = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Trait name (e.g. Scale color, Horn shape)")
                .default_value(def.label)
        });
        let placeholder = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Hint (optional, e.g. bronze, swept back)")
                .default_value(def.placeholder)
        });
        if focus {
            label.update(cx, |i, cx| i.focus(window, cx));
        }
        self.rows.push(TraitEditRow { uid, key: def.key, label, placeholder });
    }

    fn focus_first(&self, window: &mut Window, cx: &mut App) {
        if let Some(first) = self.rows.first() {
            first.label.update(cx, |i, cx| i.focus(window, cx));
        }
    }

    fn add_blank(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.push_row(AppearanceTraitDef::new("", "", ""), true, window, cx);
        cx.notify();
    }

    fn load_human_defaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rows.clear();
        for def in default_human_appearance_table() {
            self.push_row(def, false, window, cx);
        }
        cx.notify();
    }

    fn clear_all(&mut self, cx: &mut Context<Self>) {
        self.rows.clear();
        cx.notify();
    }

    fn move_row(&mut self, ix: usize, delta: isize, cx: &mut Context<Self>) {
        let Some(target) = ix.checked_add_signed(delta) else { return };
        if target < self.rows.len() {
            self.rows.swap(ix, target);
            cx.notify();
        }
    }

    fn remove_row(&mut self, uid: usize, cx: &mut Context<Self>) {
        self.rows.retain(|r| r.uid != uid);
        cx.notify();
    }

    fn traits(&self, cx: &App) -> Vec<AppearanceTraitDef> {
        let mut out = Vec::new();
        let mut seen = Vec::new();
        for row in &self.rows {
            let label = row.label.read(cx).value().trim().to_owned();
            if label.is_empty() {
                continue;
            }
            let derived = AppearanceTraitDef::key_from_label(&label);
            let key = if !derived.is_empty() {
                derived
            } else if !row.key.is_empty() {
                row.key.clone()
            } else {
                continue;
            };
            if seen.contains(&key) {
                continue;
            }
            seen.push(key.clone());
            let placeholder = row.placeholder.read(cx).value().trim().to_owned();
            out.push(AppearanceTraitDef { key, label, placeholder });
        }
        out
    }
}

impl Render for AppearanceTableEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let len = self.rows.len();

        let toolbar = h_flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Define the physical traits shown in the Appearance menu for characters of this species."),
            )
            .child(
                h_flex()
                    .gap_1()
                    .flex_none()
                    .child(
                        Button::new("appearance-table-load-human")
                            .ghost()
                            .xsmall()
                            .label("Load Human defaults")
                            .on_click(cx.listener(|this, _, window, cx| this.load_human_defaults(window, cx))),
                    )
                    .child(
                        Button::new("appearance-table-reset")
                            .ghost()
                            .xsmall()
                            .label("Reset")
                            .disabled(self.rows.is_empty())
                            .tooltip("Clear custom traits and inherit the Human default")
                            .on_click(cx.listener(|this, _, _, cx| this.clear_all(cx))),
                    ),
            );

        let list = if self.rows.is_empty() {
            div()
                .p_3()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .text_xs()
                .text_color(muted)
                .child("No custom traits defined — characters of this species will use the Human default table. Click Add trait or Load Human defaults to customize.")
                .into_any_element()
        } else {
            v_flex()
                .gap_1p5()
                .children(self.rows.iter().enumerate().map(|(ix, row)| {
                    let uid = row.uid;
                    h_flex()
                        .items_center()
                        .gap_1()
                        .child(div().w(px(190.)).flex_none().child(Input::new(&row.label).small()))
                        .child(div().flex_1().min_w_0().child(Input::new(&row.placeholder).small()))
                        .child(
                            Button::new(("appearance-trait-up", uid))
                                .ghost()
                                .xsmall()
                                .icon(IconName::ArrowUp)
                                .disabled(ix == 0)
                                .on_click(cx.listener(move |this, _, _, cx| this.move_row(ix, -1, cx))),
                        )
                        .child(
                            Button::new(("appearance-trait-down", uid))
                                .ghost()
                                .xsmall()
                                .icon(IconName::ArrowDown)
                                .disabled(ix + 1 == len)
                                .on_click(cx.listener(move |this, _, _, cx| this.move_row(ix, 1, cx))),
                        )
                        .child(
                            Button::new(("appearance-trait-rm", uid))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .tooltip("Remove trait")
                                .on_click(cx.listener(move |this, _, _, cx| this.remove_row(uid, cx))),
                        )
                }))
                .into_any_element()
        };

        let body = v_flex()
            .w_full()
            .gap_2p5()
            .child(toolbar)
            .child(list)
            .child(
                h_flex().child(
                    Button::new("appearance-table-add")
                        .debug_selector(|| "appearance-table-add".into())
                        .outline()
                        .xsmall()
                        .icon(IconName::Plus)
                        .label("Add trait")
                        .on_click(cx.listener(|this, _, window, cx| this.add_blank(window, cx))),
                ),
            );

        tab_moves_focus(
            div().id("appearance-table-editor").debug_selector(|| "appearance-table-editor".into()).child(body),
        )
    }
}

impl Workspace {
    /// Open the Species Appearance Table editor from a Species sheet's field `ix`.
    pub(in crate::workspace) fn edit_appearance_table(
        &mut self,
        sheet: Entity<EntitySheet>,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(traits) = sheet.read(cx).species_appearance_table(ix) else { return };
        let species_name = sheet.read(cx).meta(cx).name;
        self.open_appearance_table_dialog(
            species_name,
            traits,
            move |ws, next, _window, cx| {
                sheet.update(cx, |s, cx| s.set_species_appearance_table(ix, next, cx));
                // Refresh any open character sheets after the species saves.
                ws.refresh_open_appearance_tables(cx);
            },
            window,
            cx,
        );
    }

    /// Open the Species Appearance Table editor for `species_id`, optionally
    /// returning to a character sheet's Appearance dialog when saved.
    pub(super) fn edit_species_table_for_character(
        &mut self,
        species_id: Slug,
        return_to: Option<(Entity<EntitySheet>, usize)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(species_name) = self.project.entity(&species_id).map(|e| e.meta().name.clone()) else { return };
        let traits = initial_traits_for_species(&self.project, &species_id);
        self.open_appearance_table_dialog(
            species_name,
            traits,
            move |ws, next, window, cx| {
                // Save directly onto the species entity (and sync any open species sheet).
                if let Some(entity) = ws.project.entity(&species_id) {
                    let mut meta = entity.meta().clone();
                    let prose = entity.prose().to_owned();
                    match appearance_table_to_json(&next) {
                        Some(val) => {
                            meta.extra.insert(APPEARANCE_TABLE_KEY.into(), val);
                        }
                        None => {
                            meta.extra.remove(APPEARANCE_TABLE_KEY);
                        }
                    }
                    if let Err(e) = ws.project.save_entity(meta, &prose) {
                        ws.report_error(e, cx);
                        return;
                    }
                    // If the species sheet is open, update its in-memory field too.
                    let open_sheets: Vec<Entity<EntitySheet>> = ws
                        .panes()
                        .filter_map(|p| {
                            let Doc::Entity(sheet) = &p.open.as_ref()?.doc else { return None };
                            (sheet.read(cx).id() == &species_id).then(|| sheet.clone())
                        })
                        .collect();
                    for sheet in open_sheets {
                        if let Some(table_ix) = sheet.read(cx).species_appearance_table_index() {
                            sheet.update(cx, |s, cx| s.set_species_appearance_table(table_ix, next.clone(), cx));
                        }
                    }
                    ws.codex_changed(cx);
                    ws.schedule_commit(cx);
                    ws.refresh_open_appearance_tables(cx);
                }
                if let Some((char_sheet, char_ix)) = return_to.clone() {
                    let ws_weak = cx.entity().downgrade();
                    window.defer(cx, move |window, cx| {
                        ws_weak
                            .update(cx, |ws, cx| ws.edit_appearance(char_sheet, char_ix, window, cx))
                            .ok();
                    });
                }
            },
            window,
            cx,
        );
    }

    fn open_appearance_table_dialog(
        &mut self,
        species_name: String,
        traits: Vec<AppearanceTraitDef>,
        on_save: impl Fn(&mut Workspace, Vec<AppearanceTraitDef>, &mut Window, &mut Context<Workspace>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editor = cx.new(|cx| AppearanceTableEditor::new(traits, window, cx));
        let title = if species_name.trim().is_empty() {
            "Appearance table".to_owned()
        } else {
            format!("Appearance table — {species_name}")
        };
        let first = Cell::new(true);
        let ws_ok = cx.entity().downgrade();
        let on_save = std::rc::Rc::new(on_save);

        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                editor.update(cx, |e, cx| e.focus_first(window, cx));
            }
            let max_h = (window.viewport_size().height * 0.74).min(px(580.));
            let (editor_ok, ws_ok, on_save_ok) = (editor.clone(), ws_ok.clone(), on_save.clone());
            dialog
                .title(title.clone())
                .w(px(620.))
                .child(
                    div()
                        .debug_selector(|| "appearance-table-modal".into())
                        .max_h(max_h)
                        .pr_3()
                        .child(editor.clone())
                        .overflow_y_scrollbar()
                        .id("appearance-table-scroll"),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(
                            DialogAction::new().child(
                                Button::new("appearance-table-save")
                                    .debug_selector(|| "appearance-table-save".into())
                                    .primary()
                                    .label("Save table"),
                            ),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    let next = editor_ok.read(cx).traits(cx);
                    ws_ok.update(cx, |ws, cx| on_save_ok(ws, next, window, cx)).ok();
                    true
                })
        });
    }
}
