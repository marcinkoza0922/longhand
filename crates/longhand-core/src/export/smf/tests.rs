//! Tests for the Standard Manuscript Format shared by DOCX and ODT.
use super::*;

#[test]
fn thousands_separates_groups_of_three() {
    assert_eq!(thousands(0), "0");
    assert_eq!(thousands(999), "999");
    assert_eq!(thousands(1000), "1,000");
    assert_eq!(thousands(84_000), "84,000");
    assert_eq!(thousands(1_234_567), "1,234,567");
}

#[test]
fn cover_has_contact_words_title_and_byline() {
    let cover = Cover::new(&sample_book(), &sample_options());
    assert_eq!(cover.contact, ["Mara Kestrel Hale", "12 Quay Street", "Portwen, PW1 2AB", "mara@example.com"]);
    assert_eq!(cover.words, "about 84,000 words");
    assert_eq!(cover.title, "The Harbour & the Sea");
    assert_eq!(cover.byline, "by M. K. Hale");
    assert_eq!(cover.top_lines(), 4);
}

#[test]
fn cover_without_contact_still_has_a_top_line() {
    let mut book = sample_book();
    book.byline = String::new();
    let cover = Cover::new(&book, &ManuscriptOptions::default());
    assert!(cover.contact.is_empty());
    assert_eq!(cover.top_lines(), 1);
    assert_eq!(cover.byline, "");
}

#[test]
fn running_head_has_surname_and_upper_title() {
    let book = sample_book();
    assert_eq!(running_head(&book, &sample_options()), "Hale / THE HARBOUR & THE SEA / ");
    // No legal name: the byline's last word.
    assert_eq!(running_head(&book, &ManuscriptOptions::default()), "Hale / THE HARBOUR & THE SEA / ");
    let mut nameless = book.clone();
    nameless.byline = String::new();
    assert_eq!(running_head(&nameless, &ManuscriptOptions::default()), "THE HARBOUR & THE SEA / ");
}

#[test]
fn long_titles_shorten_to_a_keyword_title() {
    assert_eq!(running_title("Harbour"), "HARBOUR");
    assert_eq!(running_title("The Harbour: A Novel of the Western Isles"), "THE HARBOUR");
    assert_eq!(running_title("The Long and Winding Road to Somewhere Far Away"), "LONG AND WINDING ROAD");
    assert_eq!(
        running_title("Supercalifragilisticexpialidocious Adventures"),
        "SUPERCALIFRAGILISTICEXPIALIDOCIOUS"
    );
    assert!(running_title("A very long title that goes on and on and on").chars().count() <= 30);
}

#[test]
fn geometry_puts_chapters_a_third_down() {
    assert_eq!(chapter_drop(PageSize::Letter), 3840);
    assert_eq!(inches(chapter_drop(PageSize::Letter)), "2.6667in");
    assert_eq!(inches(INCH), "1in");
    assert_eq!(inches(INDENT), "0.5in");
    assert_eq!(text_width(PageSize::Letter), 9360);
    assert_eq!(cover_title_drop(PageSize::Letter, 4), 7920 - 1440 - 4 * 276);
    assert_eq!(cover_title_drop(PageSize::A4, 1000), INCH / 2);
}

#[test]
fn visible_break_uses_standard_hash_or_draft_fallback() {
    let mut book = sample_book();
    book.scene_break.clear();
    book.chapters[0].scenes[0].blocks.insert(1, Block::VisibleBreak);
    for (draft, expected) in [(false, "#"), (true, "*")] {
        assert!(body(&book, draft).iter().any(|p| {
            p.role == Role::SceneBreak && matches!(p.content, Content::Text(text) if text == expected)
        }));
    }
}

#[test]
fn body_flattens_chapters_scenes_and_blocks() {
    let book = sample_book();
    let body = body(&book, false);
    let roles: Vec<(Role, usize)> = body.iter().map(|p| (p.role, p.depth)).collect();
    assert_eq!(
        roles,
        [
            (Role::ChapterTitle, 0),
            (Role::Body, 1), // quote
            (Role::Body, 2), // nested quote
            (Role::Body, 0),
            (Role::Body, 0),
            (Role::SceneBreak, 0),
            (Role::Body, 0),
            (Role::Heading(2), 0),
            (Role::Body, 0),
            (Role::Body, 0),
            (Role::SceneBreak, 0), // between scenes
            (Role::Centered, 0),
            (Role::Raw, 0),
            (Role::Body, 0),
            (Role::ChapterTitle, 0),
            (Role::Body, 0),
            (Role::End, 0), // END
        ]
    );
    assert_eq!(body[0].content, Content::Text("Chapter One"));
    assert_eq!(body[5].content, Content::Text("#"));
    assert_eq!(body[12].content, Content::Text("- a list\n- of things"));
    assert_eq!(body.last().unwrap().content, Content::Text("END"));
}

#[test]
fn parts_come_before_their_first_chapter() {
    let book = sample_book_in_parts();
    let body = body(&book, false);
    let titles: Vec<(Role, &Content)> = (body.iter())
        .filter(|p| matches!(p.role, Role::Division(_) | Role::ChapterTitle))
        .map(|p| (p.role, &p.content))
        .collect();
    assert_eq!(titles, [
        (Role::ChapterTitle, &Content::Text("Chapter One")),
        (Role::Division(1), &Content::Text("Book One")),
        (Role::Division(2), &Content::Text("Part <One>")),
        (Role::ChapterTitle, &Content::Text("Chapter <Two>")),
    ]);
    assert_eq!(book.chapter_level(), 3);
}

#[test]
fn empty_scenes_get_no_scene_break() {
    let mut book = sample_book();
    let whole = sample_book();
    let empty = crate::manuscript::Scene { blocks: Vec::new(), ..book.chapters[0].scenes[0].clone() };
    for at in [2, 1, 1, 0] {
        book.chapters[0].scenes.insert(at, empty.clone());
    }
    assert_eq!(body(&book, false), body(&whole, false));
}

#[test]
fn note_paragraphs_are_a_flow_of_their_own() {
    let book = sample_book();
    let paras = note(&book.notes[0].blocks);
    assert_eq!(paras.len(), 1);
    assert_eq!(paras[0].role, Role::Body);
}

#[test]
fn escape_handles_markup_and_control_characters() {
    assert_eq!(escape("plain"), "plain");
    assert_eq!(escape("a & b < c > d \"e\" 'f'"), "a &amp; b &lt; c &gt; d &quot;e&quot; &apos;f&apos;");
    assert_eq!(escape("bell\u{7}here"), "bellhere");
    assert_eq!(xml_text("a\r\nb\rc\td"), "a\nb\nc\td");
}
