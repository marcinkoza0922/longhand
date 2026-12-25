//! Formatting at the selection. Each control targets its own pane's prose,
//! even when the title or another pane had keyboard focus.

mod font;
mod size;

pub(crate) use font::ToolbarFontPicker;
pub(crate) use size::ToolbarFontSize;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::draft::{Properties, edit::Change};

use super::{
    InsertImage, InsertSceneBreak, SceneEditor, ToggleBold, ToggleItalic, ToggleQuote, draft::*,
    prose_font, prose_size,
};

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

impl SceneEditor {
    /// Keep the prose selection highlighted while a toolbar popup or input
    /// holds keyboard focus.
    pub(super) fn keep_selection_with(&self, focus: Option<FocusHandle>, cx: &mut App) {
        self.state.update(cx, |s, cx| s.set_selection_focus(focus, cx));
    }

    /// Compact formatting controls (Bold, Italic, Block quote) embedded in the
    /// Notes section header of an entity sheet.
    pub(crate) fn inline_toolbar(&mut self, cx: &mut Context<Self>) -> Div {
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
        let focus = self.state.read(cx).focus_handle(cx);
        let scene = self.title.is_some() || self.inline_boundaries;
        // Avoid parsing the scene again on unrelated redraws (e.g. hover).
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
        if scene {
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
            .when(scene, |row| {
                row.child(toggle("fmt-underline", "underline", IconName::Underline, "Underline", &ToggleUnderline))
                    .child(toggle("fmt-strike", "strike", IconName::Strikethrough, "Strikethrough", &ToggleStrike))
                    .child(toggle("fmt-caps", "caps", IconName::CaseUpper, "Small caps", &ToggleSmallCaps))
            });
        let inserts = group(cx)
            .child(button("fmt-quote", IconName::TextQuote, "Block quote", &ToggleQuote, &focus, cx))
            .when(scene, |row| {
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
        if !scene {
            return bar.child(emphasis).child(inserts);
        }
        let menu = |id, key, trigger: Button| {
            let editor = cx.weak_entity();
            let focus = focus.clone();
            control(
                id,
                trigger
                    .when(matches!(key, "line" | "color" | "highlight"), |b| b.w(px(36.)))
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
        let value = |key, fallback| match current.value(key) {
            "" => fallback,
            v => v,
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
                        .child(
                            component::Icon::new(IconName::Pilcrow)
                                .xsmall()
                                .text_color(cx.theme().muted_foreground),
                        )
                        .child(div().w(px(88.)).truncate().child(current.style.clone())),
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
        let palette = |id, key, icon, title: &'static str| {
            let v = current.value(key);
            let tip = if v.is_empty() { title.to_owned() } else { format!("{title} · {v}") };
            menu(id, key, Button::new(id).small().ghost().icon(icon).accessibility_label(title).tooltip(tip))
                .when_some(color(v), |d, c| d.child(indicator(c)))
        };
        let colors = group(cx)
            .child(palette("fmt-color", "color", IconName::Baseline, "Text color"))
            .child(palette("fmt-highlight", "highlight", IconName::Highlighter, "Highlight color"))
            .child(control(
                "fmt-clear",
                button("fmt-clear", IconName::RemoveFormatting, "Clear formatting", &ClearFormatting, &focus, cx),
            ));
        let align = value("align", "left");
        let paragraphs = group(cx)
            .child(control(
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
            ))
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
        bar.child(styles).child(fonts).child(emphasis).child(colors).child(paragraphs).child(inserts)
    }
}

fn apply(item: PopupMenuItem, editor: &Entity<SceneEditor>, change: Change) -> PopupMenuItem {
    let editor = editor.downgrade();
    item.on_click(move |_, w, cx| {
        let Some(editor) = editor.upgrade() else { return };
        editor.update(cx, |e, cx| {
            if let Change::Character(p) = &change {
                Screen::remember(p, cx);
            }
            e.format_draft(&change, w, cx);
            e.focus(w, cx);
        });
    })
}

fn choices(mut menu: PopupMenu, key: &str, editor: &Entity<SceneEditor>, cx: &App) -> PopupMenu {
    let scene = editor.read(cx);
    let Some(current) = &scene.toolbar_state else { return menu };
    let selected = match current.value(key) {
        "" if matches!(key, "highlight" | "color") => "auto",
        value => value,
    };
    let option = |menu: PopupMenu, label: &str, v: &str| {
        let mut p = Properties::default();
        if !p.set(key, v) {
            return menu;
        }
        let change = if key == "line" { Change::Paragraph(p) } else { Change::Character(p) };
        let label = label.to_owned();
        let item = if let Some(ink) = color(v) {
            let name = label.clone();
            PopupMenuItem::element(move |_, _| {
                h_flex().gap_2().child(div().size(px(14.)).rounded_sm().bg(ink)).child(label.clone())
            })
            .accessibility_label(name)
        } else {
            PopupMenuItem::new(label)
        };
        menu.item(apply(item.checked(selected == v), editor, change))
    };
    match key {
        "style" => {
            let styles = &scene.styles;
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
            menu = option(menu, "Automatic", "auto");
            for (label, v) in SWATCHES {
                menu = option(menu, label, v);
            }
            for v in Screen::current(cx).colors {
                if !SWATCHES.iter().any(|(_, hex)| *hex == v) {
                    menu = option(menu, &v, &v);
                }
            }
            if key == "color" {
                menu.separator().menu("Custom color…", Box::new(TextColor))
            } else {
                menu.separator().menu("Custom highlight…", Box::new(HighlightColor))
            }
        }
    }
}
