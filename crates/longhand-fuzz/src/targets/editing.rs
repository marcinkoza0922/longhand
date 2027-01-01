//! `editing`: the editor's commands on Markdown source (format toggles,
//! scene breaks, quotes, autocorrect), and `motions`: modal editing's motions
//! and text objects.

use longhand_core::motion::{self, Motion, Object, Text};
use longhand_core::{autocorrect, format, markdown};

use crate::check;
use crate::input::Input;

/// Input: a command, a selection (4 bytes), the text.
pub fn run(data: &[u8]) {
    let mut input = Input::new(data);
    let command = input.choice(11);
    let mut header = input.header(4);
    let Some(text) = input.text() else { return };
    let selection = header.range(text);
    let edit = match command {
        0 => format::toggle_inline(text, selection.clone(), format::Inline::Emphasis),
        1 => format::toggle_inline(text, selection.clone(), format::Inline::Strong),
        2 => format::insert_scene_break(text, selection.start),
        3 => format::toggle_quote(text, selection.clone()),
        5 => format::prose::replace(text, selection, "\n\n", None),
        6 => format::prose::replace(text, selection, "", Some(true)),
        7 => format::prose::replace(text, selection, "", Some(false)),
        8 => {
            let fragment = format::prose::fragment(text, selection.clone());
            format::prose::replace(text, selection, &fragment, None)
        }
        9 => {
            let Some(edit) = format::toggle_visible_break(text, selection.start) else { return };
            assert!(edit.range.contains(&selection.start) || edit.range.end == selection.start);
            edit
        }
        10 => format::prose::change(text, selection),
        _ => {
            if let Some(correction) = autocorrect::correct(text, selection.start) {
                check::in_text(text, &correction.range, "autocorrect");
                assert_eq!(correction.range.end, selection.start, "a correction ends at the cursor");
            }
            return;
        }
    };
    let after = check::spliced(text, &edit.range, &edit.text);
    check::in_text(&after, &edit.selection, "the selection after the edit");
    assert_eq!(edit.apply(text), after);
}

const MOTIONS: &[Motion] = &[
    Motion::Left,
    Motion::Right,
    Motion::NextWordStart,
    Motion::NextLongWordStart,
    Motion::PrevWordStart,
    Motion::PrevLongWordStart,
    Motion::NextWordEnd,
    Motion::NextLongWordEnd,
    Motion::NextSentence,
    Motion::PrevSentence,
    Motion::NextParagraph,
    Motion::PrevParagraph,
    Motion::LineStart,
    Motion::FirstNonBlank,
    Motion::LineEnd,
    Motion::DocumentStart,
    Motion::DocumentEnd,
];

const OBJECTS: &[Object] = &[
    Object::Word,
    Object::LongWord,
    Object::Sentence,
    Object::Paragraph,
    Object::Dialogue,
    Object::Line,
    Object::Scene,
];

/// Input: whether markers are hidden, a count, a position (2 bytes), the text.
pub fn motions(data: &[u8]) {
    let mut input = Input::new(data);
    let hide = input.flag();
    let count = input.choice(10);
    let mut header = input.header(2);
    let Some(source) = input.text() else { return };
    let at = header.position(source);
    let hidden: Vec<_> =
        if hide { markdown::concealed(source).into_iter().map(|c| c.range).collect() } else { Vec::new() };
    let text = Text::new(source, &hidden);
    for &m in MOTIONS {
        check::position(source, motion::apply(&text, at, m, count), &format!("{m:?} × {count} from {at}"));
    }
    for &object in OBJECTS {
        for around in [false, true] {
            if let Some(range) = motion::object(&text, at, object, around) {
                check::in_text(source, &range, &format!("{object:?} at {at}, around: {around}"));
            }
        }
        if let Some(range) = motion::around_cursor(&text, at, object) {
            check::in_text(source, &range, &format!("{object:?} around the cursor at {at}"));
        }
    }
    let target = source.chars().next_back().unwrap_or('a');
    for (forward, till) in [(false, false), (false, true), (true, false), (true, true)] {
        if let Some(found) = motion::find(&text, at, target, forward, till, count) {
            check::position(source, found, &format!("find {target:?} from {at}"));
        }
    }
    for down in [false, true] {
        check::in_text(source, &motion::lines(&text, at, count, down), &format!("{count} lines from {at}"));
    }
}
