//! Modal menus for editing a character's physical Appearance (traits driven by
//! the character's species table or the Human default, plus miscellaneous
//! features like scars and beauty marks) and customizing per-species
//! appearance tables.

use std::cell::Cell;
use std::collections::BTreeMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{
    APPEARANCE_TABLE_KEY, AppearanceFeature, AppearanceTraitDef, AppearanceValue, RACE_KEY,
    ResolvedAppearanceTable, humanize, parse_appearance_table,
};

use super::Workspace;
use crate::picker::{Picked, Picker, PickerItem};
use crate::sheet::{EntitySheet, form_row, tab_moves_focus};

mod table_dialog;

struct TraitRow {
    key: String,
    label: String,
    input: Entity<InputState>,
}

struct FeatureRow {
    uid: usize,
    feature: Entity<InputState>,
    detail: Entity<InputState>,
}

type ManageTablesCallback = Box<dyn Fn(&mut Window, &mut App) + 'static>;

struct AppearanceEditor {
    table: ResolvedAppearanceTable,
    traits: Vec<TraitRow>,
    extra_traits: Vec<TraitRow>,
    features: Vec<FeatureRow>,
    next_uid: usize,
    on_manage_tables: Option<ManageTablesCallback>,
}

impl AppearanceEditor {
    fn new(
        table: ResolvedAppearanceTable,
        value: AppearanceValue,
        on_manage_tables: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut seen = Vec::new();
        let traits = table
            .traits
            .iter()
            .map(|def| {
                seen.push(def.key.clone());
                let initial = value.traits.get(&def.key).cloned().unwrap_or_default();
                let placeholder = if def.placeholder.is_empty() {
                    "None".to_owned()
                } else {
                    def.placeholder.clone()
                };
                let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(initial));
                TraitRow { key: def.key.clone(), label: def.display_label(), input }
            })
            .collect();

        let extra_traits = value
            .traits
            .iter()
            .filter(|(k, _)| !seen.contains(k))
            .map(|(k, v)| {
                let input = cx.new(|cx| InputState::new(window, cx).placeholder("None").default_value(v.clone()));
                TraitRow { key: k.clone(), label: humanize(k), input }
            })
            .collect();

        let mut next_uid = 0;
        let features = value
            .features
            .into_iter()
            .map(|f| {
                let uid = next_uid;
                next_uid += 1;
                let feature = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder("e.g. Scar, beauty mark, tattoo")
                        .default_value(f.feature)
                });
                let detail = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder("Details / placement (optional)")
                        .default_value(f.detail)
                });
                FeatureRow { uid, feature, detail }
            })
            .collect();

        Self {
            table,
            traits,
            extra_traits,
            features,
            next_uid,
            on_manage_tables: Some(Box::new(on_manage_tables)),
        }
    }

    fn focus_first(&self, window: &mut Window, cx: &mut App) {
        if let Some(first) = self.traits.first() {
            first.input.update(cx, |i, cx| i.focus(window, cx));
        }
    }

    fn add_feature(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let uid = self.next_uid;
        self.next_uid += 1;
        let feature =
            cx.new(|cx| InputState::new(window, cx).placeholder("e.g. Scar, beauty mark, tattoo"));
        let detail =
            cx.new(|cx| InputState::new(window, cx).placeholder("Details / placement (optional)"));
        feature.update(cx, |i, cx| i.focus(window, cx));
        self.features.push(FeatureRow { uid, feature, detail });
        cx.notify();
    }

    fn remove_feature(&mut self, uid: usize, cx: &mut Context<Self>) {
        self.features.retain(|f| f.uid != uid);
        cx.notify();
    }

    fn remove_extra_trait(&mut self, key: &str, cx: &mut Context<Self>) {
        self.extra_traits.retain(|t| t.key != key);
        cx.notify();
    }

    fn value(&self, cx: &App) -> AppearanceValue {
        let mut traits = BTreeMap::new();
        for row in self.traits.iter().chain(self.extra_traits.iter()) {
            let text = row.input.read(cx).value().trim().to_owned();
            if !text.is_empty() {
                traits.insert(row.key.clone(), text);
            }
        }
        let features = self
            .features
            .iter()
            .filter_map(|row| {
                let feature = row.feature.read(cx).value().trim().to_owned();
                let detail = row.detail.read(cx).value().trim().to_owned();
                (!feature.is_empty() || !detail.is_empty()).then_some(AppearanceFeature { feature, detail })
            })
            .collect();
        AppearanceValue { traits, features }
    }
}

impl Render for AppearanceEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let manage_label = match &self.table.species_id {
            Some(_) if self.table.is_custom => format!("Edit {} table…", self.table.source_name),
            Some(_) => "Customize species table…".to_owned(),
            None => "Species tables…".to_owned(),
        };

        let header = h_flex()
            .items_center()
            .justify_between()
            .gap_2()
            .pb_1()
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("Using appearance table: {}", self.table.source_name)),
            )
            .child(
                Button::new("appearance-manage-tables")
                    .debug_selector(|| "appearance-manage-tables".into())
                    .ghost()
                    .xsmall()
                    .label(manage_label)
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Some(cb) = &this.on_manage_tables {
                            cb(window, cx);
                        }
                    })),
            );

        let trait_rows = self.traits.iter().map(|row| {
            form_row(&row.label, cx)
                .child(div().flex_1().min_w_0().child(Input::new(&row.input).small()))
        });

        let extra_section = (!self.extra_traits.is_empty()).then(|| {
            v_flex()
                .gap_1p5()
                .pt_2()
                .border_t_1()
                .border_color(border)
                .child(div().text_xs().font_semibold().text_color(muted).child("Other saved traits"))
                .children(self.extra_traits.iter().map(|row| {
                    let key_del = row.key.clone();
                    form_row(&row.label, cx).child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(div().flex_1().min_w_0().child(Input::new(&row.input).small()))
                            .child(
                                Button::new(SharedString::from(format!("appearance-rm-extra-{}", row.key)))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Close)
                                    .tooltip("Remove trait")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_extra_trait(&key_del, cx);
                                    })),
                            ),
                    )
                }))
        });

        let feature_rows = self.features.iter().map(|row| {
            let uid = row.uid;
            h_flex()
                .items_center()
                .gap_1p5()
                .child(div().w(px(160.)).flex_none().child(Input::new(&row.feature).small()))
                .child(div().flex_1().min_w_0().child(Input::new(&row.detail).small()))
                .child(
                    Button::new(("appearance-rm-feature", uid))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .tooltip("Remove feature")
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_feature(uid, cx))),
                )
        });

        let features_section = v_flex()
            .gap_1p5()
            .pt_2()
            .border_t_1()
            .border_color(border)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().font_semibold().text_color(muted).child("Distinguishing features"))
                    .child(
                        Button::new("appearance-add-feature")
                            .debug_selector(|| "appearance-add-feature".into())
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .label("Add feature")
                            .on_click(cx.listener(|this, _, window, cx| this.add_feature(window, cx))),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Scars, beauty marks, tattoos, prosthetics, or other notable features."),
            )
            .children(feature_rows);

        let body = v_flex()
            .w_full()
            .gap_2()
            .child(header)
            .child(v_flex().gap_1p5().children(trait_rows))
            .children(extra_section)
            .child(features_section);

        tab_moves_focus(div().id("appearance-editor").debug_selector(|| "appearance-editor".into()).child(body))
    }
}

impl Workspace {
    /// Open the Character Appearance modal menu for field `ix` on `sheet`.
    pub(super) fn edit_appearance(
        &mut self,
        sheet: Entity<EntitySheet>,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((field_label, value)) = sheet.read(cx).appearance_value(ix) else { return };
        let meta = sheet.read(cx).meta(cx);
        let entry_name = meta.name.clone();
        let draft=sheet.read(cx).is_draft();
        let table = self.project.appearance_table_for_entity(&meta);
        sheet.update(cx, |s, cx| s.set_appearance_table(table.clone(), cx));

        let ws_manage = cx.entity().downgrade();
        let sheet_manage = sheet.clone();
        let species_for_manage = table.species_id.clone();

        let editor = cx.new(|cx| {
            let editor_ref = cx.entity().downgrade();
            AppearanceEditor::new(
                table,
                value,
                move |window, cx| {
                    if draft{return;}
                    // Save any edits made so far before switching to the species table dialog.
                    if let Ok(val) = editor_ref.read_with(cx, |ed, cx| ed.value(cx)) {
                        sheet_manage.update(cx, |s, cx| s.set_appearance(ix, val, cx));
                    }
                    window.close_dialog(cx);
                    let ws_next = ws_manage.clone();
                    let sheet_next = sheet_manage.clone();
                    let species_next = species_for_manage.clone();
                    window.defer(cx, move |window, cx| {
                        ws_next
                            .update(cx, |ws, cx| {
                                if let Some(sid) = species_next {
                                    ws.edit_species_table_for_character(sid, Some((sheet_next, ix)), window, cx);
                                } else {
                                    ws.pick_species_for_appearance_table(sheet_next, ix, window, cx);
                                }
                            })
                            .ok();
                    });
                },
                window,
                cx,
            )
        });

        let title = if entry_name.trim().is_empty() {
            field_label
        } else {
            format!("{field_label} — {entry_name}")
        };
        let first = Cell::new(true);
        let editor_ok = editor.clone();
        let sheet_ok = sheet.clone();

        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                editor.update(cx, |e, cx| e.focus_first(window, cx));
            }
            let max_h = (window.viewport_size().height * 0.76).min(px(620.));
            let (editor_ok, sheet_ok) = (editor_ok.clone(), sheet_ok.clone());
            dialog
                .title(title.clone())
                .w(px(580.))
                .child(
                    div()
                        .debug_selector(|| "appearance-modal".into())
                        .max_h(max_h)
                        .pr_3()
                        .child(editor.clone())
                        .overflow_y_scrollbar()
                        .id("appearance-scroll"),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                        .child(
                            DialogAction::new().child(
                                Button::new("appearance-save")
                                    .debug_selector(|| "appearance-save".into())
                                    .primary()
                                    .label("Save appearance"),
                            ),
                        ),
                )
                .on_ok(move |_, _window, cx| {
                    let next = editor_ok.read(cx).value(cx);
                    sheet_ok.update(cx, |s, cx| s.set_appearance(ix, next, cx));
                    true
                })
        });
    }

    /// Open a picker of Species (or create a new Species) to define a separate
    /// appearance table, then return to the character's Appearance dialog.
    fn pick_species_for_appearance_table(
        &mut self,
        sheet: Entity<EntitySheet>,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let species_type = Slug::new(RACE_KEY).expect("valid slug");
        let mut species: Vec<(Slug, String, usize)> = self
            .project
            .entities()
            .filter(|(_, e)| self.project.entity_type_is_or_subtype_of(&e.meta().kind, &species_type))
            .map(|(id, e)| {
                let count = e
                    .meta()
                    .extra
                    .get(APPEARANCE_TABLE_KEY)
                    .and_then(|v| parse_appearance_table(v).ok())
                    .map_or(0, |t| t.len());
                (id.clone(), e.meta().name.clone(), count)
            })
            .collect();
        species.sort_by_key(|(_, name, _)| name.to_lowercase());

        let items: Vec<PickerItem> = species
            .iter()
            .map(|(_, name, count)| {
                let detail = if *count == 0 {
                    "Uses Human default".to_owned()
                } else {
                    format!("{count} custom {}", if *count == 1 { "trait" } else { "traits" })
                };
                PickerItem::new(name.clone()).detail(detail)
            })
            .collect();

        let ws = cx.entity().downgrade();
        Picker::open_or_create(
            "Define appearance table for species…",
            items,
            "New species",
            move |picked, window, cx| {
                let ws_defer = ws.clone();
                let sheet_defer = sheet.clone();
                let chosen = match picked {
                    Picked::Item(item_ix) => species.get(item_ix).map(|(id, _, _)| Ok(id.clone())),
                    Picked::New(name) => Some(Err(name)),
                };
                let Some(chosen) = chosen else { return };
                window.defer(cx, move |window, cx| {
                    ws_defer
                        .update(cx, |ws, cx| {
                            let sid = match chosen {
                                Ok(id) => id,
                                Err(name) => {
                                    let kind = Slug::new(RACE_KEY).expect("valid");
                                    match ws.project.create_entity(&kind, &name) {
                                        Ok(id) => {
                                            ws.codex_changed(cx);
                                            ws.schedule_commit(cx);
                                            id
                                        }
                                        Err(e) => {
                                            ws.report_error(e, cx);
                                            return;
                                        }
                                    }
                                }
                            };
                            ws.edit_species_table_for_character(sid, Some((sheet_defer, ix)), window, cx);
                        })
                        .ok();
                });
            },
            window,
            cx,
        );
    }

    /// Refresh the resolved species appearance table on every open entity sheet.
    pub(super) fn refresh_open_appearance_tables(&self, cx: &mut App) {
        let sheets: Vec<Entity<EntitySheet>> = self
            .panes()
            .filter_map(|p| {
                let super::Doc::Entity(sheet) = &p.open.as_ref()?.doc else { return None };
                Some(sheet.clone())
            })
            .collect();
        for sheet in sheets {
            let meta = sheet.read(cx).meta(cx);
            let table = self.project.appearance_table_for_entity(&meta);
            sheet.update(cx, |s, cx| s.set_appearance_table(table, cx));
        }
    }
}

/// Convert a trait list from a species sheet into a fallback-ready copy.
pub(super) fn initial_traits_for_species(project: &longhand_core::Project, species_id: &Slug) -> Vec<AppearanceTraitDef> {
    project
        .entity(species_id)
        .and_then(|e| e.meta().extra.get(APPEARANCE_TABLE_KEY))
        .and_then(|v| parse_appearance_table(v).ok())
        .unwrap_or_default()
}
