//! Shared planning controls and the Corkboard and Outline header: parent/breadcrumb
//! navigation, context-aware "+ New …" controls, expand/collapse all, filters,
//! and layout controls.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;

use super::button;
use crate::binder::BinderRef;
use crate::manuscript::dropdown::{Dropdown, Host, Kind};
use crate::manuscript::model::{Manuscript, SectionRow};
use crate::manuscript::{CollapseAll, ExpandAll, GoToParent};
use crate::story::StoryEvent;

pub(in crate::manuscript) enum Content {
    Synopses(bool),
    Outline(String),
}

pub(in crate::manuscript) struct Header {
    pub frame: crate::page::reflow::Reflow,
    pub unplaced: bool,
    pub width: Pixels,
    pub has_columns: bool,
    pub offer_table: bool,
    pub legend: bool,
    pub has_sections: bool,
    pub any_collapsed: bool,
    pub any_expanded: bool,
    pub popup: Option<(Kind, AnyElement)>,
    /// Optional corkboard "Display" dropdown trigger rendered in the right cluster.
    pub view_options: Option<AnyElement>,
    pub content: Content,
    pub filters: Vec<AnyElement>,
}

pub(crate) fn toolbar(cx: &App) -> Div {
    h_flex()
        .flex_none()
        .flex_wrap()
        .w_full()
        .px_2()
        .py_1p5()
        .gap_1p5()
        .border_b_1()
        .border_color(cx.theme().border)
}

pub(crate) fn filter_group(frame: crate::page::reflow::Reflow, filters: Vec<AnyElement>, display: Option<AnyElement>) -> Div {
    h_flex().ml_auto().max_w_full().flex_wrap().justify_end().gap_1p5()
        .children(frame.filters(filters.into_iter().chain(display)))
}

pub(crate) fn display_button<V: Host>(
    id: &'static str,
    tooltip: impl Into<SharedString>,
    active: bool,
    cx: &mut Context<V>,
) -> AnyElement {
    div()
        .debug_selector(move || id.into())
        .flex_none()
        .child(
            Button::new(id)
                .xsmall()
                .outline()
                .selected(active)
                .icon(IconName::SlidersHorizontal)
                .label("Display")
                .dropdown_caret(true)
                .tooltip(tooltip)
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.dropdown().as_ref().is_some_and(|d| d.kind == Kind::Options) {
                        this.dismiss(window, cx);
                    } else {
                        this.show(Kind::Options, window, cx);
                    }
                })),
        )
        .into_any_element()
}

impl Manuscript {
    pub(crate) fn filter_controls<V: Host + EventEmitter<StoryEvent>>(
        &self,
        scope: super::FilterScope,
        first_filter: &FocusHandle,
        dropdown: Option<&Dropdown>,
        cx: &mut Context<V>,
    ) -> Vec<AnyElement> {
        let book = self;
        let filters = &book.planning.filters;
        let mut fields = Vec::new();
        let mut first = true;
        for (id, field, active, available) in [
            ("filter-hint", "Hint", !filters.hints.is_empty(), scope.has_hints(book)),
            ("filter-pov", "POV", filters.pov.is_some(), scope.documents(book).any(|s| s.meta.pov.is_some())),
            ("filter-thread", "Thread", filters.thread.is_some(), filters.thread.is_some() || book.scenes.iter().any(|s| !s.threads.is_empty())),
            ("filter-status", "Status", filters.status.is_some(), true),
        ] {
            let kind = Kind::Field(field);
            let popup = dropdown.filter(|menu| menu.kind == kind)
                .map(|menu| book.filter_menu(scope, menu, cx));
            let button = Button::new(id).small().outline().label(field).dropdown_caret(true)
                .selected(active && available).disabled(!available)
                .when(!available, |button| button.tooltip(format!("No {field} assigned in this scope")))
                .when(first && available, |button| button.track_focus(first_filter))
                .on_click(cx.listener(move |this, _, window, cx| this.show(kind, window, cx)));
            first &= !available;
            fields.push(div().relative().flex_none().debug_selector(move || id.into())
                .child(button).children(popup).into_any_element());
        }
        let mut next = filters.clone();
        next.missing_synopsis = !next.missing_synopsis;
        fields.push(crate::choice_button::toolbar_toggle("filter-missing", "Missing synopsis", filters.missing_synopsis)
            .debug_selector(|| "filter-missing".into())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus_handle(cx).focus(window, cx);
                cx.emit(StoryEvent::FilterDocuments(next.clone()));
            })).into_any_element());
        fields
    }
}

impl Header {
    pub(in crate::manuscript) fn render<V: EventEmitter<StoryEvent> + Focusable>(
        self,
        book: &Manuscript,
        focus: &FocusHandle,
        cx: &mut Context<V>,
    ) -> Div {
        let Self {
            frame,
            unplaced,
            width,
            has_columns,
            offer_table,
            legend,
            has_sections,
            any_collapsed,
            any_expanded,
            mut popup,
            view_options,
            content,
            filters,
        } = self;
        let narrow = frame.control_width(width) < px(if has_columns { 360. } else { 460. });

        let mut attach = |button: AnyElement, kinds: &[Kind]| {
            let menu = popup.take_if(|(k, _)| kinds.contains(k));
            div().relative().flex_none().child(button).children(menu.map(|(_, menu)| menu)).into_any_element()
        };
        let content = match content {
            Content::Synopses(shown) => {
                let focus = focus.clone();
                let action = crate::manuscript::ChooseContent;
                crate::choice_button::toolbar_toggle("planning-content", "Synopses", shown)
                    .debug_selector(|| "planning-content".into())
                    .tooltip(crate::keys::tooltip("Show or hide synopses", &action, cx))
                    .on_click(move |_, window, cx| {
                        focus.focus(window, cx);
                        focus.dispatch_action(&action, window, cx);
                    })
                    .into_any_element()
            }
            Content::Outline(content) => attach(
                Button::new("planning-content")
                    .xsmall()
                    .outline()
                    .label(content)
                    .dropdown_caret(true)
                    .tooltip(crate::keys::tooltip("Choose what to show", &crate::manuscript::ChooseContent, cx))
                    .on_click({
                        let focus = focus.clone();
                        move |_, window, cx| {
                            focus.focus(window, cx);
                            focus.dispatch_action(&crate::manuscript::ChooseContent, window, cx);
                        }
                    })
                    .into_any_element(),
                &[Kind::Content],
            ),
        };
        let columns = has_columns.then(|| {
            attach(
                button("columns", "Columns", "Outline columns", crate::manuscript::ChooseColumns, false, focus, cx),
                &[Kind::Columns],
            )
        });
        let expand_controls = has_sections.then(|| {
            h_flex()
                .flex_none()
                .gap_1()
                .when(any_collapsed, |row| {
                    row.child(button("expand-all", "Expand all", "Expand all", ExpandAll, false, focus, cx))
                })
                .when(any_expanded, |row| {
                    row.child(button("collapse-all", "Collapse all", "Collapse all", CollapseAll, false, focus, cx))
                })
        });
        let view_menu = view_options.map(|trigger| attach(trigger, &[Kind::Options]));
        let has_more = has_sections && (any_collapsed || any_expanded);
        let extras = if narrow {
            let context = focus.clone();
            let more = has_more.then(|| {
                Button::new("planning-more").debug_selector(|| "planning-more".into()).xsmall().outline().label("More").dropdown_caret(true).dropdown_menu(
                    move |menu: PopupMenu, _, _| {
                        menu.action_context(context.clone())
                            .when(has_sections && any_collapsed, |m| m.menu("Expand all", Box::new(ExpandAll)))
                            .when(has_sections && any_expanded, |m| m.menu("Collapse all", Box::new(CollapseAll)))
                    },
                )
            });
            h_flex().flex_none().gap_1p5().children(more).into_any_element()
        } else {
            h_flex().flex_none().gap_1p5().children(expand_controls).into_any_element()
        };
        let add = add_button("planning-add".into(), book.scope_id.clone(), cx);
        let (table_tools, reading_tools) = if has_columns {
            (Some(frame.group("move-add", add)), None)
        } else {
            (None, Some(add))
        };
        // The add button and the changing More group share one trailing
        // edge, so expanding the menu can never cover the add button.
        let trailing = h_flex().flex_none().gap_1p5().children(reading_tools).child(extras);
        v_flex()
            .flex_none()
            .w_full()
            .children(render_nav_bar(book, focus, has_columns || offer_table, cx))
            .child(
                toolbar(cx)
                    .when(frame.moving(), |row| row.border_color(cx.theme().background))
                    .child(content)
                    .when(offer_table, |row| row.child(button(
                        "planning-table", "Table", "Show this outline as an expanded table",
                        crate::manuscript::outline::ShowTable, false, focus, cx,
                    )))
                    .children(table_tools)
                    .children(columns)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px_2()
                            .truncate()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .when(!narrow && !book.planning.filters.active(), |d| d.child(book.summary.clone())),
                    )
                    .child(frame.group("move-extras", trailing))
                    .child(filter_group(frame, filters, view_menu)),
            )
            .children(book.filter_bar(super::FilterScope::planning(unplaced), focus, cx))
            .when(legend, |this| this.child(book.legend(cx)))
    }
}

/// Parent nav link + breadcrumb trail shown when scoped inside a container.
fn render_nav_bar<V: EventEmitter<StoryEvent> + Focusable>(
    book: &Manuscript,
    focus: &FocusHandle,
    outline: bool,
    cx: &mut Context<V>,
) -> Option<AnyElement> {
    let parent = book.parent_crumb()?;
    let whole = if outline {
        button("whole-manuscript", "Manuscript Outline", "Show all documents in a table and clear filters",
            crate::workspace::OpenTable, false, focus, cx)
    } else {
        button("whole-manuscript", "Manuscript Corkboard", "Show all documents as cards and clear filters",
            crate::workspace::OpenProjectCards, false, focus, cx)
    };
    let theme = cx.theme();
    let (muted, hover, link) = (theme.muted_foreground, theme.list_hover, theme.primary);
    let up_focus = focus.clone();
    let up_tip = format!("Up to {}", parent.title);
    let up = Button::new("planning-up-parent")
        .small()
        .outline()
        .icon(IconName::ArrowUp)
        .label(parent.title.clone())
        .tooltip(crate::keys::tooltip(&up_tip, &GoToParent, cx))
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
            .flex_wrap()
            .gap_1p5()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .text_xs()
            .child(div().debug_selector(|| "planning-up-parent".into()).flex_none().child(up))
            .child(div().h(px(12.)).w(px(1.)).bg(theme.border))
            .child(h_flex().flex_1().min_w_0().overflow_hidden().items_center().gap_1().children(trail))
            .child(whole)
            .into_any_element(),
    )
}

fn add_button<V: EventEmitter<StoryEvent>>(selector: String, parent: Option<Slug>, cx: &mut Context<V>) -> AnyElement {
    let view = cx.entity().downgrade();
    let button = Button::new(SharedString::from(selector.clone()))
        .xsmall()
        .outline()
        .icon(IconName::Plus)
        .tooltip("Add a document or folder")
        .dropdown_menu(move |mut menu: PopupMenu, _, _| {
            for (name, kind) in [("New document…", "document"), ("New folder…", "folder")] {
                let view = view.clone();
                let parent = parent.clone();
                let level = Slug::new(kind).expect("item kinds are valid slugs");
                menu = menu.item(PopupMenuItem::new(name).on_click(move |_, _, cx| {
                    view.update(cx, |_, cx| {
                        cx.emit(StoryEvent::AddItem { parent: parent.clone(), level: level.clone() });
                    }).ok();
                }));
            }
            menu
        });
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button)
        .into_any_element()
}

pub(in crate::manuscript) fn section_add_button<V: EventEmitter<StoryEvent>>(
    section_id: &Slug,
    cx: &mut Context<V>,
) -> AnyElement {
    add_button(format!("add-in-{section_id}"), Some(section_id.clone()), cx)
}

// Let the row background show through until the pointer reaches the delete button.
pub(in crate::manuscript) fn row_action(cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx).foreground(cx.theme().muted_foreground)
        .hover_foreground(cx.theme().foreground).active(cx.theme().list_active)
}

/// Compact delete button for a document or folder in Outline or Corkboard.
pub(in crate::manuscript) fn delete_button<V: EventEmitter<StoryEvent>>(
    id: &str,
    tip: String,
    target: BinderRef,
    cx: &mut Context<V>,
) -> AnyElement {
    let selector = format!("delete-{id}");
    let theme = cx.theme();
    let delete = row_action(cx)
        .hover(theme.danger)
        .hover_foreground(theme.danger_foreground)
        .active(theme.danger_active);
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            Button::new(SharedString::from(format!("del-btn-{id}")))
                .custom(delete)
                .active(|style| style.text_color(cx.theme().danger_foreground))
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

/// Open a folder on the board.
pub(in crate::manuscript) fn drill_button<V: EventEmitter<StoryEvent>>(
    section_id: &Slug,
    title: &str,
    cx: &mut Context<V>,
) -> AnyElement {
    let id = section_id.clone();
    let selector = format!("drill-{section_id}");
    let tip = format!("Open {title}");
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            Button::new(SharedString::from(format!("drill-btn-{section_id}")))
                .custom(row_action(cx))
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

/// Folder headings no longer show custom manuscript fields.
pub(in crate::manuscript) fn details<V: EventEmitter<StoryEvent>>(
    _section: &SectionRow,
    _cx: &mut Context<V>,
) -> Vec<AnyElement> {
    Vec::new()
}
