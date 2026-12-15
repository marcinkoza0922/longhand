//! Checks several targets share.

use std::ops::Range;

/// `range` can be sliced out of `text`.
#[track_caller]
pub fn in_text(text: &str, range: &Range<usize>, what: &str) {
    assert!(text.get(range.clone()).is_some(), "{what}: {range:?} isn't a range of {text:?} ({} bytes)", text.len());
}

/// `at` is a position in `text`.
#[track_caller]
pub fn position(text: &str, at: usize, what: &str) {
    assert!(text.is_char_boundary(at), "{what}: {at} isn't a position in {text:?} ({} bytes)", text.len());
}

/// `text` with `range` replaced by `with`; the range must be in it.
#[track_caller]
pub fn spliced(text: &str, range: &Range<usize>, with: &str) -> String {
    in_text(text, range, "an edit");
    let mut out = text.to_owned();
    out.replace_range(range.clone(), with);
    out
}
