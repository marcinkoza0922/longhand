//! YAML frontmatter at the top of Markdown files.
//!
//! ```text
//! ---
//! id: dockside
//! title: Dockside
//! ---
//!
//! The ship came in on the evening tide…
//! ```
//!
//! The body is kept byte-for-byte, so reading and writing a file without
//! changing it never changes the prose.

/// A Markdown document split into its frontmatter and body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split<'a> {
    /// The YAML between the delimiters, without them. `None` if the document
    /// has no frontmatter block.
    pub yaml: Option<&'a str>,
    /// Everything after the closing delimiter line.
    pub body: &'a str,
}

/// Split `text` into frontmatter and body.
///
/// A frontmatter block starts with a `---` line at the very start of the file
/// and ends at the next `---` or `...` line. An unterminated block is treated
/// as no frontmatter, so the text is never lost.
pub fn split(text: &str) -> Split<'_> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = strip_delimiter_line(text, "---") else {
        return Split { yaml: None, body: text };
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\n', '\r']).trim_end();
        if (trimmed == "---" || trimmed == "...")
            && let (Some(yaml), Some(body)) = (rest.get(..offset), rest.get(offset + line.len()..))
        {
            return Split { yaml: Some(yaml), body };
        }
        offset += line.len();
    }
    Split { yaml: None, body: text }
}

/// Assemble a document from frontmatter YAML and a body.
pub fn join(yaml: &str, body: &str) -> String {
    let mut out = String::with_capacity(yaml.len() + body.len() + 8);
    out.push_str("---\n");
    out.push_str(yaml);
    if !yaml.is_empty() && !yaml.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("---\n");
    out.push_str(body);
    out
}

fn strip_delimiter_line<'a>(text: &'a str, delim: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(delim)?;
    let rest = rest.trim_start_matches([' ', '\t']);
    rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_joins() {
        let doc = "---\nid: a\n---\n\nHello *world*.\n";
        let s = split(doc);
        assert_eq!(s.yaml, Some("id: a\n"));
        assert_eq!(s.body, "\nHello *world*.\n");
        assert_eq!(join(s.yaml.unwrap(), s.body), doc);
    }

    #[test]
    fn no_frontmatter() {
        let doc = "Just prose.\n---\nmore\n";
        assert_eq!(split(doc), Split { yaml: None, body: doc });
    }

    #[test]
    fn unterminated_is_body() {
        let doc = "---\nid: a\nno end";
        assert_eq!(split(doc).yaml, None);
        assert_eq!(split(doc).body, doc);
    }

    #[test]
    fn crlf_and_dots() {
        let doc = "---\r\nid: a\r\n...\r\nBody";
        let s = split(doc);
        assert_eq!(s.yaml, Some("id: a\r\n"));
        assert_eq!(s.body, "Body");
    }
}
