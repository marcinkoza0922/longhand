//! Construct one source replacement and check it in its original context.

use super::{Form, Format, Occurrence, WebAddress, occurrences};

/// The returned text replaces the entire occurrence, so the editor can
/// place the caret after the closing syntax in the same undo step.
pub fn replacement(
    text: &str,
    format: Format,
    hit: &Occurrence,
    address: &WebAddress,
) -> Option<String> {
    let supplied = address.supplied();
    let label = text.get(hit.display.clone())?;
    let mut expected = hit.form;
    let new = match hit.form {
        Form::Bare => supplied.to_owned(),
        Form::Autolink => format!("<{supplied}>"),
        Form::Inline => {
            let token = &hit.target.destination;
            if token.start < hit.range.start || token.end > hit.range.end {
                return None;
            }
            let before = text.get(hit.range.start..token.start)?;
            let after = text.get(token.end..hit.range.end)?;
            let encoded = encode(supplied, !before.ends_with('<'));
            format!("{before}{encoded}{after}")
        }
        Form::Reference => {
            expected = Form::Inline;
            let mut inline = format!("[{label}]({}", encode(supplied, true));
            if !hit.target.title.is_empty() {
                let title = hit
                    .target
                    .title
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('&', "\\&");
                inline.push_str(&format!(" \"{title}\""));
            }
            inline.push(')');
            inline
        }
    };
    let mut page = text.to_owned();
    page.replace_range(hit.range.clone(), &new);
    let range = hit.range.start..hit.range.start + new.len();
    let parsed = occurrences(&page, format)
        .into_iter()
        .find(|other| other.range == range)?;
    if parsed.form != expected
        || parsed.target.address.as_ref() != address
        || parsed.target.title != hit.target.title
    {
        return None;
    }
    if expected == Form::Inline && page.get(parsed.display) != Some(label) {
        return None;
    }
    Some(new)
}

fn encode(supplied: &str, escape_parens: bool) -> String {
    let mut encoded = String::with_capacity(supplied.len());
    for ch in supplied.chars() {
        if ch == '&' || (escape_parens && matches!(ch, '(' | ')')) {
            encoded.push('\\');
        }
        encoded.push(ch);
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_edit_exact_bytes() {
        let old = "https://old.test";
        let new = "https://new.test/a(b)?q=1&copy;z";
        let address = WebAddress::parse(new).unwrap();
        let inline = r"https://new.test/a\(b\)?q=1\&copy;z";
        let angle = r"https://new.test/a(b)?q=1\&copy;z";
        let definition = "\r\n\r\n[m]: https://old.test 'the &amp; port'";
        for (source, expected) in [
            (format!("{old}, {old}."), format!("{old}, {new}.")),
            (format!("{old} <{old}>"), format!("{old} <{new}>")),
            (
                format!("{old} [a]( <{old}> 'title' )"),
                format!("{old} [a]( <{angle}> 'title' )"),
            ),
            (
                format!(r"{old} [a\]]({old}/a\(b\)?q=1&amp;x=2  'title')"),
                format!(r"{old} [a\]]({inline}  'title')"),
            ),
            (
                format!("[m] [a][m] [m][]{definition}"),
                format!("[m] [a]({inline} \"the \\& port\") [m][]{definition}"),
            ),
            (
                format!("[m] [m][]{definition}"),
                format!("[m] [m]({inline} \"the \\& port\"){definition}"),
            ),
            (
                format!("[m] [m]{definition}"),
                format!("[m] [m]({inline} \"the \\& port\"){definition}"),
            ),
        ] {
            for format in [Format::Markdown, Format::Literal] {
                let hits = occurrences(&source, format);
                let [_, hit, ..] = hits.as_slice() else { unreachable!() };
                let mut actual = source.clone();
                actual.replace_range(
                    hit.range.clone(),
                    &replacement(&source, format, hit, &address).expect(&source),
                );
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn web_edit_round_trip_mutations() {
        let text = "[map](https://old.test \"title\")";
        let hits = occurrences(text, Format::Markdown);
        let hit = hits.first().unwrap();
        for left in ["(", ")", "&", "é", "!", "[", "?", "%20", "&#33;"] {
            for right in ["(", ")", "&", "é", "!", "]", "?", "%20", "'"] {
                let url = format!("https://example.test/{left}{right}");
                let address = WebAddress::parse(&url).unwrap();
                let new = replacement(text, Format::Markdown, hit, &address).unwrap();
                let parsed = occurrences(&new, Format::Markdown);
                assert_eq!(parsed.first().unwrap().target.address.as_ref(), &address);
            }
        }
    }

    #[test]
    fn web_edit_rejects_ambiguous_bare() {
        let text = "https://old.test.";
        let hits = occurrences(text, Format::Markdown);
        for raw in [
            "https://new.test/;",
            "https://new.test/!",
            "https://new.test/a)",
            "https://new.test/a'b",
        ] {
            let address = WebAddress::parse(raw).unwrap();
            assert!(replacement(text, Format::Markdown, hits.first().unwrap(), &address).is_none());
        }
    }
}
