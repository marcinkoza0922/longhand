//! Motions and text objects on marked-up text, where `|` marks the cursor.

use super::*;

/// Run a motion on `text` where `|` marks the cursor; return the text
/// with `|` at the result.
fn go(marked: &str, motion: Motion) -> String {
    go_n(marked, motion, 1)
}

fn go_n(marked: &str, motion: Motion, count: usize) -> String {
    let at = marked.find('|').unwrap();
    let text = marked.replacen('|', "", 1);
    let to = apply(&Text::new(&text, &[]), at, motion, count);
    format!("{}|{}", &text[..to], &text[to..])
}

/// The object at `|`, shown with brackets.
fn obj(marked: &str, object: Object, around: bool) -> String {
    let at = marked.find('|').unwrap();
    let text = marked.replacen('|', "", 1);
    let r = super::object(&Text::new(&text, &[]), at, object, around).unwrap();
    format!("{}[{}]{}", &text[..r.start], &text[r.start..r.end], &text[r.end..])
}

#[test]
fn word_motions() {
    use Motion::*;
    assert_eq!(go("|The ship came in.", NextWordStart), "The |ship came in.");
    assert_eq!(go("The ship came |in.", NextWordStart), "The ship came in|.");
    assert_eq!(go("The ship came |in.", NextLongWordStart), "The ship came in.|");
    assert_eq!(go("The ship |came in.", PrevWordStart), "The |ship came in.");
    assert_eq!(go("The sh|ip came in.", PrevWordStart), "The |ship came in.");
    assert_eq!(go("The |ship came in.", NextWordEnd), "The shi|p came in.");
    assert_eq!(go("The shi|p came in.", NextWordEnd), "The ship cam|e in.");
    assert_eq!(go_n("|The ship came in.", NextWordStart, 3), "The ship came |in.");
    // Across paragraphs, without stopping on the blank line.
    assert_eq!(go("One |two.\n\nThree.", NextLongWordStart), "One two.\n\n|Three.");
}

#[test]
fn apostrophes_belong_to_words() {
    use Motion::*;
    assert_eq!(go("|Mara's ship", NextWordStart), "Mara's |ship");
    assert_eq!(go("|Mara’s ship", NextWordStart), "Mara’s |ship");
    // A closing quote is not an apostrophe.
    assert_eq!(go("'|Yes' she", NextWordStart), "'Yes|' she");
}

#[test]
fn hidden_markers_are_skipped() {
    let text = "A *quiet* day.";
    let t = Text::new(text, &[2..3, 8..9]);
    assert_eq!(apply(&t, 0, Motion::NextWordStart, 1), 3, "lands on q, not on *");
    assert_eq!(apply(&t, 3, Motion::NextWordStart, 1), 10, "then on day");
    assert_eq!(apply(&t, 3, Motion::NextWordEnd, 1), 7, "the t of quiet");
    // Without hiding, the marker is punctuation, as in Vim.
    assert_eq!(apply(&Text::new(text, &[]), 0, Motion::NextWordStart, 1), 2);
}

#[test]
fn line_motions() {
    use Motion::*;
    assert_eq!(go("One.\n  Two th|ree.\nFour.", LineStart), "One.\n|  Two three.\nFour.");
    assert_eq!(go("One.\n  Two th|ree.\nFour.", FirstNonBlank), "One.\n  |Two three.\nFour.");
    assert_eq!(go("One.\n  Two th|ree.\nFour.", LineEnd), "One.\n  Two three|.\nFour.");
    assert_eq!(go("One.\n|\nFour.", LineEnd), "One.\n|\nFour.", "an empty line stays put");
    assert_eq!(go("One.\n\nTw|o.", DocumentStart), "|One.\n\nTwo.");
    assert_eq!(go("O|ne.\n\nTwo.", DocumentEnd), "One.\n\n|Two.");
    assert_eq!(go("Ab|c\nd", Right), "Abc|\nd");
    assert_eq!(go("Abc|\nd", Right), "Abc|\nd", "h and l stay on the line");
    assert_eq!(go("Abc\n|d", Left), "Abc\n|d");
}

#[test]
fn sentence_motions() {
    use Motion::*;
    let text = "|Mr. Hale came in. “Is she here?” he asked. Nobody answered…\n\nLater.";
    assert_eq!(go(text, NextSentence), "Mr. Hale came in. |“Is she here?” he asked. Nobody answered…\n\nLater.");
    assert_eq!(
        go_n(text, NextSentence, 2),
        "Mr. Hale came in. “Is she here?” he asked. |Nobody answered…\n\nLater.",
        "a question inside a quote followed by a lowercase tag still ends the sentence"
    );
    assert_eq!(go_n(text, NextSentence, 4), "Mr. Hale came in. “Is she here?” he asked. Nobody answered…\n\n|Later.");
    assert_eq!(go("One. Two. Thr|ee.", PrevSentence), "One. Two. |Three.");
    assert_eq!(go("One. Two. |Three.", PrevSentence), "One. |Two. Three.");
}

#[test]
fn paragraph_motions() {
    use Motion::*;
    let text = "One a.\nOne b.\n\n\nT|wo.\n\nThree.";
    assert_eq!(go(text, NextParagraph), "One a.\nOne b.\n\n\nTwo.\n\n|Three.");
    assert_eq!(go(text, PrevParagraph), "One a.\nOne b.\n\n\n|Two.\n\nThree.", "first to this paragraph's start");
    assert_eq!(go("One a.\nOne b.\n\n\n|Two.", PrevParagraph), "|One a.\nOne b.\n\n\nTwo.");
    assert_eq!(go("One.\n\n|Two.", PrevParagraph), "|One.\n\nTwo.");
}

#[test]
fn find_on_the_line() {
    let text = "|She said, “No, no.” Then\nno.";
    let at = 0;
    let plain = text.replace('|', "");
    let t = Text::new(&plain, &[]);
    let find = |c, fwd, till, n| super::find(&t, at, c, fwd, till, n).map(|b| &plain[b..]);
    assert_eq!(find(',', true, false, 1), Some(", “No, no.” Then\nno."));
    assert_eq!(find(',', true, false, 2), Some(", no.” Then\nno."));
    assert_eq!(find(',', true, true, 1), Some("d, “No, no.” Then\nno."));
    assert_eq!(find('.', true, false, 2), None, "not past the line");
    let back = |c, till, n| super::find(&t, plain.find("Then").unwrap(), c, false, till, n).map(|b| &plain[b..]);
    assert_eq!(back('o', false, 1), Some("o.” Then\nno."));
    assert_eq!(back('o', true, 1), Some(".” Then\nno."));
    // Repeating t doesn't get stuck next to the same character.
    assert_eq!(super::find(&t, 7, ',', true, true, 1).map(|b| &plain[b..]), Some("o, no.” Then\nno."));
}

#[test]
fn word_objects() {
    assert_eq!(obj("The sh|ip came", Object::Word, false), "The [ship] came");
    assert_eq!(obj("The sh|ip came", Object::Word, true), "The [ship ]came");
    assert_eq!(obj("The ship ca|me", Object::Word, true), "The ship[ came]", "no space after: take the space before");
    assert_eq!(obj("The ship|, then", Object::Word, false), "The ship[,] then");
    assert_eq!(obj("The ship|, then", Object::LongWord, false), "The [ship,] then");
    assert_eq!(obj("A *qu|iet* day", Object::Word, false), "A *[quiet]* day");
}

#[test]
fn sentence_objects() {
    let text = "Mr. Hale came in. He s|at down.  Then he left.";
    assert_eq!(obj(text, Object::Sentence, false), "Mr. Hale came in. [He sat down.]  Then he left.");
    assert_eq!(obj(text, Object::Sentence, true), "Mr. Hale came in. [He sat down.  ]Then he left.");
    assert_eq!(obj("First. La|st.", Object::Sentence, true), "First.[ Last.]");
    assert_eq!(obj("“Go|!” she said. Then.", Object::Sentence, false), "[“Go!” she said.] Then.");
}

#[test]
fn paragraph_objects() {
    let text = "One.\n\nTw|o a.\nTwo b.\n\n\nThree.";
    assert_eq!(obj(text, Object::Paragraph, false), "One.\n\n[Two a.\nTwo b.]\n\n\nThree.");
    assert_eq!(obj(text, Object::Paragraph, true), "One.\n\n[Two a.\nTwo b.\n\n\n]Three.");
    assert_eq!(obj("One.\n\nTw|o.", Object::Paragraph, true), "One.[\n\nTwo.]", "the last paragraph takes the blank lines before it");
    assert_eq!(obj("One.\n|\n\nTwo.", Object::Paragraph, false), "One.\n[\n]\nTwo.");
}

#[test]
fn dialogue_objects() {
    let text = "He said, “Come |here,” and left.";
    assert_eq!(obj(text, Object::Dialogue, false), "He said, “[Come here,]” and left.");
    assert_eq!(obj(text, Object::Dialogue, true), "He said, [“Come here,”] and left.");
    assert_eq!(obj("“A,” he |said, “B.”", Object::Dialogue, false), "“A,” he said, “[B.]”", "the next quote on the line");
    assert_eq!(obj("He said, \"Co|me.\" Then", Object::Dialogue, false), "He said, \"[Come.]\" Then");
    assert_eq!(obj("“It went on and o|n\n\n“And on.”", Object::Dialogue, false), "“[It went on and on]\n\n“And on.”", "unclosed quote runs to the paragraph's end");
    let none = "No quotes |here.".replace('|', "");
    assert_eq!(super::object(&Text::new(&none, &[]), 3, Object::Dialogue, false), None);
}

#[test]
fn line_and_scene_objects() {
    assert_eq!(obj("One.\n  Tw|o.  \nThree.", Object::Line, false), "One.\n  [Two.]  \nThree.");
    assert_eq!(obj("One.\nTw|o.\nThree.", Object::Line, true), "One.\n[Two.\n]Three.");
    assert_eq!(obj("One.\nTh|ree.", Object::Line, true), "One.[\nThree.]");
    assert_eq!(obj("\n\nOne.\n\nTw|o.\n", Object::Scene, false), "\n\n[One.\n\nTwo.]\n");
}

#[test]
fn line_ranges_for_operators() {
    let text = "One.\nTwo.\nThree.";
    let t = Text::new(text, &[]);
    assert_eq!(&text[lines(&t, 6, 0, true)], "Two.\n");
    assert_eq!(&text[lines(&t, 6, 1, true)], "\nTwo.\nThree.", "at the end, the newline before goes");
    assert_eq!(&text[lines(&t, 6, 1, false)], "One.\nTwo.\n");
    assert_eq!(&text[lines(&t, 0, 0, true)], "One.\n");
}

#[test]
fn around_the_cursor_for_focus_mode() {
    let text = "One. Two is here.\n\nThird para.";
    let t = Text::new(text, &[]);
    let at = |s: &str| text.find(s).unwrap();
    let get = |at: usize, object| around_cursor(&t, at, object).map(|r| &text[r]);
    assert_eq!(get(at("Two"), Object::Sentence), Some("Two is here."));
    assert_eq!(get(at("Two") - 1, Object::Sentence), Some("One."), "just after one");
    let spaced = Text::new("One.  Two.", &[]);
    assert_eq!(around_cursor(&spaced, 5, Object::Sentence), None, "between sentences");
    assert_eq!(get(at("\n\n"), Object::Sentence), Some("Two is here."), "just after one");
    assert_eq!(get(3, Object::Sentence), Some("One."));
    assert_eq!(get(at("\n\n"), Object::Paragraph), Some("One. Two is here."));
    assert_eq!(get(at("\n\n") + 1, Object::Paragraph), None, "a blank line");
    assert_eq!(get(text.len(), Object::Paragraph), Some("Third para."));
    assert_eq!(get(text.len(), Object::Sentence), Some("Third para."));
    assert_eq!(get(0, Object::Paragraph), Some("One. Two is here."));
    assert_eq!(around_cursor(&Text::new("", &[]), 0, Object::Paragraph), None);
}
