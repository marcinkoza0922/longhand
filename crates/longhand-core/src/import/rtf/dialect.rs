//! Scrivener's dialect: constructs Scrivener keeps as *text* inside its RTF,
//! which any RTF reader would show as prose.
//!
//! - Inline footnotes, `{\Scrv_fn=` … `\end_Scrv_fn}`, and inline
//!   annotations, `{\Scrv_annot \color={…} \text=` … `\end_Scrv_annot}`:
//!   dropped and counted. Scrivener splits one note into several pairs
//!   where its formatting changes, and Scrivener for Windows writes one
//!   pair per paragraph; a note that opens right where one of its kind
//!   closed (nothing but paragraph breaks between) is counted once.
//! - Preserve Formatting, `{\Scrv_ps=` … `\end_Scrv_ps}`: the markers go,
//!   the text stays.
//! - Style markers, `<$Scr_Ps::0>`, `<!$Scr_Cs::4>`, `<$ScrKeepWithNext>`:
//!   dropped.
//!
//! The markers are found in the characters, whatever RTF groups or
//! formatting they were written in. Markers that don't pair (a closer with
//! nothing open, an opener never closed) stay as the text they are.

use super::{Atom, Dropped};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Footnote,
    Annotation,
    Preserve,
}

#[derive(Debug, Clone, Copy)]
struct Marker {
    kind: Kind,
    open: bool,
    /// The atoms the marker covers.
    start: usize,
    end: usize,
}

const OPENERS: [(&str, Kind); 3] =
    [("{\\Scrv_fn=", Kind::Footnote), ("{\\Scrv_annot", Kind::Annotation), ("{\\Scrv_ps=", Kind::Preserve)];
const CLOSERS: [(&str, Kind); 3] =
    [("\\end_Scrv_fn}", Kind::Footnote), ("\\end_Scrv_annot}", Kind::Annotation), ("\\end_Scrv_ps}", Kind::Preserve)];
/// An annotation's opener runs on to its text: `{\Scrv_annot \color={…} \text=`.
const ANNOTATION_TEXT: &str = "\\text=";
/// How far an annotation's `\text=` may be from its start.
const MAX_ANNOTATION_HEAD: usize = 200;

/// Remove Scrivener's notes and markers from `atoms`, counting the notes in
/// `dropped`.
pub(super) fn rewrite(atoms: Vec<Atom>, dropped: &mut Dropped) -> Vec<Atom> {
    let atoms = remove_notes(atoms, dropped);
    remove_style_markers(atoms)
}

fn remove_notes(atoms: Vec<Atom>, dropped: &mut Dropped) -> Vec<Atom> {
    let markers = find_markers(&atoms);
    if markers.is_empty() {
        return atoms;
    }
    // What to cut, as ranges of atoms in order; `true` when a paragraph
    // break stays in the cut's place.
    let mut cuts: Vec<(usize, usize, bool)> = Vec::new();

    // Notes pair by depth, so that a note opened before the previous one's
    // closer (two notes typed one after the other) is cut with it.
    let mut depth = 0;
    let mut region_start = 0;
    let mut region_counts: Vec<Kind> = Vec::new();
    let mut first_opener_end = 0;
    let mut previous: Option<(usize, Kind)> = None;
    for marker in markers.iter().filter(|m| m.kind != Kind::Preserve) {
        if marker.open {
            if depth == 0 {
                region_start = marker.start;
                first_opener_end = marker.end;
                region_counts.clear();
                // A continuation of the note just closed: count it once.
                let continues = previous.is_some_and(|(end, kind)| {
                    let between = atoms.get(end..marker.start).unwrap_or_default();
                    kind == marker.kind && between.iter().all(|a| !matches!(a, Atom::Char(..)))
                });
                if !continues {
                    region_counts.push(marker.kind);
                }
            } else {
                region_counts.push(marker.kind);
            }
            depth += 1;
        } else if depth > 0 {
            depth -= 1;
            if depth == 0 {
                let keep_break = atoms.get(first_opener_end) == Some(&Atom::Par)
                    || (marker.start > 0 && atoms.get(marker.start - 1) == Some(&Atom::Par));
                cuts.push((region_start, marker.end, keep_break));
                for kind in &region_counts {
                    match kind {
                        Kind::Footnote => dropped.footnotes += 1,
                        Kind::Annotation | Kind::Preserve => dropped.annotations += 1,
                    }
                }
                previous = Some((marker.end, marker.kind));
            }
        }
        // A closer with nothing open stays as text.
    }
    // An opener never closed stays as text, with everything after it.

    // Preserve Formatting markers pair simply; those inside a cut note go
    // with it.
    // The note cuts are in order and don't overlap.
    let inside_cut = |i: usize| {
        let after = cuts.partition_point(|&(s, _, _)| s <= i);
        after.checked_sub(1).and_then(|k| cuts.get(k)).is_some_and(|&(_, end, _)| i < end)
    };
    let mut open_preserve: Option<Marker> = None;
    let mut preserve_cuts = Vec::new();
    for marker in markers.iter().filter(|m| m.kind == Kind::Preserve) {
        if marker.open {
            open_preserve = Some(*marker);
        } else if let Some(opener) = open_preserve.take() {
            preserve_cuts.push((opener.start, opener.end, false));
            preserve_cuts.push((marker.start, marker.end, false));
        }
    }
    preserve_cuts.retain(|&(s, _, _)| !inside_cut(s));
    cuts.extend(preserve_cuts);
    cuts.sort_by_key(|&(s, _, _)| s);

    let mut out = Vec::with_capacity(atoms.len());
    let mut next = 0;
    for (start, end, keep_break) in cuts {
        if start < next {
            continue;
        }
        out.extend_from_slice(atoms.get(next..start).unwrap_or_default());
        if keep_break {
            out.push(Atom::Par);
        }
        next = end;
    }
    out.extend_from_slice(atoms.get(next..).unwrap_or_default());
    out
}

/// Every note marker in `atoms`, in order.
fn find_markers(atoms: &[Atom]) -> Vec<Marker> {
    let mut markers = Vec::new();
    let mut i = 0;
    while let Some(&atom) = atoms.get(i) {
        let Atom::Char(c, _) = atom else {
            i += 1;
            continue;
        };
        let found = match c {
            '{' => OPENERS.iter().find(|(text, _)| matches_at(atoms, i, text)).map(|&(text, kind)| {
                let mut end = i + text.chars().count();
                if kind == Kind::Annotation {
                    // Find `\text=`; the colour between is part of the marker.
                    let limit = (end + MAX_ANNOTATION_HEAD).min(atoms.len());
                    if let Some(j) = (end..limit).find(|&j| matches_at(atoms, j, ANNOTATION_TEXT)) {
                        end = j + ANNOTATION_TEXT.len();
                    }
                }
                Marker { kind, open: true, start: i, end }
            }),
            '\\' => CLOSERS.iter().find(|(text, _)| matches_at(atoms, i, text)).map(|&(text, kind)| Marker {
                kind,
                open: false,
                start: i,
                end: i + text.chars().count(),
            }),
            _ => None,
        };
        match found {
            Some(marker) => {
                i = marker.end;
                markers.push(marker);
            }
            None => i += 1,
        }
    }
    markers
}

/// Whether the characters at `i` spell `text`, ignoring ASCII case.
fn matches_at(atoms: &[Atom], i: usize, text: &str) -> bool {
    let mut j = i;
    for expected in text.chars() {
        match atoms.get(j) {
            Some(Atom::Char(c, _)) if c.eq_ignore_ascii_case(&expected) => j += 1,
            _ => return false,
        }
    }
    true
}

/// Drop Scrivener 3's style markers: `<$Scr_Ps::0>`, `<!$Scr_Ps::0>`,
/// `<$Scr_Cs::4>`, `<$Scr_H::1>`, `<$ScrKeepWithNext>`.
fn remove_style_markers(atoms: Vec<Atom>) -> Vec<Atom> {
    let mut out = Vec::with_capacity(atoms.len());
    let mut rest = atoms.as_slice();
    while let Some((&atom, after)) = rest.split_first() {
        if matches!(atom, Atom::Char('<', _))
            && let Some(len) = style_marker_len(rest)
        {
            rest = rest.get(len..).unwrap_or_default();
            continue;
        }
        out.push(atom);
        rest = after;
    }
    out
}

/// The length of the style marker at the start of `atoms`, if one is.
fn style_marker_len(atoms: &[Atom]) -> Option<usize> {
    let chars = atoms.iter().take(64).map_while(|a| match a {
        Atom::Char(c, _) => Some(*c),
        Atom::Line | Atom::Par => None,
    });
    let text: String = chars.collect();
    let rest = text.strip_prefix('<')?;
    let rest = rest.strip_prefix('!').unwrap_or(rest);
    let rest = rest.strip_prefix("$Scr")?;
    let mut rest = rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
    if let Some(after) = rest.strip_prefix("::") {
        let digits_end = after.trim_start_matches(|c: char| c.is_ascii_digit());
        if digits_end.len() == after.len() {
            return None;
        }
        rest = digits_end;
    }
    let after = rest.strip_prefix('>')?;
    // The marker is ASCII: its bytes are its characters.
    Some(text.len() - after.len())
}
