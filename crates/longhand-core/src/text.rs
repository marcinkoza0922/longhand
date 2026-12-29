//! Prose utilities.

/// Conventional Roman numerals for chapter headings and import patterns.
/// Larger values would need a convention for marking thousands.
pub(crate) fn roman(mut number: usize) -> Option<String> {
    if !(1..=3999).contains(&number) {
        return None;
    }
    let mut out = String::new();
    for (value, letters) in [
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"),
        (100, "C"), (90, "XC"), (50, "L"), (40, "XL"),
        (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    ] {
        while number >= value {
            out.push_str(letters);
            number -= value;
        }
    }
    Some(out)
}

/// Count words the way manuscript word counts usually do: whitespace-separated
/// runs that contain at least one letter or digit. Markdown emphasis markers
/// and punctuation-only tokens (`***`, `—`) don't count; hyphenated and
/// dash-joined words ("well—maybe") count once.
pub fn word_count(text: &str) -> usize {
    let projected = crate::draft::projection::Projection::new(text);
    let text = projected.text.as_ref();
    if text.is_ascii() && !text.contains("![") && !text.contains(":::") {
        let mut count = 0;
        let mut counted = false;
        for byte in text.as_bytes() {
            match byte {
                b'\t'..=b'\r' | b' ' => counted = false,
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' if !counted => {
                    count += 1;
                    counted = true;
                }
                _ => {}
            }
        }
        return count;
    }
    strip_images_and_fences(text)
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// Remove raw image syntax (`![alt](path){…}`) and Pandoc div fence lines
/// (`::: ...`) so filenames, paths and attributes never inflate word counts
/// or excerpts, while prose inside `::: left` / `::: right` still counts.
fn strip_images_and_fences(text: &str) -> String {
    if !text.contains("![") && !text.contains(":::") {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("::: spread")
            || trimmed.starts_with("::: left")
            || trimmed.starts_with("::: right")
            || trimmed.trim_end() == ":::"
        {
            out.push('\n');
            continue;
        }
        let mut rest = line;
        while let Some(idx) = rest.find("![") {
            if let Some(before) = rest.get(..idx) {
                out.push_str(before);
            }
            let after_bang = rest.get(idx + 2..).unwrap_or_default();
            if let Some(alt_end) = find_unescaped_close_bracket(after_bang)
                && let Some(after_alt) = after_bang.get(alt_end + 1..)
                && let Some(after_paren) = after_alt.strip_prefix('(')
                && let Some(path_end) = after_paren.find(')')
            {
                let mut skip = 2 + alt_end + 1 + 1 + path_end + 1;
                let tail = rest.get(idx + skip..).unwrap_or_default();
                if let Some(attr_len) = crate::manuscript::parse::images::attr_block_end(tail) {
                    skip += attr_len;
                }
                out.push(' ');
                rest = rest.get(idx + skip..).unwrap_or_default();
            } else {
                out.push_str("![");
                rest = after_bang;
            }
        }
        out.push_str(rest);
    }
    out
}

fn find_unescaped_close_bracket(s: &str) -> Option<usize> {
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            ']' => return Some(i),
            '\n' | '\r' => return None,
            _ => {}
        }
    }
    None
}

/// The paragraphs of `prose`: maximal runs of non-blank lines, as byte ranges
/// without the trailing newline. Agents number paragraphs from 1 in this
/// order (`read_document`, `add_annotation`; `docs/design/agents/milestone-5.md`).
pub fn paragraphs(prose: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut end = 0;
    let mut pos = 0;
    for line in prose.split_inclusive('\n') {
        let content = line.strip_suffix('\n').unwrap_or(line);
        let content = content.strip_suffix('\r').unwrap_or(content);
        if content.trim().is_empty() {
            if let Some(s) = start.take() {
                out.push(s..end);
            }
        } else {
            start.get_or_insert(pos);
            end = pos + content.len();
        }
        pos += line.len();
    }
    if let Some(s) = start {
        out.push(s..end);
    }
    out
}

/// Markdown text as plain text, for titles and matching: no escapes,
/// emphasis markers, footnote references or span attributes, and
/// whitespace collapsed.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut rest = chars.as_slice();
    while let Some((&c, after)) = rest.split_first() {
        let next = after.first().copied();
        rest = after;
        match c {
            '\\' if next.is_some_and(|n| n.is_ascii_punctuation()) => {
                out.extend(next);
                rest = after.get(1..).unwrap_or_default();
            }
            '*' | '_' => {}
            // A footnote reference, `[^id]`: dropped with its brackets.
            '[' if next == Some('^') => match after.iter().position(|&c| c == ']') {
                Some(end) => rest = after.get(end + 1..).unwrap_or_default(),
                None => out.push(c),
            },
            '[' => {}
            // Span attributes, `]{.smallcaps}`.
            ']' if next == Some('{') => {
                if let Some(end) = after.iter().position(|&c| c == '}') {
                    rest = after.get(end + 1..).unwrap_or_default();
                }
            }
            ']' => {}
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn excerpt_line(line: &str) -> bool {
    let line = line.trim();
    !(matches!(line, "" | ":::" | "::: centered" | "---")
        || line.starts_with("::: ")
        || (line.starts_with("[^") && line.contains("]:")))
}

/// First or last line of the story, skipping fences and footnote definitions.
/// Return its source range so the editor opens where the excerpt came from.
pub fn scene_edge(prose: &str, opening: bool) -> Option<std::ops::Range<usize>> {
    let mut offset = 0;
    let mut lines = prose.split_inclusive('\n').filter_map(|line| {
        let start = offset;
        offset += line.len();
        if !excerpt_line(line) {
            return None;
        }
        let line = line.trim_end();
        let end = start + line.len();
        let range = if line.starts_with('[') && line.ends_with("]{.smallcaps}") {
            start + 1..end - "]{.smallcaps}".len()
        } else {
            start..end
        };
        Some(range)
    });
    if opening { lines.next() } else { lines.last() }
}

/// The first `n` words of a scene's prose, without Markdown's marks, and
/// "…" if there are more.
pub fn first_words(prose: &str, n: usize) -> String {
    let projection = crate::draft::projection::Projection::new(prose);
    let mut words = projection.text
        .lines()
        .filter(|line| excerpt_line(line))
        .flat_map(str::split_whitespace)
        .map(|word| plain(word.trim_start_matches(['>', '#']).trim_end_matches('\\')))
        .filter(|w| !w.is_empty());
    let mut out: Vec<String> = words.by_ref().take(n).collect();
    if words.next().is_some()
        && let Some(last) = out.last_mut()
    {
        last.push('…');
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_edges_skip_the_fences_and_notes_at_a_transition() {
        let prose = "::: centered\n[Calder, 1157]{.smallcaps}\n:::\n\n“Été.”\n\n[^1]: A footnote.\n";
        assert_eq!(&prose[scene_edge(prose, true).unwrap()], "Calder, 1157");
        assert_eq!(&prose[scene_edge(prose, false).unwrap()], "“Été.”");
        assert_eq!(scene_edge("\n\n", false), None);
    }

    #[test]
    fn first_words_drop_marks() {
        assert_eq!(first_words("The *ship* came in[^1] on the tide.", 4), "The ship came in…");
        assert_eq!(first_words("> **Dear** Mara,", 5), "Dear Mara,");
        assert_eq!(first_words("", 5), "");
        assert_eq!(first_words("::: centered\n[At Dusk]{.smallcaps}\n:::\n\n***\n\nA bell.", 4), "At Dusk A bell.");
        assert_eq!(first_words("[^n]: note\n\n#\n\nSnow[^n] fell.", 6), "Snow fell.");
    }

    #[test]
    #[expect(clippy::single_range_in_vec_init, reason = "a list of one paragraph range")]
    fn splits_paragraphs() {
        let prose = "First line\nstill first.\n\n  \nSecond.\n\n***\n";
        let got: Vec<&str> = paragraphs(prose).into_iter().map(|r| &prose[r]).collect();
        assert_eq!(got, ["First line\nstill first.", "Second.", "***"]);
        assert!(paragraphs("").is_empty());
        assert_eq!(paragraphs("No newline"), [0..10]);
    }

    #[test]
    fn counts_words() {
        assert_eq!(word_count(""), 0);
        assert_eq!(word_count("The ship came in on the *evening* tide."), 8);
        assert_eq!(word_count("Well—maybe.\n\n***\n\n“Yes,” she said."), 4);
        assert_eq!(word_count("A twenty-one-gun salute — 21 guns"), 5);
        assert_eq!(word_count("She pressed ![Crescent seal](media/crescent.svg){height=1.2em} down."), 3);
        assert_eq!(word_count("![Map](media/harbour-map.png){.spread placement=float spine=gutter}"), 0);
        assert_eq!(word_count("::: spread {placement=break}\n![West](media/w.png)\n\n::: right\nPort Calder.\n:::\n:::"), 2);
    }
}
