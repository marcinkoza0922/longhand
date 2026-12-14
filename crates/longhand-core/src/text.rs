//! Prose utilities.

/// Count words the way manuscript word counts usually do: whitespace-separated
/// runs that contain at least one letter or digit. Markdown emphasis markers
/// and punctuation-only tokens (`***`, `—`) don't count; hyphenated and
/// dash-joined words ("well—maybe") count once.
pub fn word_count(text: &str) -> usize {
    text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count()
}

/// The paragraphs of `prose`: maximal runs of non-blank lines, as byte ranges
/// without the trailing newline. Agents number paragraphs from 1 in this
/// order (`read_scene`, `add_annotation`; `docs/design/agents/milestone-5.md`).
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

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
