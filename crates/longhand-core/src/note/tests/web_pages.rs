//! Web page recognition, repair, record preservation and byte budgets.

use super::*;
use crate::note::web::{Excerpt, MAX_EXCERPT_BYTES, MAX_HEADER_BYTES, Source};

const URL: &str = "https://example.test/harbor";
const ID: &str = "12345678-abcd-4abc-8def-123456789abc";
const OPEN: &str = "```longhand-web-v1\n";
const END: &str = "```\n";

fn source() -> Source {
    Source {
        url: URL.into(),
        author: Some("Éva".into()),
        publication: None,
        accessed: Some("2000-02-29".into()),
    }
}

fn excerpt() -> Excerpt {
    Excerpt {
        id: ID.into(),
        text: "  海\n```\r\n\"quoted\"\t\u{1}  ".into(),
        source: source(),
    }
}

fn parse(text: &str) -> Note {
    Note::parse(&path("Port.MD"), text)
}

#[test]
fn exact_observation_edits_and_selective_patches() {
    let extra = r#"[null, true, {"n":123456789012345678901234567890,"s":"\u0061"}]"#;
    let snapshot =
        format!(r#"{{ "url":"{URL}", "id":"{ID}", "text":"海\n```\n", "extra":{extra} }}"#);
    for newline in ["\n", "\r\n"] {
        let header = format!("{OPEN}{{\"url\":\"{URL}\",\"extra\":{extra}}}\n{snapshot}\n{END}")
            .replace('\n', newline);
        let prose = "<!-- comment -->\n*Sea*\n";
        let text = format!("{header}{prose}");
        let note = parse(&text);
        assert_eq!(note.to_text(), text);
        assert!(note.meta().is_none());
        assert_eq!(note.prose(), prose);
        assert_eq!(
            note.edited(None, "New").unwrap().to_text(),
            format!("{header}New")
        );
        let page = note.bookmark().unwrap();
        assert_eq!(page.excerpts()[0].text, "海\n```\n");
        let changed = page.with_source(&source()).unwrap();
        assert!(changed.header().contains(extra));
        assert!(
            changed
                .header()
                .ends_with(&format!("{snapshot}{newline}```{newline}"))
        );
        assert_eq!(changed.excerpts(), page.excerpts());
        let mut second = excerpt();
        second.id = uuid::Uuid::new_v4().to_string();
        let added = changed.with_excerpt(&second).unwrap();
        assert_eq!(added.excerpts()[1], second);
        assert_eq!(
            added.without_excerpt(&second.id).unwrap().header(),
            changed.header()
        );
        assert_eq!(added.without_excerpt(ID).unwrap().excerpts(), &[second]);
        assert!(page.with_excerpt(&excerpt()).is_err());
    }
}

#[test]
fn only_byte_zero_markdown_is_reserved() {
    let header = Bookmark::new(&source()).unwrap().header().to_owned();
    assert!(header.starts_with(OPEN) && header.ends_with(END));
    assert!(!header.contains("publication"));
    assert_eq!(parse(&header).prose(), "");
    for text in [
        format!("\u{feff}{header}"),
        format!("\n{header}"),
        format!("notes\n{header}"),
        URL.into(),
    ] {
        let note = parse(&text);
        assert!(note.bookmark().is_none() && note.protected_range().is_none());
        assert_eq!(note.prose(), text);
    }
    assert_eq!(Note::parse(&path("Port.txt"), &header).prose(), header);
    let typed = format!("---\ntemplate: unknown\ncodex_id: port\n---\n{header}");
    let note = parse(&typed);
    assert_eq!(note.meta().unwrap().codex_id.as_deref(), Some("port"));
    assert_eq!(note.to_text(), typed);
}

fn damaged(text: &str, end: usize) {
    let note = parse(text);
    assert_eq!(note.prose(), text);
    assert_eq!(note.to_text(), text);
    assert!(note.bookmark().is_none() && note.meta().is_none());
    assert_eq!(note.protected_range(), Some(0..end));
}

#[test]
fn erased_opening_version_keeps_metadata_protected() {
    for newline in ["\n", "\r\n"] {
        let raw = format!(" {newline}{newline}```{newline}Harbor{newline}");
        assert_eq!(web::repair_header_end(&raw), raw.len());
        let closed = format!("{raw}```{newline}");
        assert_eq!(web::repair_header_end(&format!("{closed}Harbor")), closed.len());
    }
}

#[test]
fn damaged_records_keep_the_whole_original_and_protect_the_fences() {
    let line = format!(r#"{{"url":"{URL}"}}"#);
    let saved = format!(r#"{{"url":"{URL}","id":"{ID}","text":"sea"}}"#);
    for records in [
        String::new(),
        "{}".into(),
        "[]".into(),
        "null".into(),
        format!("{line}\n{saved}\n{saved}\n"),
        format!("{line}\n{line}\n"),
        format!(
            "{line}\n{}",
            saved.replace("\"text\":\"sea\"", "\"text\":null")
        ),
        format!("{line}\n{}", saved.replace(ID, &ID.to_uppercase())),
        format!("{line}\n{}", saved.replace("-4abc", "-1abc")),
        format!("{line}\n{}", saved.replace("-8def", "-0def")),
        format!("{line}\n{}", saved.replace(ID, "bad")),
        format!("{line}\n{}", saved.replace("\"sea\"", "\"  \"")),
        format!("{line}\n{}", saved.replace("\"sea\"", "\"\\u0000\"")),
        format!("{line}\n{}", saved.replace(URL, "file:///tmp/a")),
        format!("{line}\n{}", saved.replace("\"id\"", "\"missing\"")),
        format!("{line}\n{}", saved.replace("\"text\"", "\"missing\"")),
        format!("{line}\n{}", saved.replace("\"url\"", "\"missing\"")),
        format!(
            "{line}\n{}",
            saved.replace("\"text\"", "\"author\":false,\"text\"")
        ),
        format!(
            "{line}\n{}",
            saved.replace("\"text\"", "\"accessed\":\"1900-02-29\",\"text\"")
        ),
        format!(
            "{line}\n{}",
            saved.replace("\"text\"", "\"text\":\"a\",\"text\"")
        ),
        format!(
            "{line}\n{}",
            saved.replace("\"text\"", "\"publication\":\"a\\rb\",\"text\"")
        ),
        format!("{{\"url\":\"{URL}\",\"\\u0075rl\":\"{URL}\"}}\n"),
    ] {
        let header = format!("{OPEN}{}\n{END}", records.trim_end()).replace('\n', "\r\n");
        damaged(&format!("{header}prose"), header.len());
    }
    for field in [
        r#""author":null"#,
        r#""publication":4"#,
        r#""author":"a\nb""#,
        r#""accessed":"2023-02-29""#,
        r#""accessed":"2024-2-01""#,
        r#""accessed":"2024-01-01T00:00:00""#,
    ] {
        let header = format!("{OPEN}{{\"url\":\"{URL}\",{field}}}\n{END}");
        damaged(&header, header.len());
    }
    let valid = format!("{OPEN}{line}\n{END}");
    for text in [
        valid.replace("v1", "v2"),
        valid.replace("v1", "v1 "),
        valid.replace(END, "``` "),
        valid.trim_end().into(),
    ] {
        damaged(&text, text.len());
        let repaired = parse(&text).edited(None, &valid).unwrap();
        assert!(repaired.bookmark().is_some());
    }
    let raw = parse(&valid.replace("v1", "v2"));
    let longer = format!("{OPEN}broken\n{END}text");
    assert_eq!(
        raw.edited(None, &longer).unwrap().protected_range(),
        Some(0..longer.len() - 4)
    );
}

#[test]
fn both_address_limits_apply_to_every_record_on_read_and_write() {
    let ascii = |len| format!("{}{}", URL, "a".repeat(len - URL.len()));
    let unicode = format!("https://example.test/{}é", "a".repeat(8165));
    for (url, ok) in [
        (ascii(8191), true),
        (ascii(8192), true),
        (ascii(8193), false),
        (ascii(8189).replace(".test/", ".test:443/"), false),
        (unicode.clone(), true),
        (format!("{unicode}a"), false),
    ] {
        let current = Source {
            url: url.clone(),
            ..source()
        };
        let saved = Excerpt {
            source: current.clone(),
            ..excerpt()
        };
        let page = Bookmark::new(&source()).unwrap();
        assert_eq!(Bookmark::new(&current).is_ok(), ok);
        assert_eq!(page.with_source(&current).is_ok(), ok);
        assert_eq!(page.with_excerpt(&saved).is_ok(), ok);
        for records in [
            format!("{{\"url\":\"{url}\"}}"),
            format!("{{\"url\":\"{URL}\"}}\n{{\"url\":\"{url}\",\"id\":\"{ID}\",\"text\":\"a\"}}"),
        ] {
            let text = format!("{OPEN}{records}\n{END}");
            assert_eq!(parse(&text).bookmark().is_some(), ok);
        }
    }
}

#[test]
fn budgets_include_utf8_json_and_both_fences() {
    let page = Bookmark::new(&source()).unwrap();
    let mut saved = excerpt();
    saved.text = "é".repeat(MAX_EXCERPT_BYTES / 2);
    let full = page.with_excerpt(&saved).unwrap();
    assert_eq!(
        parse(full.header()).bookmark().unwrap().excerpts(),
        &[saved.clone()]
    );
    saved.text.push('a');
    assert!(page.with_excerpt(&saved).is_err());
    let over = full.header().replacen("é", "éa", 1);
    damaged(&over, over.len());
    let mut current = source();
    current.publication =
        Some("x".repeat(MAX_HEADER_BYTES - page.header().len() - ",\"publication\":\"\"".len()));
    let exact = Bookmark::new(&current).unwrap();
    assert_eq!(exact.header().len(), MAX_HEADER_BYTES);
    assert_eq!(parse(&format!("{}more", exact.header())).prose(), "more");
    assert!(exact.with_excerpt(&excerpt()).is_err());
    current.publication.as_mut().unwrap().push('x');
    assert!(Bookmark::new(&current).is_err());
    assert!(page.with_source(&current).is_err());
    let over = exact.header().replacen('x', "xx", 1) + "more";
    damaged(&over, over.len());
    let unclosed = format!("{OPEN}{}", "海".repeat(MAX_HEADER_BYTES));
    damaged(&unclosed, unclosed.len());
}

#[test]
fn capture_counts_escaped_bytes_at_the_header_limit() {
    let mut entry = excerpt();
    let mut current = source();
    let page = Bookmark::new(&current).unwrap();
    for text in [" \t\n", "a\0b"] {
        entry.text = text.into();
        assert!(page.with_excerpt(&entry).is_err());
    }
    entry.text = "\"\n".repeat(1024);
    let size = page.with_excerpt(&entry).unwrap().header().len();
    current.publication = Some("x".repeat(MAX_HEADER_BYTES - size - ",\"publication\":\"\"".len()));
    let page = Bookmark::new(&current).unwrap();
    let exact = page.with_excerpt(&entry).unwrap();
    assert_eq!(exact.header().len(), MAX_HEADER_BYTES);
    entry.text.push('a');
    assert!(page.with_excerpt(&entry).unwrap_err().to_string().contains("another page"));
}
