//! Live visual previews of how the Project hierarchy, Inspector and Codex
//! entry sheets look with the schema currently being edited.

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Project;
use longhand_core::entity::EntityType;
use longhand_core::fields::{Field, FieldKind};
use longhand_core::num::LossyFrom;

use super::Page;

/// Live miniature preview of the Project binder hierarchy.
pub(super) fn project_binder_preview(
    page: &Page,
    p: &Project,
    highlight_level: Option<&longhand_core::Slug>,
    highlight_scene: bool,
    cx: &Context<Page>,
) -> Div {
    let theme = cx.theme();
    let [project_color, _] = crate::theme::section_colors(cx);
    let levels = p.levels();
    let mut lines: Vec<AnyElement> = Vec::new();
    lines.push(
        h_flex()
            .gap_1p5()
            .px_1p5()
            .py_0p5()
            .child(Icon::empty().path(LucideIcon::BookOpen.path()).xsmall().text_color(project_color))
            .child(div().text_xs().font_semibold().text_color(project_color).child("Project"))
            .into_any_element(),
    );
    for (ix, level) in levels.iter().enumerate() {
        let name = page.live_level_name(&level.id, &level.name, cx);
        let active = highlight_level == Some(&level.id);
        let indent = px(12. + f32::lossy_from(ix) * 14.);
        let mut tags = Vec::new();
        if level.role.is_some() {
            tags.push("separate manuscript");
        } else if !levels.is_lowest(&level.id) {
            tags.push(if level.required { "required" } else { "optional" });
            if !level.in_book {
                tags.push("not exported");
            }
        }
        let tag_str = tags.join(" · ");
        lines.push(
            h_flex()
                .pl(indent)
                .pr_2()
                .py_0p5()
                .gap_1p5()
                .rounded_sm()
                .when(active, |row| row.bg(theme.list_active))
                .child(Icon::empty().path(LucideIcon::Folder.path()).xsmall().text_color(project_color))
                .child(div().text_xs().font_semibold().child(format!("{name} 1")))
                .when(!tag_str.is_empty(), |row| {
                    row.child(div().text_xs().text_color(theme.muted_foreground).child(tag_str))
                })
                .into_any_element(),
        );
    }
    let scene_indent = px(12. + f32::lossy_from(levels.count()) * 14.);
    lines.push(
        h_flex()
            .pl(scene_indent)
            .pr_2()
            .py_0p5()
            .gap_1p5()
            .rounded_sm()
            .when(highlight_scene, |row| row.bg(theme.list_active))
            .child(Icon::empty().path(LucideIcon::FileText.path()).xsmall().text_color(theme.muted_foreground))
            .child(div().text_xs().child("Opening scene"))
            .into_any_element(),
    );
    preview_box("Binder preview", lines, cx)
}

/// Live miniature preview of the Inspector form for a Level or Scene.
pub(super) fn form_preview(
    heading: &str,
    builtin: &[(&str, &str)],
    fields: &[Field],
    highlight_key: Option<&str>,
    cx: &Context<Page>,
) -> Div {
    let theme = cx.theme();
    let mut rows: Vec<AnyElement> = Vec::new();
    for (label, sample) in builtin {
        rows.push(sample_field_row(label, sample, "", false, theme));
    }
    if fields.is_empty() && builtin.is_empty() {
        rows.push(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("No custom fields yet. Add a field to see how it appears here.")
                .into_any_element(),
        );
    }
    for field in fields {
        let active = highlight_key == Some(field.key.as_str());
        let sample = sample_control_text(field);
        rows.push(sample_field_row(&field.name, &sample, &field.help, active, theme));
    }
    preview_box(heading, rows, cx)
}

/// Live miniature preview of all Codex types in the binder.
pub(super) fn codex_root_preview(page: &Page, p: &Project, cx: &Context<Page>) -> Div {
    let theme = cx.theme();
    let [_, codex_color] = crate::theme::section_colors(cx);
    let mut lines: Vec<AnyElement> = Vec::new();
    lines.push(
        h_flex()
            .gap_1p5()
            .px_1p5()
            .py_0p5()
            .child(Icon::empty().path(LucideIcon::Library.path()).xsmall().text_color(codex_color))
            .child(div().text_xs().font_semibold().text_color(codex_color).child("Codex"))
            .into_any_element(),
    );
    for (id, ty) in p.entity_types() {
        let (_name, plural, icon, groups) = page.live_type_snapshot(id, ty, cx);
        let label = capitalize(&plural);
        lines.push(
            h_flex()
                .pl(px(14.))
                .py_0p5()
                .gap_1p5()
                .child(Icon::empty().path(crate::assets::type_icon(icon.as_deref())).xsmall().text_color(codex_color))
                .child(div().text_xs().font_semibold().child(label))
                .when(!groups.is_empty(), |row| {
                    row.child(div().text_xs().text_color(theme.muted_foreground).child(groups.join(" · ")))
                })
                .into_any_element(),
        );
    }
    if lines.len() == 1 {
        lines.push(
            div()
                .pl(px(14.))
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("Empty Codex — add a type to organize entries.")
                .into_any_element(),
        );
    }
    preview_box("Binder preview", lines, cx)
}

/// Live miniature preview of one Codex type in the binder and as an entry sheet.
pub(super) fn codex_type_preview(
    page: &Page,
    id: &longhand_core::Slug,
    ty: &EntityType,
    fields: &[Field],
    highlight_key: Option<&str>,
    cx: &Context<Page>,
) -> Div {
    let theme = cx.theme();
    let [_, codex_color] = crate::theme::section_colors(cx);
    let (name, plural, icon, groups) = page.live_type_snapshot(id, ty, cx);
    let mut binder_lines: Vec<AnyElement> = Vec::new();
    binder_lines.push(
        h_flex()
            .gap_1p5()
            .child(Icon::empty().path(crate::assets::type_icon(icon.as_deref())).xsmall().text_color(codex_color))
            .child(div().text_xs().font_semibold().child(capitalize(&plural)))
            .child(div().text_xs().text_color(theme.muted_foreground).child(format!("codex/{plural}/")))
            .into_any_element(),
    );
    for group in groups.iter().take(4) {
        binder_lines.push(
            div()
                .pl(px(18.))
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(format!("▸ {group}"))
                .into_any_element(),
        );
    }
    let mut sheet_lines: Vec<AnyElement> = Vec::new();
    sheet_lines.push(
        h_flex()
            .gap_2()
            .pb_1()
            .border_b_1()
            .border_color(theme.border)
            .child(div().text_sm().font_semibold().child(format!("Sample {name}")))
            .when(!groups.is_empty(), |row| {
                let first = groups.first().cloned().unwrap_or_default();
                row.child(
                    div()
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .border_1()
                        .border_color(theme.border)
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(format!("{first} ▾")),
                )
            })
            .into_any_element(),
    );
    if fields.is_empty() {
        sheet_lines.push(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("No fields yet — entries will show only their name and prose notes.")
                .into_any_element(),
        );
    } else {
        for field in fields {
            let active = highlight_key == Some(field.key.as_str());
            sheet_lines.push(sample_field_row(&field.name, &sample_control_text(field), &field.help, active, theme));
        }
    }
    v_flex()
        .gap_2()
        .child(preview_box("Binder preview", binder_lines, cx))
        .child(preview_box("Entry preview", sheet_lines, cx))
}

fn preview_box(title: &str, rows: Vec<AnyElement>, cx: &Context<Page>) -> Div {
    let theme = cx.theme();
    v_flex()
        .gap_1()
        .p_3()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.sidebar)
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(theme.muted_foreground)
                .pb_1()
                .child(title.to_uppercase()),
        )
        .children(rows)
}

fn sample_field_row(
    label: &str,
    sample: &str,
    help: &str,
    highlight: bool,
    theme: &component::Theme,
) -> AnyElement {
    v_flex()
        .px_1p5()
        .py_1()
        .rounded_sm()
        .when(highlight, |row| row.bg(theme.list_active))
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .w(px(120.))
                        .flex_none()
                        .text_xs()
                        .font_semibold()
                        .truncate()
                        .child(if label.is_empty() { "Unnamed field".to_owned() } else { label.to_owned() }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .border_1()
                        .border_color(theme.input)
                        .bg(theme.background)
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .truncate()
                        .child(sample.to_owned()),
                ),
        )
        .when(!help.is_empty(), |row| {
            row.child(div().pl(px(128.)).pt_0p5().text_xs().text_color(theme.muted_foreground).child(help.to_owned()))
        })
        .into_any_element()
}

fn sample_control_text(field: &Field) -> String {
    match field.kind {
        FieldKind::Text => "Short text…".into(),
        FieldKind::Longtext => "Multi-line notes…".into(),
        FieldKind::Number => match (field.min, field.max) {
            (Some(a), Some(b)) => format!("{a} – {b}"),
            (Some(a), None) => format!("≥ {a}"),
            (None, Some(b)) => format!("≤ {b}"),
            (None, None) => "Number…".into(),
        },
        FieldKind::Bool => "— / Yes / No ▾".into(),
        FieldKind::Enum => {
            let suffix = if field.multiple { " (multiple)" } else { " ▾" };
            if field.options.is_empty() {
                format!("Choices…{suffix}")
            } else {
                let first: Vec<&str> = field.options.iter().take(3).map(String::as_str).collect();
                format!("{}{suffix}", first.join(", "))
            }
        }
        FieldKind::List => "Comma-separated values…".into(),
        FieldKind::Date => "Date (e.g. 14 March 1182)…".into(),
        FieldKind::Ref => {
            let target = field.to.as_ref().map_or("any Codex entry", |s| s.as_str());
            if field.multiple { format!("Pick {target} (+ multiple)…") } else { format!("Pick {target}…") }
        }
        FieldKind::Scene => {
            if field.multiple { "Pick scenes…".into() } else { "Pick a scene…".into() }
        }
        FieldKind::Section => {
            let target = field.to.as_ref().map_or("any section", |s| s.as_str());
            if field.multiple { format!("Pick {target} (+ multiple)…") } else { format!("Pick {target}…") }
        }
    }
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
