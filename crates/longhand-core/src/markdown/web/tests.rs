//! Source ranges, literal pages and the parser's reference expansion limit.

use super::*;

const URL: &str = "https://example.test/harbor";

fn sources<'a>(text: &'a str, hits: &[Occurrence]) -> Vec<&'a str> {
    let mut end = 0;
    hits.iter()
        .map(|hit| {
            assert!(end <= hit.range.start);
            end = hit.range.end;
            assert!(text.get(hit.display.clone()).is_some());
            assert!(text.get(hit.target.destination.clone()).is_some());
            text.get(hit.range.clone()).unwrap()
        })
        .collect()
}

#[test]
fn offsets_and_shared_definitions() {
    let text = "é [a [b]\\]](<https://example.test/a\\(b\\)?x=1&amp;y=2> 'title') <https://example.test/harbor>\r\n[map][H] [h][] [H] [map][H]\r\n\r\n[h]: <https://example.test/harbor> \"port\"";
    for format in [Format::Markdown, Format::Literal] {
        let hits = occurrences(text, format);
        assert_eq!(
            sources(text, &hits),
            [
                "[a [b]\\]](<https://example.test/a\\(b\\)?x=1&amp;y=2> 'title')",
                "<https://example.test/harbor>",
                "[map][H]",
                "[h][]",
                "[H]",
                "[map][H]"
            ]
        );
        let [inline, angle, first, others @ ..] = hits.as_slice() else {
            unreachable!()
        };
        assert_eq!(text.get(inline.display.clone()), Some("a [b]\\]"));
        assert_eq!(
            inline.target.address.supplied(),
            "https://example.test/a(b)?x=1&y=2"
        );
        assert_eq!(inline.target.title, "title");
        assert_eq!(
            text.get(inline.target.destination.clone()),
            Some("https://example.test/a\\(b\\)?x=1&amp;y=2")
        );
        assert_eq!(text.get(angle.display.clone()), Some(URL));
        assert_eq!(angle.display, angle.target.destination);
        assert_eq!(first.target.title, "port");
        assert_eq!(first.target.address.supplied(), URL);
        assert_eq!(first.target.destination.start, text.rfind(URL).unwrap());
        for hit in others {
            assert!(Arc::ptr_eq(&first.target, &hit.target));
        }
    }
}

#[test]
fn duplicate_definitions_and_embedded_addresses_are_inert() {
    let text = "[h]: https://first.test\n[h]: https://second.test\n[H]:\n  <https://third.test>\n  \"https://title.test\"\n\n[h]\nftp://example.test/https://decoy.test/ custom://host?q=http://other.test\n(https://ok.test) “http://ok.test”";
    for format in [Format::Markdown, Format::Literal] {
        let hits = occurrences(text, format);
        assert_eq!(sources(text, &hits), ["[h]", "https://ok.test", "http://ok.test"]);
        assert_eq!(hits.first().unwrap().target.address.supplied(), "https://first.test");
    }
}

#[test]
fn opaque_uris_do_not_expose_nested_addresses() {
    let text = "mailto:writer@example.test?body=https://decoy.test/ urn:foo=http://bad.test x+app:go?url=https://bad.test (https://ok.test) view-source:https://decoy.test/ custom:http://decoy.test/ See:(https://ok.test) a=https://ok.test";
    for format in [Format::Markdown, Format::Literal] {
        assert_eq!(sources(text, &occurrences(text, format)), ["https://ok.test"; 3]);
    }
}

#[test]
fn a_single_bracket_between_exclusions_still_opens_a_label() {
    let text = "`code`[`code` https://decoy.test/] https://ok.test";
    assert_eq!(sources(text, &occurrences(text, Format::Markdown)), ["https://ok.test"]);
}

#[test]
fn bare_boundaries() {
    let text = "éhttps://bad.test xhttp://bad.test “https://example.test/harbor,” **HTTP://[::1]:80/a(b)?x=1&y=2** (https://example.test/a{b}]). https://example.test/harbor?!;: https://user@bad.test";
    let hits = occurrences(text, Format::Markdown);
    assert_eq!(
        sources(text, &hits),
        [
            URL,
            "HTTP://[::1]:80/a(b)?x=1&y=2",
            "https://example.test/a{b}",
            URL
        ]
    );
}

#[test]
fn exclusions() {
    let text = format!(
        "![{URL}]({URL}) [{URL}](ftp://bad.test) [{URL}] [x][{URL}] [a [{URL}]]\n\n[h]: {URL}\n\n`{URL}` <a href=\"{URL}\">\n\n    {URL}\n\n<div>\n{URL}\n</div>"
    );
    assert!(occurrences(&text, Format::Markdown).is_empty());
    assert_eq!(
        sources(&text, &occurrences(&text, Format::Literal)),
        [URL; 4]
    );
}

#[test]
fn expansion_budget() {
    let target = format!("{URL}{}", "a".repeat(4096 - URL.len()));
    let decoy = "[https://decoy.example/][h]";
    let text = format!(
        "[h]: {target}\n\n{}{decoy} {URL}",
        "[harbor][h] ".repeat(32)
    );
    assert!(text.len() < 100_000);
    let start = text.find(decoy).unwrap();
    assert!(
        !Parser::new_ext(&text, Options::ENABLE_FOOTNOTES)
            .into_offset_iter()
            .any(
                |(event, range)| matches!(event, Event::Start(Tag::Link { .. }))
                    && range.start == start
            )
    );
    for format in [Format::Markdown, Format::Literal] {
        let hits = occurrences(&text, format);
        assert_eq!(hits.first().unwrap().target.address.supplied(), target);
        assert_eq!(hits.last().unwrap().form, Form::Bare);
        assert!(
            hits.iter()
                .all(|hit| hit.range.start < start || hit.range.start >= start + decoy.len())
        );
        let missing =
            format!("{decoy} [h][https://decoy.example/] [https://decoy.example/][] {URL}");
        assert_eq!(sources(&missing, &occurrences(&missing, format)), [URL]);
    }
}

#[test]
fn decoded_limits() {
    for (suffix, accepted) in [
        ("a".repeat(8192 - URL.len()), true),
        ("a".repeat(8193 - URL.len()), false),
        (format!("{}é", "a".repeat(8186 - URL.len())), true),
        (format!("{}é", "a".repeat(8187 - URL.len())), false),
    ] {
        let encoded = format!("{URL}{suffix}").replace('a', "&#97;");
        let text = format!("[x]({encoded})");
        assert_eq!(!occurrences(&text, Format::Markdown).is_empty(), accepted);
    }
}

#[test]
fn unmatched_brackets() {
    let text = format!("{} {URL} {}", "[".repeat(50_000), "]".repeat(20_000));
    assert!(occurrences(&text, Format::Markdown).is_empty());
}
