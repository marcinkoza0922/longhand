//! Prose utilities.

/// Count words the way manuscript word counts usually do: whitespace-separated
/// runs that contain at least one letter or digit. Markdown emphasis markers
/// and punctuation-only tokens (`***`, `—`) don't count; hyphenated and
/// dash-joined words ("well—maybe") count once.
pub fn word_count(text: &str) -> usize {
    text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_words() {
        assert_eq!(word_count(""), 0);
        assert_eq!(word_count("The ship came in on the *evening* tide."), 8);
        assert_eq!(word_count("Well—maybe.\n\n***\n\n“Yes,” she said."), 4);
        assert_eq!(word_count("A twenty-one-gun salute — 21 guns"), 5);
    }
}
