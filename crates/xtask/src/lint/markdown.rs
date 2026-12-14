//! Reading Markdown for `cargo xtask lint`: fenced code blocks, word counts,
//! headings and their GitHub anchors, links, and `docs/….md` mentions.
//!
//! This is a small reader for what the repository's docs use, not CommonMark:
//! fenced code blocks (```` ``` ```` or `~~~`, at any indentation, closed by
//! a fence of the same character at least as long), ATX headings, inline
//! code spans, inline links and images, and reference definitions. Setext
//! headings and indented code blocks are not recognized.

use std::collections::HashMap;

/// The text with fenced code blocks blanked out: every line of a block,
/// fences included, becomes empty, so line numbers stay the same.
pub fn without_fenced_code(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fence: Option<(char, usize)> = None;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let run = |c: char| trimmed.chars().take_while(|&x| x == c).count();
        let blank = match fence {
            Some((c, len)) => {
                if run(c) >= len && trimmed.trim_start_matches(c).trim().is_empty() {
                    fence = None;
                }
                true
            }
            None => {
                for c in ['`', '~'] {
                    if run(c) >= 3 {
                        fence = Some((c, run(c)));
                    }
                }
                fence.is_some()
            }
        };
        if blank {
            out.extend(line.ends_with('\n').then_some('\n'));
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Words as `wc -w` counts them (runs of non-whitespace), outside fenced
/// code blocks. Everything else counts: headings, table cells and pipes,
/// link targets, inline code.
pub fn word_count(text: &str) -> usize {
    without_fenced_code(text).split_whitespace().count()
}

/// A heading's anchor as GitHub makes it: lowercase; letters, digits, `-`
/// and `_` kept; spaces become `-`; everything else dropped.
pub fn slug(title: &str) -> String {
    title
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// The anchors of a document's ATX headings, outside fenced code, in order.
/// A repeated anchor gets `-1`, `-2`, … as on GitHub.
pub fn anchors(text: &str) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();
    for line in without_fenced_code(text).lines() {
        let Some(title) = heading(line) else { continue };
        let base = slug(&heading_text(title));
        let mut anchor = base.clone();
        while let Some(n) = seen.get(&anchor).copied() {
            seen.insert(anchor.clone(), n + 1);
            anchor = format!("{base}-{}", n + 1);
        }
        seen.insert(anchor.clone(), 0);
        out.push(anchor);
    }
    out
}

/// An ATX heading's raw title, without the `#`s around it.
fn heading(line: &str) -> Option<&str> {
    let line_rest = line.trim_start_matches(' ');
    let indent = line.len() - line_rest.len();
    let rest = line_rest.trim_start_matches('#');
    let level = line_rest.len() - rest.len();
    if indent > 3 || !(1..=6).contains(&level) {
        return None;
    }
    if !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return None;
    }
    let rest = rest.trim();
    // A closing run of `#`s, after a space, isn't part of the title.
    let closed = rest.trim_end_matches('#');
    Some(if closed.is_empty() || closed.ends_with(' ') { closed.trim_end() } else { rest })
}

/// A heading's text as GitHub renders it: links become their text, the rest
/// (code and emphasis marks) is left for [`slug`] to drop.
fn heading_text(title: &str) -> String {
    let mut out = String::new();
    let mut rest = title;
    while let Some((before, after)) = rest.split_once('[') {
        out.push_str(before);
        let link = link_at(after).and_then(|(text_end, end)| Some((after.get(..text_end)?, after.get(end..)?)));
        match link {
            Some((text, tail)) => {
                out.push_str(text);
                rest = tail;
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// For text just after a link's `[`: the offset of the end of the link
/// text (the `]`) and of the end of the whole `[text](target)`, if it is an
/// inline link.
fn link_at(s: &str) -> Option<(usize, usize)> {
    let close = s.find("](")?;
    let target = close + 2;
    let mut depth = 0;
    for (i, c) in s.get(target..)?.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return Some((close, target + i + 1)),
            ')' => depth -= 1,
            '\n' => return None,
            _ => {}
        }
    }
    None
}

/// The text with inline code spans blanked out (their content and
/// backticks become spaces; line breaks stay). A span is a run of `n`
/// backticks up to the next run of exactly `n`, within a paragraph.
pub fn without_code_spans(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = bytes.to_vec();
    let backticks = |at: usize| bytes.get(at..).map_or(0, |rest| rest.iter().take_while(|&&b| b == b'`').count());
    let blank_after =
        |at: usize| text.get(at..).and_then(|rest| rest.lines().next()).is_some_and(|l| l.trim().is_empty());
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        if byte != b'`' {
            i += 1;
            continue;
        }
        let n = backticks(i);
        let mut j = i + n;
        let mut end = None;
        while let Some(&byte) = bytes.get(j) {
            if byte == b'`' {
                let m = backticks(j);
                if m == n {
                    end = Some(j + m);
                    break;
                }
                j += m;
            } else if byte == b'\n' && blank_after(j + 1) {
                break;
            } else {
                j += 1;
            }
        }
        match end {
            Some(end) => {
                for b in out.get_mut(i..end).into_iter().flatten() {
                    if *b != b'\n' {
                        *b = b' ';
                    }
                }
                i = end;
            }
            None => i += n,
        }
    }
    // Only ASCII bytes were replaced, with ASCII, so this is still UTF-8.
    String::from_utf8(out).expect("blanking ASCII keeps UTF-8")
}

/// A link found in a document: its 1-based line and its target as written
/// (without `<>` or a title).
#[derive(Debug, PartialEq)]
pub struct Link {
    pub line: usize,
    pub target: String,
}

/// Every inline link, image and reference definition outside code.
pub fn links(text: &str) -> Vec<Link> {
    let text = without_code_spans(&without_fenced_code(text));
    let line_of = |offset: usize| text.bytes().take(offset).filter(|&b| b == b'\n').count() + 1;
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = text.get(from..).and_then(|rest| rest.find("](")) {
        let close = from + found;
        let start = close + 2;
        match text.get(close..).and_then(link_at) {
            Some((_, end)) => {
                // `end` is just past the target's `)`.
                let end = close + end;
                let target = text.get(start..end - 1).unwrap_or("");
                out.push(Link { line: line_of(close), target: clean_target(target) });
                from = end;
            }
            None => from = start,
        }
    }
    for (n, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if line.len() - trimmed.len() > 3 || !trimmed.starts_with('[') || trimmed.starts_with("[^") {
            continue;
        }
        if let Some((label, target)) = trimmed.split_once("]:") {
            let target = target.trim();
            if label.len() > 1 && !target.is_empty() {
                out.push(Link { line: n + 1, target: clean_target(target) });
            }
        }
    }
    out.sort_by_key(|l| l.line);
    out
}

/// A link target without its angle brackets or title.
fn clean_target(raw: &str) -> String {
    let raw = raw.trim();
    match raw.strip_prefix('<') {
        Some(rest) => rest.split('>').next().unwrap_or(rest).to_owned(),
        None => raw.split_whitespace().next().unwrap_or("").to_owned(),
    }
}

/// A `docs/….md` mention in any text: 1-based line, the path, the anchor
/// if one follows (`#…`), and whether ` (new)` follows it (a doc a plan
/// will create, allowed to be missing).
#[derive(Debug, PartialEq)]
pub struct Mention {
    pub line: usize,
    pub path: String,
    pub anchor: Option<String>,
    pub new: bool,
}

/// Every `docs/<path>.md` in the text, where `docs/` doesn't continue a
/// longer path (`../docs/x.md` is a link's business, not a mention).
pub fn mentions(text: &str) -> Vec<Mention> {
    let is_path = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-');
    let is_anchor = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-');
    let mut out = Vec::new();
    for (start, _) in text.match_indices("docs/") {
        let Some((before, from)) = text.split_at_checked(start) else { continue };
        if before.chars().next_back().is_some_and(is_path) {
            continue;
        }
        let len = from.find(|c: char| !is_path(c)).unwrap_or(from.len());
        let path = from.get(..len).unwrap_or(from).trim_end_matches('.');
        if !path.ends_with(".md") {
            continue;
        }
        let mut rest = from.get(path.len()..).unwrap_or("");
        let anchor = rest.strip_prefix('#').map(|after| {
            let len = after.find(|c: char| !is_anchor(c)).unwrap_or(after.len());
            let (anchor, tail) = after.split_at_checked(len).unwrap_or((after, ""));
            rest = tail;
            anchor.to_owned()
        });
        let new = rest.trim_start_matches('`').starts_with(" (new)");
        let line = before.matches('\n').count() + 1;
        out.push(Mention { line, path: path.to_owned(), anchor, new });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_follow_github() {
        assert_eq!(slug("The command palette"), "the-command-palette");
        assert_eq!(slug("Events, facts and threads"), "events-facts-and-threads");
        assert_eq!(slug("config.toml"), "configtoml");
        assert_eq!(slug("`source_hashes` and you"), "source_hashes-and-you");
        assert_eq!(slug("3. File formats"), "3-file-formats");
        assert_eq!(slug("Knowledge (who knows what, when)"), "knowledge-who-knows-what-when");
        assert_eq!(slug("Typst — a library"), "typst--a-library");
        assert_eq!(slug("Ünïcode Wörds"), "ünïcode-wörds");
    }

    #[test]
    fn anchors_number_duplicates_and_skip_code() {
        let text = "# Title\n\n## Notes\n\n```toml\n# not a heading\n```\n\n## Notes\n### Notes ##\n\
                    #### [Linked](x.md) `code`\n#nospace\n    # indented code\n";
        assert_eq!(anchors(text), ["title", "notes", "notes-1", "notes-2", "linked-code"]);
    }

    #[test]
    fn words_skip_fenced_code_only() {
        let text = "One two `three`.\n\n  ```toml\n  a = 1 # four five\n  ```\n\n| a | b |\n~~~~\n```\nx\n~~~~\nsix\n";
        // One, two, `three`., |, a, |, b, |, six.
        assert_eq!(word_count(text), 9);
        assert_eq!(word_count("````\n```\nstill code\n````\nout"), 1);
        assert_eq!(word_count("```\nnever closed\n"), 0);
    }

    #[test]
    fn links_skip_code_and_titles() {
        let text = "See [a](a.md#x) and ![img](<img dir/p.png>) and [t](b.md \"Title\").\n\
                    `[not](code.md)` and ``[nor `this`](y.md)``\n\n```\n[no](fence.md)\n```\n\
                    [ref]: refs/c.md\n[^1]: a footnote\n[nested](f(1).md) [web](https://x.org)\n";
        let found: Vec<_> = links(text).into_iter().map(|l| (l.line, l.target)).collect();
        assert_eq!(
            found,
            [
                (1, "a.md#x".to_owned()),
                (1, "img dir/p.png".into()),
                (1, "b.md".into()),
                (7, "refs/c.md".into()),
                (9, "f(1).md".into()),
                (9, "https://x.org".into()),
            ]
        );
    }

    #[test]
    fn code_spans_stop_at_paragraphs() {
        assert_eq!(without_code_spans("a `b` c"), "a     c");
        assert_eq!(without_code_spans("a `b\nc` d"), "a   \n   d");
        assert_eq!(without_code_spans("a `b\n\nc` [x](y)"), "a `b\n\nc` [x](y)");
    }

    #[test]
    fn mentions_take_anchors_and_new() {
        let text = "//! See `docs/design/ui/themes.md#licenses`, and docs/a.md.\n\
                    // `docs/plan.md` (new) and docs/b.md (new); ../docs/c.md; docs/dir/; mydocs/d.md\n";
        let found = mentions(text);
        let short: Vec<_> = found.iter().map(|m| (m.line, m.path.as_str(), m.anchor.as_deref(), m.new)).collect();
        assert_eq!(
            short,
            [
                (1, "docs/design/ui/themes.md", Some("licenses"), false),
                (1, "docs/a.md", None, false),
                (2, "docs/plan.md", None, true),
                (2, "docs/b.md", None, true),
            ]
        );
    }
}
