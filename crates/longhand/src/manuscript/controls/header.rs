//! The planning header for Corkboard and Outline: parent/breadcrumb
//! navigation, context-aware "+ New …" controls, expand/collapse all, filters,
//! layout controls, and section custom details.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::button;
use crate::binder::BinderRef;
use crate::manuscript::cards::new_scene_button;
use crate::manuscript::dropdown::Kind;
use crate::manuscript::model::{ChildLevel, Manuscript, SectionRow};
use crate::manuscript::{CollapseAll, ExpandAll, FilterScenes, GoToParent, ToggleThreadLegend};
use crate::story::StoryEvent;

pub(in crate::manuscript) struct Header {
    pub width: Pixels,
    pub compact: Option<bool>,
    pub legend: bool,
    pub has_sections: bool,
    pub any_collapsed: bool,
    pub any_expanded: bool,
    pub popup: Option<(Kind, AnyElement)>,
    /// Optional corkboard "View" dropdown trigger rendered in the right cluster.
    pub view_options: Option<AnyElement>,
    /// Optional corkboard card-level segmented switcher (e.g. Parts | Chapters | Scenes).
    pub level_switcher: Option<AnyElement>,
}

impl Header {
    pub(in crate::manuscript) fn render<V: EventEmitter<StoryEvent> + Focusable>(
        self,
        book: &Manuscript,
        focus: &FocusHandle,
        cx: &mut Context<V>,
    ) -> Div {
        let Self {
            width,
            compact,
            legend,
            has_sections,
            any_collapsed,
            any_expanded,
            mut popup,
            view_options,
            level_switcher,
        } = self;
        let details = compact.is_some();
        let narrow = width < px(if details { 540. } else { 420. });
        let small = width < px(345.);
        let mut attach = |button: AnyElement, kind: Kind| {
            let menu = popup.take_if(|(k, _)| *k == kind);
            div().relative().flex_none().child(button).children(menu.map(|(_, menu)| menu)).into_any_element()
        };
        let filter = attach(
            button("filter-scenes", "Filter", "Filter scenes", FilterScenes, book.planning.filters.active(), focus, cx),
            Kind::Filters,
        );
        let layout = match compact {
            Some(on) => button("compact", "Compact", "Toggle compact cards", crate::manuscript::ToggleCompactCards, on, focus, cx),
            None => attach(
                button("columns", "Columns", "Outline columns", crate::manuscript::ChooseColumns, false, focus, cx),
                Kind::Columns,
            ),
        };
        let expand_controls = has_sections.then(|| {
            h_flex()
                .flex_none()
                .gap_1()
                .when(any_collapsed, |row| {
                    row.child(button("expand-all", "Expand all", "Expand all lower levels", ExpandAll, false, focus, cx))
                })
                .when(any_expanded, |row| {
                    row.child(button("collapse-all", "Collapse", "Collapse lower levels", CollapseAll, false, focus, cx))
                })
        });
        let view_menu = view_options.map(|trigger| attach(trigger, Kind::Options));
        let extras = if narrow {
            let context = focus.clone();
            let more =
                Button::new("planning-more").xsmall().outline().label("More").dropdown_caret(true).dropdown_menu(
                    move |menu: PopupMenu, _, _| {
                        menu.action_context(context.clone())
                            .when(small, |m| m.menu("New scene", Box::new(crate::workspace::NewScene)))
                            .when(has_sections && any_collapsed, |m| m.menu("Expand all", Box::new(ExpandAll)))
                            .when(has_sections && any_expanded, |m| m.menu("Collapse lower levels", Box::new(CollapseAll)))
                            .when(details, |m| m.menu("Card details", Box::new(crate::manuscript::ChooseCardDetails)))
                            .menu_with_check("Thread legend", legend, Box::new(ToggleThreadLegend))
                    },
                );
            h_flex()
                .flex_none()
                .gap_1p5()
                .children(view_menu)
                .child(attach(more.into_any_element(), Kind::Details))
                .into_any_element()
        } else {
            h_flex()
                .flex_none()
                .gap_1p5()
                .children(expand_controls)
                .when(details, |this| {
                    this.child(attach(
                        button(
                            "card-details",
                            "Card details",
                            "Choose fields on cards",
                            crate::manuscript::ChooseCardDetails,
                            false,
                            focus,
                            cx,
                        ),
                        Kind::Details,
                    ))
                })
                .child(button(
                    "toggle-legend",
                    "Legend",
                    "Show thread names and colors",
                    ToggleThreadLegend,
                    legend,
                    focus,
                    cx,
                ))
                .children(view_menu)
                .into_any_element()
        };
        let add_control = (!small).then(|| render_add_button(book, focus, cx));
        v_flex()
            .flex_none()
            .w_full()
            .children(render_nav_bar(book, focus, cx))
            .child(
                h_flex()
                    .flex_none()
                    .flex_wrap()
                    .w_full()
                    .px_2()
                    .py_1p5()
                    .gap_1p5()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .when(book.parent_crumb().is_none(), |row| {
                        row.children(
                            book.scope
                                .clone()
                                .map(|scope| div().min_w_0().max_w(px(185.)).truncate().text_sm().child(scope)),
                        )
                    })
                    .children(add_control)
                    .children(level_switcher)
                    .child(filter)
                    .child(layout)
                    .child(extras),
            )
            .children(book.filter_bar(focus, cx))
            .when(legend, |this| this.child(book.legend(cx)))
    }
}

/// Parent nav link + breadcrumb trail shown when scoped inside a container.
fn render_nav_bar<V: EventEmitter<StoryEvent> + Focusable>(
    book: &Manuscript,
    focus: &FocusHandle,
    cx: &mut Context<V>,
) -> Option<AnyElement> {
    let parent = book.parent_crumb()?;
    let theme = cx.theme();
    let (muted, hover, link) = (theme.muted_foreground, theme.list_hover, theme.primary);
    let up_focus = focus.clone();
    let up_label = format!("Up to {}", parent.title);
    let up = Button::new("planning-up-parent")
        .xsmall()
        .ghost()
        .icon(IconName::ArrowUp)
        .label(parent.title.clone())
        .tooltip(crate::keys::tooltip(&up_label, &GoToParent, cx))
        .on_click(move |_, window, cx| {
            up_focus.focus(window, cx);
            up_focus.dispatch_action(&GoToParent, window, cx);
        });
    let last = book.breadcrumbs.len().saturating_sub(1);
    let trail = book.breadcrumbs.iter().enumerate().flat_map(|(ix, crumb)| {
        let mut items: Vec<AnyElement> = Vec::new();
        if ix > 0 {
            items.push(div().text_color(muted).child("›").into_any_element());
        }
        if ix == last {
            items.push(div().font_semibold().truncate().child(crumb.title.clone()).into_any_element());
        } else {
            let target = crumb.section.clone();
            let tip = format!("View {}", crumb.title);
            items.push(
                div()
                    .id(("planning-crumb", ix))
                    .debug_selector(move || format!("planning-crumb-{ix}"))
                    .px_1()
                    .rounded_sm()
                    .text_color(link)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover).underline())
                    .tooltip(crate::keys::tip(tip))
                    .child(crumb.title.clone())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(StoryEvent::ScopeSection(target.clone()));
                    }))
                    .into_any_element(),
            );
        }
        items
    });
    Some(
        h_flex()
            .w_full()
            .flex_none()
            .items_center()
            .gap_1p5()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .text_xs()
            .child(div().debug_selector(|| "planning-up-parent".into()).flex_none().child(up))
            .child(div().h(px(12.)).w(px(1.)).bg(theme.border))
            .child(h_flex().flex_1().min_w_0().overflow_hidden().items_center().gap_1().children(trail))
            .into_any_element(),
    )
}

/// Context-aware "+ New …" control matching the current scope's direct child levels.
fn render_add_button<V: EventEmitter<StoryEvent> + Focusable>(
    book: &Manuscript,
    focus: &FocusHandle,
    cx: &mut Context<V>,
) -> AnyElement {
    let parent = book.scope_id.clone();
    match book.scope_child_levels.as_slice() {
        [] => new_scene_button(focus, cx),
        [only] => {
            let level = only.id.clone();
            let label = format!("New {}", only.name.to_lowercase());
            let tip = format!("Add a new {} here", only.name.to_lowercase());
            div()
                .debug_selector(|| "planning-add".into())
                .flex_none()
                .child(
                    Button::new("planning-add")
                        .xsmall()
                        .outline()
                        .icon(IconName::Plus)
                        .label(label)
                        .tooltip(tip)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(StoryEvent::AddItem { parent: parent.clone(), level: level.clone() });
                        })),
                )
                .into_any_element()
        }
        many => {
            let choices: Vec<ChildLevel> = many.to_vec();
            let view = cx.entity().downgrade();
            let btn = Button::new("planning-add")
                .xsmall()
                .outline()
                .icon(IconName::Plus)
                .label("New")
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                    for choice in &choices {
                        let view = view.clone();
                        let parent = parent.clone();
                        let level = choice.id.clone();
                        menu = menu.item(
                            PopupMenuItem::new(format!("New {}", choice.name.to_lowercase())).on_click(
                                move |_, _, cx| {
                                    view.update(cx, |_, cx| {
                                        cx.emit(StoryEvent::AddItem { parent: parent.clone(), level: level.clone() });
                                    })
                                    .ok();
                                },
                            ),
                        );
                    }
                    menu
                });
            div().debug_selector(|| "planning-add".into()).flex_none().child(btn).into_any_element()
        }
    }
}

/// Compact inline `+` button to add a child item inside a specific container section.
pub(in crate::manuscript) fn section_add_button<V: EventEmitter<StoryEvent>>(
    section_id: &Slug,
    child_levels: &[ChildLevel],
    cx: &mut Context<V>,
) -> Option<AnyElement> {
    let parent = Some(section_id.clone());
    match child_levels {
        [] => None,
        [only] => {
            let level = only.id.clone();
            let tip = format!("New {}", only.name.to_lowercase());
            let sid = section_id.clone();
            Some(
                div()
                    .id(SharedString::from(format!("add-in-{sid}")))
                    .debug_selector(move || format!("add-in-{sid}"))
                    .flex_none()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        Button::new(SharedString::from(format!("add-btn-{section_id}")))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .tooltip(tip)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.stop_propagation();
                                cx.emit(StoryEvent::AddItem { parent: parent.clone(), level: level.clone() });
                            })),
                    )
                    .into_any_element(),
            )
        }
        many => {
            let choices: Vec<ChildLevel> = many.to_vec();
            let view = cx.entity().downgrade();
            let sid = section_id.clone();
            let btn = Button::new(SharedString::from(format!("add-btn-{section_id}")))
                .ghost()
                .xsmall()
                .icon(IconName::Plus)
                .tooltip("Add item inside")
                .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                    for choice in &choices {
                        let view = view.clone();
                        let parent = parent.clone();
                        let level = choice.id.clone();
                        menu = menu.item(
                            PopupMenuItem::new(format!("New {}", choice.name.to_lowercase())).on_click(
                                move |_, _, cx| {
                                    view.update(cx, |_, cx| {
                                        cx.emit(StoryEvent::AddItem { parent: parent.clone(), level: level.clone() });
                                    })
                                    .ok();
                                },
                            ),
                        );
                    }
                    menu
                });
            Some(
                div()
                    .id(SharedString::from(format!("add-in-{sid}")))
                    .debug_selector(move || format!("add-in-{sid}"))
                    .flex_none()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(btn)
                    .into_any_element(),
            )
        }
    }
}

/// Compact delete icon button for a scene or section item on Outline / Corkboard.
pub(in crate::manuscript) fn delete_button<V: EventEmitter<StoryEvent>>(
    id: &str,
    tip: String,
    target: BinderRef,
    cx: &mut Context<V>,
) -> AnyElement {
    let selector = format!("delete-{id}");
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            Button::new(SharedString::from(format!("del-btn-{id}")))
                .ghost()
                .xsmall()
                .icon(IconName::Trash)
                .tooltip(tip)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(StoryEvent::DeleteItem(target.clone()));
                })),
        )
        .into_any_element()
}

/// Compact drill-down nav link button to zoom the board into a container section.
pub(in crate::manuscript) fn drill_button<V: EventEmitter<StoryEvent>>(
    section_id: &Slug,
    title: &str,
    cx: &mut Context<V>,
) -> AnyElement {
    let id = section_id.clone();
    let selector = format!("drill-{section_id}");
    let tip = format!("Open {title} level");
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            Button::new(SharedString::from(format!("drill-btn-{section_id}")))
                .ghost()
                .xsmall()
                .icon(IconName::ArrowRight)
                .tooltip(tip)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(StoryEvent::ScopeSection(Some(id.clone())));
                })),
        )
        .into_any_element()
}

/// Section answers stay below the heading even when the card grid narrows.
pub(in crate::manuscript) fn details<V: EventEmitter<StoryEvent>>(
    section: &SectionRow,
    cx: &mut Context<V>,
) -> Vec<AnyElement> {
    let id = &section.id;
    section
        .details
        .iter()
        .map(|(key, name, value)| {
            let label = format!("{name} · {value}");
            let target = BinderRef::Section(id.clone());
            let key = key.clone();
            div()
                .id(SharedString::from(format!("detail-{id}-{key}")))
                .debug_selector(|| format!("detail-{id}-{key}"))
                .px_4()
                .w_full()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .truncate()
                .cursor_pointer()
                .hover(|s| s.underline())
                .tooltip(crate::keys::tip(label.clone()))
                .child(label.replace('\n', " "))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(StoryEvent::EditField { target: target.clone(), key: key.clone() });
                }))
                .into_any_element()
        })
        .collect()
}
