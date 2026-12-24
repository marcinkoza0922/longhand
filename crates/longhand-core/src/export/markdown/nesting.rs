//! Emphasis made simple before it is written: `*`s that touch are read as
//! one run, so emphasis inside emphasis of its own kind, or right after it,
//! can't always be written so that it reads back.

use crate::manuscript::Inline;

/// The kinds of emphasis around some text.
#[derive(Clone, Copy, Default)]
struct Around {
    emphasis: bool,
    strong: bool,
}

/// `content` looking the same, without emphasis inside its own kind (it
/// changes nothing), and with neighbours of the same kind joined.
pub(super) fn simplified(content: &[Inline]) -> Vec<Inline> {
    let mut out = Vec::new();
    simplify(content, Around::default(), &mut out);
    out
}

fn simplify(content: &[Inline], around: Around, out: &mut Vec<Inline>) {
    let inner = |content: &[Inline], around: Around| {
        let mut out = Vec::new();
        simplify(content, around, &mut out);
        out
    };
    for inline in content {
        match inline {
            Inline::Emphasis(c) if around.emphasis => simplify(c, around, out),
            Inline::Strong(c) if around.strong => simplify(c, around, out),
            Inline::Emphasis(c) => push(out, Inline::Emphasis(inner(c, Around { emphasis: true, ..around }))),
            Inline::Strong(c) => push(out, Inline::Strong(inner(c, Around { strong: true, ..around }))),
            Inline::Styled(b, p, c) => push(out, Inline::Styled(*b, p.clone(), inner(c, around))),
            Inline::SmallCaps(c) => push(out, Inline::SmallCaps(inner(c, around))),
            Inline::Text(_) | Inline::Image(_) | Inline::Note(_) | Inline::LineBreak | Inline::Raw(_) => {
                push(out, inline.clone())
            }
        }
    }
}

/// Add `inline`, joined to the last one if they are of the same kind.
fn push(out: &mut Vec<Inline>, inline: Inline) {
    match (out.last_mut(), inline) {
        (Some(Inline::Text(last)), Inline::Text(text)) => last.push_str(&text),
        (Some(Inline::Emphasis(last)), Inline::Emphasis(content))
        | (Some(Inline::Strong(last)), Inline::Strong(content)) => {
            for inline in content {
                push(last, inline);
            }
        }
        (_, Inline::Emphasis(content) | Inline::Strong(content)) if content.is_empty() => {}
        (_, inline) => out.push(inline),
    }
}
