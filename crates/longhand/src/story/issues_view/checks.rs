//! Shared proofreading actions for Issues and Review.
use super::*;
use gpui_kit::component::{Disableable as _, Sizable as _, button::Button, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use longhand_core::language::{DiagnosticKind, Fix};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Proofread {
    Apply(Fix),
    Suggest(Fix),
    Batch(usize),
    Dictionary,
    Lexicon,
    Ignore,
    Review,
}

pub(crate) fn check_buttons<T: 'static>(
    row: &Rc<Row>,
    writable: bool,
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
            .outline()
            .label(label)
            .disabled(!writable && !matches!(action, Proofread::Review))
            .on_click(cx.listener(move |this, _, _, cx| send(this, row.clone(), action.clone(), cx)))
    };
    let mut body = v_flex().gap_2().child(diagnostic.rule.clone());
    if row.linked.is_some() {
        return body.child(button(
            "review-suggestion".into(),
            "Review suggestion".into(),
            Proofread::Review,
        ));
    }
    for (ix, fix) in diagnostic.fixes.iter().enumerate() {
        body = body.child(
            h_flex()
                .flex_wrap()
                .gap_1()
                .child(button(
                    format!("fix-{ix}").into(),
                    fix.label.clone().into(),
                    Proofread::Apply(fix.clone()),
                ))
                .child(button(
                    format!("suggest-{ix}").into(),
                    "Suggest this change".into(),
                    Proofread::Suggest(fix.clone()),
                )),
        );
    }
    let tools = if diagnostic.kind == DiagnosticKind::Spelling {
        h_flex()
            .flex_wrap()
            .gap_1()
            .child(button(
                "dictionary".into(),
                "Add to dictionary".into(),
                Proofread::Dictionary,
            ))
            .when(row.has_languages, |line| {
                line.child(button(
                    "lexicon".into(),
                    "Add to language lexicon…".into(),
                    Proofread::Lexicon,
                ))
            })
    } else {
        h_flex().child(
            button("ignore".into(), "Ignore in this project".into(), Proofread::Ignore)
                .tooltip("Ignore this rule on the same wording throughout the project"),
        )
    };
    body.child(tools).when(row.fixable > 0, |body| {
        body.child(if row.fixable == 1 {
            "Use the first fix for 1 result in this document.".to_owned()
        } else {
            format!("Use the first fix for each of {} results in this document.", row.fixable)
        })
        .child(button(
            "batch".into(),
            "Turn into suggestions".into(),
            Proofread::Batch(row.fixable),
        ))
    })
}
