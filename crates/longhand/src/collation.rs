//! Interactive Collate dialog (`docs/design/sections/collation.md`):
//! preview how the binder assembles into a book using exclusions, hints and
//! auto-detection, tweak inclusions or separations ephemerally for this run,
//! and hand the result straight to Export or Book Layout without saving
//! brittle per-item overrides back to disk.

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{Select, SelectItem, SelectState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::collation::{
    CollatedItem, CollationOverrides, CollationPlan, CollationRole, CollationRule, DesignationSource,
};
use longhand_core::num::LossyFrom;

use crate::workspace::Workspace;

mod preview;

#[derive(Clone, PartialEq, Eq)]
struct ScopeChoice {
    id: Option<Slug>,
    label: SharedString,
}

impl SelectItem for ScopeChoice {
    type Value = Option<Slug>;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.id
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct RuleChoice(CollationRule);

impl SelectItem for RuleChoice {
    type Value = CollationRule;

    fn title(&self) -> SharedString {
        self.0.label().into()
    }

    fn value(&self) -> &Self::Value {
        &self.0
    }
}

/// Modal Collate view: left binder assembly with ephemeral overrides, right
/// live assembled structure preview.
pub struct CollateDialog {
    workspace: WeakEntity<Workspace>,
    overrides: CollationOverrides,
    scope_select: Entity<SelectState<Vec<ScopeChoice>>>,
    rule_select: Entity<SelectState<Vec<RuleChoice>>>,
    tree_scroll: ScrollHandle,
    preview_scroll: ScrollHandle,
    focus: FocusHandle,
}

impl CollateDialog {
    pub fn new(
        workspace: WeakEntity<Workspace>,
        top_folders: Vec<(Slug, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut scopes = vec![ScopeChoice { id: None, label: "Whole manuscript".into() }];
        for (id, title) in top_folders {
            scopes.push(ScopeChoice { id: Some(id), label: title.into() });
        }
        let scope_select = cx.new(|cx| {
            let mut s = SelectState::new(scopes, None, window, cx);
            s.set_selected_value(&None, window, cx);
            s
        });
        cx.observe(&scope_select, |this, select, cx| {
            let next = select.read(cx).selected_value().cloned().flatten();
            if this.overrides.root != next {
                this.overrides.root = next;
                cx.notify();
            }
        })
        .detach();

        let rules: Vec<RuleChoice> = CollationRule::ALL.into_iter().map(RuleChoice).collect();
        let rule_select = cx.new(|cx| {
            let mut s = SelectState::new(rules, None, window, cx);
            s.set_selected_value(&CollationRule::Auto, window, cx);
            s
        });
        cx.observe(&rule_select, |this, select, cx| {
            let next = select.read(cx).selected_value().copied().unwrap_or(CollationRule::Auto);
            if this.overrides.rule != next {
                this.overrides.rule = next;
                cx.notify();
            }
        })
        .detach();

        Self {
            workspace,
            overrides: CollationOverrides::default(),
            scope_select,
            rule_select,
            tree_scroll: ScrollHandle::new(),
            preview_scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn overrides(&self) -> CollationOverrides {
        self.overrides.clone()
    }

    fn plan(&self, cx: &App) -> Option<CollationPlan> {
        let ws = self.workspace.upgrade()?;
        Some(CollationPlan::build(ws.read(cx).project(), &self.overrides))
    }

    fn toggle_include(&mut self, id: Slug, currently_excluded: bool, binder_excluded: bool, cx: &mut Context<Self>) {
        let next_included = currently_excluded;
        if next_included == !binder_excluded {
            self.overrides.include.remove(&id);
        } else {
            self.overrides.include.insert(id, next_included);
        }
        cx.notify();
    }

    fn set_designation(&mut self, id: Slug, role: Option<CollationRole>, cx: &mut Context<Self>) {
        match role {
            Some(r) => {
                self.overrides.designations.insert(id, r);
            }
            None => {
                self.overrides.designations.remove(&id);
            }
        }
        cx.notify();
    }

    fn reset_overrides(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.overrides.reset_overrides();
        self.rule_select.update(cx, |s, cx| s.set_selected_value(&CollationRule::Auto, window, cx));
        cx.notify();
    }

    fn render_item_row(&self, item: &CollatedItem, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let id = item.id.clone();
        let excluded = item.excluded;
        let binder_excluded = item.binder_excluded;
        let is_doc = item.is_document;
        let current_role = item.role;
        let source = item.source;
        let indent = px(f32::lossy_from(item.depth) * 14.);

        let icon = if is_doc { LucideIcon::FileText } else { LucideIcon::Folder };
        let checkbox_id = SharedString::from(format!("collate-inc-{}", item.id));
        let id_check = id.clone();

        let role_label = match source {
            DesignationSource::Auto => format!("{} (auto)", current_role.label()),
            DesignationSource::Hint => format!("{} (hint)", current_role.label()),
            DesignationSource::Override => format!("{} (override)", current_role.label()),
        };
        let role_btn_id = SharedString::from(format!("collate-role-{}", item.id));
        let entity = cx.entity().downgrade();
        let id_menu = id.clone();

        let role_button = Button::new(role_btn_id)
            .xsmall()
            .ghost()
            .label(role_label)
            .when(source == DesignationSource::Override, |b| b.text_color(theme.primary))
            .when(source != DesignationSource::Override, |b| b.text_color(theme.muted_foreground))
            .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                let e_auto = entity.clone();
                let id_auto = id_menu.clone();
                menu = menu
                    .item(PopupMenuItem::new("Auto (use hint / hierarchy)").on_click(move |_, _, cx| {
                        e_auto.update(cx, |this, cx| this.set_designation(id_auto.clone(), None, cx)).ok();
                    }))
                    .separator();
                for choice in CollationRole::override_choices(is_doc) {
                    let e_choice = entity.clone();
                    let id_choice = id_menu.clone();
                    menu = menu.item(
                        PopupMenuItem::new(choice.label())
                            .checked(source == DesignationSource::Override && choice == current_role)
                            .on_click(move |_, _, cx| {
                                e_choice
                                    .update(cx, |this, cx| this.set_designation(id_choice.clone(), Some(choice), cx))
                                    .ok();
                            }),
                    );
                }
                menu
            });

        let chapter_badge = item
            .chapter_number
            .map(|n| div().flex_none().text_xs().text_color(theme.primary).child(format!("Ch. {n}")));

        let draft_badge = (!excluded && !item.draft_marks.is_empty()).then(|| {
            let label = match (item.draft_marks.todo, item.draft_marks.provisional) {
                (t, 0) => format!("{t} TODO"),
                (0, p) => format!("{p} prov."),
                (t, p) => format!("{t} TODO · {p} prov."),
            };
            let color = if item.draft_marks.todo > 0 { theme.warning } else { theme.cyan };
            div()
                .flex_none()
                .px_1()
                .rounded_sm()
                .bg(color.opacity(0.18))
                .text_xs()
                .text_color(color)
                .child(label)
        });

        let words_text = (item.words > 0).then(|| {
            div()
                .flex_none()
                .w(px(54.))
                .text_right()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(format_words(item.words))
        });

        h_flex()
            .id(SharedString::from(format!("collate-row-{}", item.id)))
            .w_full()
            .items_center()
            .gap_1p5()
            .pl(indent + px(6.))
            .pr_2()
            .py_1()
            .rounded_sm()
            .hover(|row| row.bg(theme.list_hover))
            .child(Checkbox::new(checkbox_id).checked(!excluded).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.toggle_include(id_check.clone(), excluded, binder_excluded, cx);
                },
            )))
            .child(
                Icon::empty()
                    .path(icon.path())
                    .xsmall()
                    .text_color(if excluded { theme.muted_foreground } else { theme.foreground }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .truncate()
                    .when(excluded, |el| el.text_color(theme.muted_foreground))
                    .when(!excluded && (current_role.is_division() || current_role.is_chapter_like()), |el| {
                        el.font_semibold()
                    })
                    .child(item.title.clone()),
            )
            .children(chapter_badge)
            .children(draft_badge)
            .when(!excluded, |row| row.child(role_button))
            .children(words_text)
            .into_any_element()
    }
}

impl Focusable for CollateDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CollateDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(plan) = self.plan(cx) else {
            return div().into_any_element();
        };
        let numbered = plan.chapters.iter().filter(|c| c.numbered.is_some()).count();
        let special = plan.chapters.iter().filter(|c| c.numbered.is_none() && c.print_title).count();
        let summary = if special > 0 {
            format!(
                "{numbered} chapters · {special} special · {} documents · {} words",
                plan.included_documents,
                format_words(plan.total_words)
            )
        } else {
            format!(
                "{numbered} chapters · {} documents · {} words",
                plan.included_documents,
                format_words(plan.total_words)
            )
        };
        let has_overrides = !self.overrides.is_default();
        let draft_warning = (!plan.draft_marks.is_empty()).then(|| {
            format!(
                "Warning: contains {}. This text will be included in the collated draft.",
                plan.draft_marks.summary()
            )
        });
        let rows: Vec<AnyElement> = plan.items.iter().map(|item| self.render_item_row(item, cx)).collect();
        let preview = self.render_preview(&plan, cx);
        let theme = cx.theme();

        v_flex()
            .track_focus(&self.focus)
            .w_full()
            .h(px(560.))
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .pb_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(div().text_xs().text_color(theme.muted_foreground).child("Scope"))
                    .child(div().w(px(180.)).child(Select::new(&self.scope_select).small()))
                    .child(div().text_xs().text_color(theme.muted_foreground).child("Rule"))
                    .child(div().w(px(200.)).child(Select::new(&self.rule_select).small()))
                    .when(has_overrides, |bar| {
                        bar.child(
                            Button::new("collate-reset")
                                .outline()
                                .small()
                                .label("Reset overrides")
                                .on_click(cx.listener(|this, _, window, cx| this.reset_overrides(window, cx))),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .text_right()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(summary),
                    ),
            )
            .children(draft_warning.map(|msg| {
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1p5()
                    .rounded_md()
                    .bg(theme.warning.opacity(0.14))
                    .border_1()
                    .border_color(theme.warning.opacity(0.4))
                    .child(Icon::new(LucideIcon::TriangleAlert).xsmall().text_color(theme.warning))
                    .child(div().text_xs().text_color(theme.warning).child(msg))
            }))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .gap_3()
                    .child(
                        v_flex()
                            .w(relative(0.58))
                            .h_full()
                            .border_1()
                            .border_color(theme.border)
                            .rounded_md()
                            .child(
                                h_flex()
                                    .px_3()
                                    .py_2()
                                    .border_b_1()
                                    .border_color(theme.border)
                                    .child(div().text_xs().font_semibold().child("BINDER ITEMS")),
                            )
                            .child(
                                v_flex()
                                    .id("collate-tree-scroll")
                                    .track_scroll(&self.tree_scroll)
                                    .flex_1()
                                    .overflow_y_scrollbar()
                                    .p_1()
                                    .children(rows),
                            ),
                    )
                    .child(
                        v_flex()
                            .w(relative(0.42))
                            .h_full()
                            .border_1()
                            .border_color(theme.border)
                            .rounded_md()
                            .child(
                                v_flex()
                                    .px_3()
                                    .py_2()
                                    .gap_0p5()
                                    .border_b_1()
                                    .border_color(theme.border)
                                    .child(div().text_xs().font_semibold().child("ASSEMBLED STRUCTURE"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Overrides apply to this session only and are not saved."),
                                    ),
                            )
                            .child(preview),
                    ),
            )
            .into_any_element()
    }
}

fn format_words(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}
