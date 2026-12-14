//! A split scene's prose: its blocks rendered as Markdown, and its
//! footnotes renumbered from 1 and appended.

use std::collections::BTreeMap;
use std::ops::Range;

use super::{SourceBlock, SourceKind};

/// A scene's blocks as prose: paragraphs separated by blank lines,
/// consecutive quote blocks as one quote, consecutive centered blocks in
/// one `::: centered` fence.
pub(super) fn render(blocks: &[SourceBlock]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for run in blocks.chunk_by(|a, b| a.kind == b.kind) {
        let Some(kind) = run.first().map(|b| b.kind) else { continue };
        let texts: Vec<&str> = run.iter().map(|b| b.text.trim()).filter(|t| !t.is_empty()).collect();
        match kind {
            SourceKind::Quote => {
                let quoted: Vec<String> = texts
                    .iter()
                    .map(|t| {
                        t.lines()
                            .map(|l| if l.is_empty() { ">".to_owned() } else { format!("> {l}") })
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .collect();
                parts.push(quoted.join("\n>\n"));
            }
            SourceKind::Centered => parts.push(format!("::: centered\n{}\n:::", texts.join("\n\n"))),
            SourceKind::Heading(level) => {
                for text in texts {
                    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    parts.push(format!("{} {line}", "#".repeat(level.into())));
                }
            }
            SourceKind::Paragraph => parts.extend(texts.into_iter().map(str::to_owned)),
            SourceKind::PageBreak => {}
        }
    }
    let mut prose = parts.join("\n\n");
    if !prose.is_empty() {
        prose.push('\n');
    }
    prose
}

/// The footnote references in `text` that aren't escaped: their byte
/// ranges and labels.
pub(super) fn footnote_refs(text: &str) -> Vec<(Range<usize>, &str)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        match byte {
            b'\\' => i += 2,
            b'[' if bytes.get(i + 1) == Some(&b'^') => {
                // `[^` is ASCII, so the label starts on a character boundary.
                let label = text.get(i + 2..).and_then(|rest| rest.split_once(']')).map(|(label, _)| label);
                match label {
                    Some(label) if !label.is_empty() && !label.contains(char::is_whitespace) => {
                        let end = i + 2 + label.len() + 1;
                        out.push((i..end, label));
                        i = end;
                    }
                    _ => i += 2,
                }
            }
            _ => i += 1,
        }
    }
    out
}

/// `prose` with its footnote references renumbered from 1 and the
/// definitions they refer to appended. References to footnotes `doc`
/// doesn't define are left alone. Labels used go into `used`.
pub(super) fn with_footnotes(
    prose: &str,
    footnotes: &BTreeMap<String, String>,
    used: &mut std::collections::BTreeSet<String>,
) -> String {
    let refs = footnote_refs(prose);
    let mut numbers: Vec<&str> = Vec::new();
    for (_, label) in &refs {
        if footnotes.contains_key(*label) && !numbers.contains(label) {
            numbers.push(label);
        }
    }
    if numbers.is_empty() {
        return prose.to_owned();
    }
    let mut out = String::with_capacity(prose.len() + 64);
    let mut last = 0;
    for (range, label) in &refs {
        if let Some(n) = numbers.iter().position(|l| l == label) {
            out.push_str(prose.get(last..range.start).unwrap_or_default());
            out.push_str(&format!("[^{}]", n + 1));
            last = range.end;
        }
    }
    out.push_str(prose.get(last..).unwrap_or_default());
    for (n, label) in numbers.iter().enumerate() {
        used.insert((*label).to_owned());
        let text = footnotes.get(*label).map_or("", |text| text.trim());
        let mut lines = text.lines();
        out.push_str(&format!("\n[^{}]: {}\n", n + 1, lines.next().unwrap_or("")));
        for line in lines {
            if line.trim().is_empty() {
                out.push('\n');
            } else {
                out.push_str(&format!("    {line}\n"));
            }
        }
    }
    out
}
