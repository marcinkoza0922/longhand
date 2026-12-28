//! Shared proofreading actions for Issues and Review.
use super::*;
use gpui_kit::component::{Disableable as _, Sizable as _, button::Button, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use longhand_core::language::{DiagnosticKind, Fix};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Proofread {
    Apply(Fix),
    Dictionary,
    Lexicon,
    Ignore,
    Here,
    Stop,
    Review,
}

pub(crate) fn check_buttons<T: 'static>(
    row: &Rc<Row>,
    writable: bool,
    compact: bool,
    cx: &Context<T>,
    send: fn(&mut T, Rc<Row>, Proofread, &mut Context<T>),
) -> Div {
    let Some(diagnostic) = &row.diagnostic else {
        return div();
    };
    let button = |id: SharedString, label: SharedString, action: Proofread| {
        let row = row.clone();
        Button::new(id)
            .small()
            .map(|b| {
                if compact {
                    b.w_full().label(label)
                } else {
                    b.max_w_full()
                        .h_auto()
                        .min_h_6()
                        .accessibility_label(label.clone())
                        .child(div().min_w_0().whitespace_normal().child(label))
                }
            })
            .outline()
            .disabled(!writable && !matches!(action, Proofread::Review))
            .on_click(
                cx.listener(move |this, _, _, cx| send(this, row.clone(), action.clone(), cx)),
            )
    };
    let mut body = v_flex()
        .gap_2()
        .when(!compact, |body| body.items_start())
        .child(diagnostic.rule.clone());
    if row.ignored.is_some() {
        return body.child(button(
            "stop".into(),
            "Stop ignoring".into(),
            Proofread::Stop,
        ));
    }
    if row.linked.is_some() {
        return body.child(button(
            "review-suggestion".into(),
            "Review suggestion".into(),
            Proofread::Review,
        ));
    }
    let mut fixes = h_flex().flex_wrap().gap_1().max_w_full();
    for (ix, fix) in diagnostic.fixes.iter().enumerate() {
        let fix = button(
            format!("fix-{ix}").into(),
            fix.label.clone().into(),
            Proofread::Apply(fix.clone()),
        );
        if compact {
            body = body.child(fix);
        } else {
            fixes = fixes.child(fix);
        }
    }
    if !compact && !diagnostic.fixes.is_empty() {
        body = body.child(fixes);
    }
    let here = button("here".into(), "Ignore here".into(), Proofread::Here)
        .tooltip(crate::editor::diagnostics::HERE);
    let mut tools = h_flex().flex_wrap().gap_1().max_w_full();
    if compact {
        body = body.child(here);
    } else {
        tools = tools.child(here);
    }
    let tools = if diagnostic.kind == DiagnosticKind::Spelling {
        tools
            .when(compact, |line| line.flex_col())
            .child(
                button(
                    "dictionary".into(),
                    "Add to dictionary".into(),
                    Proofread::Dictionary,
                )
                .tooltip(crate::editor::diagnostics::DICTIONARY),
            )
            .when(row.has_languages, |line| {
                line.child(
                    button(
                        "lexicon".into(),
                        "Add to language lexicon…".into(),
                        Proofread::Lexicon,
                    )
                    .tooltip(crate::editor::diagnostics::LEXICON),
                )
            })
    } else {
        tools.child(
            button(
                "ignore".into(),
                "Ignore in this project".into(),
                Proofread::Ignore,
            )
            .tooltip(crate::editor::diagnostics::PROJECT),
        )
    };
    body.child(tools.when(compact, |line| line.mt_1()))
}
