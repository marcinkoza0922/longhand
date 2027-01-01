//! Formatting and editorial tools. Each control targets its own pane's prose,
//! even when the title or another pane had keyboard focus.

mod color;
mod editorial;
mod font;
mod motion;
mod slide;
pub(crate) use motion::ToolbarMotion;
mod size;

pub(crate) use font::ToolbarFontPicker;
pub(crate) use size::ToolbarFontSize;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::draft::{Properties, edit::Change};

use super::{
    InsertImage, InsertSceneBreak, ProseEditor, ToggleBold, ToggleItalic, ToggleQuote, draft::*,
    prose_font, prose_size,
};

// Width in rem at which the labeled editorial row and insert buttons fit.
const NARROW: f32 = 31.;

fn group(cx: &App) -> Div {
    h_flex().flex_none().gap_px().px_1().border_l_1().border_color(cx.theme().border)
}

fn control(id: &'static str, child: impl IntoElement) -> Div {
    div().debug_selector(move || id.into()).flex_none().relative().child(child)
}

fn button(
    id: &'static str,
    icon: IconName,
    title: &'static str,
    action: &dyn Action,
    focus: &FocusHandle,
    cx: &App,
) -> Button {
    let dispatch = action.boxed_clone();
    let focus = focus.clone();
    Button::new(id)
        .ghost()
        .small()
        .tab_stop(false)
        .icon(icon)
        .accessibility_label(title)
        .tooltip(crate::keys::tooltip(title, action, cx))
        .on_click(move |_, window, cx| {
            focus.focus(window, cx);
            focus.dispatch_action(dispatch.as_ref(), window, cx);
        })
}

fn indicator(color: Hsla) -> Div {
    div().absolute().bottom_0().left_1().right_1().h(px(3.)).rounded_sm().bg(color)
}

fn text_color_button(ink: &str, name: &str, cx: &App) -> Button {
    let theme = cx.theme();
    let bar = h_flex().debug_selector(|| "fmt-color-bar".into()).w_full().h_1().rounded_sm();
    let bar = if ink == "Mixed" {
        bar.gap_0p5().children((0..3).map(|_| div().flex_1().h_full().bg(theme.foreground)))
    } else {
        bar.bg(color(ink, false, cx).unwrap_or(crate::theme::document::theme(cx).foreground))
            .border_1()
            .border_color(theme.foreground.opacity(0.25))
    };
    Button::new("fmt-color")
        .small()
        .ghost()
        .w_10()
        .px_0p5()
        .accessibility_label("Text color")
        .tooltip(format!("Text color · {name}"))
        .child(
            v_flex()
                .flex_none()
                .w_4()
                .items_center()
                .child(div().text_sm().font_semibold().line_height(rems(0.875)).child("A"))
                .child(bar),
        )
}

impl ProseEditor {
    /// Keep the prose selection highlighted while a toolbar popup or input
    /// holds keyboard focus.
    pub(super) fn keep_selection_with(&self, focus: Option<FocusHandle>, cx: &mut App) {
        self.state.update(cx, |s, cx| s.set_selection_focus(focus, cx));
    }

    /// Compact formatting controls (Bold, Italic, Block quote) embedded in the
    /// Notes section header of an entity sheet.
    pub(crate) fn inline_toolbar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.toolbar_motion.sample(window, cx);
        let opacity = self.toolbar_motion.inline_opacity();
        let focus = self.state.read(cx).focus_handle(cx);
        if self.toolbar_state.is_none() {
            self.toolbar_state = Some(self.current_format(cx));
        }
        let current = self.toolbar_state.as_ref().expect("computed above");
        let compact = |id, icon, title, action: &dyn Action| {
            let dispatch = action.boxed_clone();
            let focus = focus.clone();
            Button::new(id)
                .ghost()
                .xsmall()
                .tab_stop(false)
                .icon(icon)
                .accessibility_label(title)
                .tooltip(crate::keys::tooltip(title, action, cx))
                .on_click(move |_, window, cx| {
                    focus.focus(window, cx);
                    focus.dispatch_action(dispatch.as_ref(), window, cx);
                })
        };
        let toggle = |id, key, icon, title, action: &dyn Action| {
            let active = current.value(key) == "yes";
            let mixed = current.value(key) == "Mixed";
            let b = compact(id, icon, title, action)
                .selected(active)
                .toggled(active)
                .when(mixed, |b| b.tooltip(crate::keys::tooltip(&format!("{title} · Mixed"), action, cx)));
            control(id, b).when(mixed, |d| d.child(indicator(cx.theme().muted_foreground)))
        };
        h_flex()
            .opacity(opacity)
            .debug_selector(|| "format-toolbar".into())
            .flex_none()
            .items_center()
            .gap_0p5()
            .child(toggle("fmt-bold", "bold", IconName::Bold, "Bold", &ToggleBold))
            .child(toggle("fmt-italic", "italic", IconName::Italic, "Italic", &ToggleItalic))
            .child(div().mx_0p5().h(px(14.)).w(px(1.)).bg(cx.theme().border))
            .child(control(
                "fmt-quote",
                compact("fmt-quote", IconName::TextQuote, "Block quote", &ToggleQuote),
            ))
    }

    pub(crate) fn toolbar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let manuscript = self.title.is_some() || self.inline_boundaries;
        if !manuscript {
            return self.formatting_toolbar(f32::INFINITY, window, cx);
        }
        self.toolbar_motion.sample(window, cx);
        let settings = cx.try_global::<crate::menus::MenuToggles>().copied().unwrap_or_default().toolbars;
        self.toolbar_motion.prepare(settings);
        let moving = self.toolbar_motion.slide.moving();
        if self.toolbar_motion.slide_rows() && !self.inline {
            self.prepare_zoom(cx);
        }
        let bars = v_flex().relative().flex_none().w_full().bg(cx.theme().sidebar)
            .when(settings.hide_editorial && self.suggesting(), |bars| bars.child(self.suggesting_button(cx)));
        if settings.hide_formatting && settings.hide_editorial {
            return bars;
        }
        // The measurement belongs to the mounted view. Start at the pane width
        // so switching files never paints the compact layout on a wide pane.
        // docs/spec/workspace.md#ui-021
        let width = window.use_keyed_state("draft-toolbar-width", cx, |_, _| self.initial_toolbar_width);
        // A panel toggle already knows the width. Waiting for the measurement
        // would move the text down a row after the reflow anchor was consumed.
        let hint = self.toolbar_width_hint.take().or_else(|| moving.then_some(self.initial_toolbar_width));
        let destination = hint.unwrap_or(*width.read(cx));
        let available = destination / window.rem_size();
        let (start, end) = self.toolbar_motion.slide.edges;
        let editor = cx.weak_entity();
        let bars = bars.child(canvas(move |bounds, _, cx| {
            if *width.read(cx) != bounds.size.width {
                cx.defer(move |cx| {
                    if hint.is_some_and(|hint| hint != bounds.size.width) && let Some(editor) = editor.upgrade() {
                        editor.update(cx, |editor, cx| editor.prepare_zoom(cx));
                    }
                    width.update(cx, |width, cx| {
                        *width = bounds.size.width;
                        cx.notify();
                    });
                });
            }
        }, |_, (), _, _| ()).absolute().size_full());
        let rows = v_flex().relative().flex_none().w_full().bg(cx.theme().sidebar)
            .when(moving, |rows| rows.left(start).w(destination + end - start).overflow_hidden())
            .when(!settings.hide_formatting, |bars| {
                let content = (!self.suggesting()).then(|| self.formatting_toolbar(available, window, cx)
                    .when(moving, |row| row.border_color(cx.theme().sidebar).relative().left(-start).w(destination))
                    .into_any_element());
                bars.children(self.toolbar_motion.formatting(content, cx))
            })
            .when(!settings.hide_editorial, |bars| {
                let visible = (destination + end - start) / window.rem_size();
                let row = self.editorial_toolbar(available, cx).when(moving, |row| {
                    row.border_color(cx.theme().sidebar).w(destination).left(window.rem_size() * (editorial::inset(visible) - editorial::inset(available)))
                });
                bars.child(self.toolbar_motion.editorial(row, cx))
            });
        bars.child(self.toolbar_motion.stack(rows, self.suggesting()))
    }

    fn formatting_toolbar(&mut self, available: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let compact = available < 51.;
        let focus = self.state.read(cx).focus_handle(cx);
        let manuscript = self.title.is_some() || self.inline_boundaries;
        // Avoid parsing the document again on unrelated redraws (e.g. hover).
        if self.toolbar_state.is_none() {
            self.toolbar_state = Some(self.current_format(cx));
        }
        let font = prose_font(cx);
        let size = format!("{:.2}", f32::from(prose_size(cx).0) / super::draft::point(cx));
        let active_font = {
            let v = self.toolbar_state.as_ref().expect("computed above").value("font");
            if v.is_empty() { font.to_string() } else { v.to_owned() }
        };
        let active_size = {
            let v = self.toolbar_state.as_ref().expect("computed above").value("size");
            if v.is_empty() { size.trim_end_matches('0').trim_end_matches('.').to_owned() } else { v.to_owned() }
        };
        if manuscript {
            self.sync_font_picker(&active_font, window, cx);
            self.sync_size_input(&active_size, window, cx);
        }
        let current = self.toolbar_state.as_ref().expect("computed above");
        let toggle = |id, key, icon, title, action: &dyn Action| {
            let active = current.value(key) == "yes";
            let mixed = current.value(key) == "Mixed";
            let b = button(id, icon, title, action, &focus, cx)
                .selected(active)
                .toggled(active)
                .when(mixed, |b| b.tooltip(crate::keys::tooltip(&format!("{title} · Mixed"), action, cx)));
            control(id, b).when(mixed, |d| d.child(indicator(cx.theme().muted_foreground)))
        };
        let emphasis = h_flex()
            .flex_none()
            .gap_px()
            .child(toggle("fmt-bold", "bold", IconName::Bold, "Bold", &ToggleBold))
            .child(toggle("fmt-italic", "italic", IconName::Italic, "Italic", &ToggleItalic))
            .when(manuscript, |row| {
                row.child(toggle("fmt-underline", "underline", IconName::Underline, "Underline", &ToggleUnderline))
                    .child(toggle("fmt-strike", "strike", IconName::Strikethrough, "Strikethrough", &ToggleStrike))
                    .child(toggle("fmt-caps", "caps", IconName::CaseUpper, "Small caps", &ToggleSmallCaps))
            });
        let inserts = group(cx)
            .child(button("fmt-quote", IconName::TextQuote, "Block quote", &ToggleQuote, &focus, cx))
            .when(manuscript, |row| {
                row.child(button(
                    "fmt-image",
                    IconName::Image,
                    "Insert image…",
                    &InsertImage,
                    &focus,
                    cx,
                ))
                .child(button(
                    "fmt-break",
                    IconName::SeparatorHorizontal,
                    "Insert a scene break",
                    &InsertSceneBreak,
                    &focus,
                    cx,
                ))
            });
        let bar = h_flex()
            .debug_selector(|| "format-toolbar".into())
            .flex_none()
            .w_full()
            .flex_wrap()
            .justify_center()
            .gap_y_1()
            .px_1()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().sidebar);
        if !manuscript {
            return bar.child(emphasis).child(inserts);
        }
        let menu = |id, key, trigger: Button| {
            let editor = cx.weak_entity();
            let focus = focus.clone();
            control(
                id,
                trigger
                    .when(matches!(key, "line" | "align" | "insert"), |b| b.w_9())
                    .dropdown_caret(true)
                    .dropdown_menu(move |menu, _, cx| {
                        let Some(editor) = editor.upgrade() else { return menu };
                        let menu = menu.action_context(focus.clone()).scrollable(true).max_h(px(340.));
                        let menu_focus = menu.focus_handle(cx);
                        editor.update(cx, |e, cx| e.keep_selection_with(Some(menu_focus), cx));
                        choices(menu, key, &editor, cx)
                    }),
            )
        };
        let styles = menu(
            "fmt-style",
            "style",
            Button::new("fmt-style")
                .small()
                .accessibility_label("Style")
                .tooltip(format!("Text style · {}", current.style))
                .px_1p5()
                .child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .when(available >= NARROW, |row| row.child(
                            component::Icon::new(IconName::Pilcrow)
                                .xsmall()
                                .text_color(cx.theme().muted_foreground),
                        ))
                        .child(div().w(if compact { rems(3.25) } else { rems(5.5) }).truncate().child(current.style.clone())),
                ),
        );
        let fonts = h_flex()
            .flex_none()
            .gap_1()
            .px_1()
            .child(control("fmt-font", self.render_font_picker(&active_font, cx)))
            .child(control(
                "fmt-size",
                self.render_size_input(focus.clone(), |menu, editor, cx| choices(menu, "size", editor, cx), cx),
            ));
        let colors = group(cx)
            .child(control("fmt-color", self.color_menu(current.value("color"), cx)))
            .child(control(
                "fmt-clear",
                button("fmt-clear", IconName::RemoveFormatting, "Clear formatting", &ClearFormatting, &focus, cx),
            ));
        let align = match current.value("align") {
            "" => "left",
            value => value,
        };
        let paragraphs = group(cx)
            .when(compact, |row| {
                let icon = match align {
                    "center" => IconName::TextAlignCenter,
                    "right" => IconName::TextAlignEnd,
                    "justify" => IconName::TextAlignJustify,
                    _ => IconName::TextAlignStart,
                };
                row.child(menu("fmt-align", "align", Button::new("fmt-align").ghost().small()
                    .icon(icon).tooltip("Alignment").accessibility_label("Alignment")))
            })
            .when(!compact, |row| row.child(control(
                "fmt-left",
                button("fmt-left", IconName::TextAlignStart, "Align left", &AlignLeft, &focus, cx)
                    .selected(align == "left"),
            ))
            .child(control(
                "fmt-center",
                button("fmt-center", IconName::TextAlignCenter, "Center", &AlignCenter, &focus, cx)
                    .selected(align == "center"),
            ))
            .child(control(
                "fmt-right",
                button("fmt-right", IconName::TextAlignEnd, "Align right", &AlignRight, &focus, cx)
                    .selected(align == "right"),
            ))
            .child(control(
                "fmt-justify",
                button("fmt-justify", IconName::TextAlignJustify, "Justify", &Justify, &focus, cx)
                    .selected(align == "justify"),
            )))
            .child(menu(
                "fmt-spacing",
                "line",
                Button::new("fmt-spacing")
                    .ghost()
                    .small()
                    .icon(IconName::ListChevronsDownUp)
                    .tooltip("Line spacing and paragraph indents")
                    .accessibility_label("Paragraph"),
            ));
        let inserts = if available < NARROW { group(cx) } else { inserts };
        let inserts = inserts.child(menu(
            "fmt-insert",
            "insert",
            Button::new("fmt-insert").small().ghost().icon(IconName::Plus)
                .tooltip("Block quote, image, table, grid or scene break").accessibility_label("Insert"),
        ));
        bar.children(self.toolbar_motion.slide.groups([styles, fonts, emphasis, colors, paragraphs, inserts]))
    }
}

fn apply(item: PopupMenuItem, editor: &Entity<ProseEditor>, change: Change) -> PopupMenuItem {
    let editor = editor.downgrade();
    item.on_click(move |_, w, cx| {
        let Some(editor) = editor.upgrade() else { return };
        editor.update(cx, |e, cx| {
            e.format_draft(&change, w, cx);
            e.focus(w, cx);
        });
    })
}

pub(super) fn swatch_item(label: &str, ink: Hsla) -> PopupMenuItem {
    let name = label.to_owned();
    PopupMenuItem::element(move |_, _| {
        let selector = format!("swatch-{name}");
        h_flex().debug_selector(move || selector.clone()).gap_2()
            .child(div().size(px(14.)).rounded_sm().bg(ink)).child(name.clone())
    })
    .accessibility_label(label.to_owned())
}

fn choices(mut menu: PopupMenu, key: &str, editor: &Entity<ProseEditor>, cx: &App) -> PopupMenu {
    let state = editor.read(cx);
    let Some(current) = &state.toolbar_state else { return menu };
    let selected = match current.value(key) {
        "" if key == "color" => "auto",
        value => value,
    };
    let option = |menu: PopupMenu, label: &str, v: &str| {
        let mut p = Properties::default();
        if !p.set(key, v) {
            return menu;
        }
        let change = if key == "line" { Change::Paragraph(p) } else { Change::Character(p) };
        let item = color(v, key == "highlight", cx).map_or_else(|| PopupMenuItem::new(label.to_owned()), |ink| swatch_item(label, ink));
        menu.item(apply(item.checked(selected == v), editor, change))
    };
    match key {
        "insert" => menu
            .menu_with_icon("Block quote", IconName::TextQuote, Box::new(ToggleQuote))
            .menu_with_icon("Insert image…", IconName::Image, Box::new(InsertImage))
            .menu("Insert table…", Box::new(super::InsertTable))
            .menu("Insert grid…", Box::new(super::InsertGrid))
            .menu_with_icon("Insert a scene break", IconName::SeparatorHorizontal, Box::new(InsertSceneBreak)),
        "align" => menu
            .menu_with_check("Align left", matches!(selected, "" | "left"), Box::new(AlignLeft))
            .menu_with_check("Center", selected == "center", Box::new(AlignCenter))
            .menu_with_check("Align right", selected == "right", Box::new(AlignRight))
            .menu_with_check("Justify", selected == "justify", Box::new(Justify)),
        "style" => {
            let styles = &state.styles;
            let body = styles.get("body").map_or("Body", |s| s.name.as_str());
            menu = menu.menu_with_check(
                body.to_owned(),
                current.paragraph.as_deref() == Some("body"),
                Box::new(BodyStyle),
            );
            let mut para_styles: Vec<_> = styles.iter().filter(|(id, s)| *id != "body" && s.paragraph).collect();
            para_styles.sort_by(|(_, a), (_, b)| a.name.cmp(&b.name));
            for (id, style) in para_styles {
                let item = PopupMenuItem::new(style.name.clone()).checked(current.paragraph.as_ref() == Some(id));
                menu = menu.item(apply(item, editor, style_change(id, true)));
            }
            let mut char_styles: Vec<_> = styles.iter().filter(|(_, s)| !s.paragraph).collect();
            char_styles.sort_by(|(_, a), (_, b)| a.name.cmp(&b.name));
            if !char_styles.is_empty() {
                menu = menu.separator();
                for (id, style) in char_styles {
                    let item = PopupMenuItem::new(style.name.clone()).checked(current.character.as_ref() == Some(id));
                    menu = menu.item(apply(item, editor, style_change(id, false)));
                }
            }
            menu.separator()
                .menu("Create from selection…", Box::new(CreateStyle))
                .menu("Manage styles…", Box::new(ChooseStyle))
        }
        "size" => {
            for v in ["8", "9", "10", "11", "12", "14", "16", "18", "20", "24", "28", "36", "48", "72"] {
                menu = option(menu, v, v);
            }
            menu.separator().menu("Custom size…", Box::new(FontSize))
        }
        "line" => {
            for v in ["1", "1.15", "1.5", "2", "2.5", "3"] {
                menu = option(menu, &format!("{v}×"), v);
            }
            menu.separator()
                .menu("Line spacing…", Box::new(LineSpacing))
                .menu("Indents…", Box::new(ParagraphIndents))
                .menu("Paragraph spacing…", Box::new(ParagraphSpacing))
        }
        _ => {
            menu
        }
    }
}
