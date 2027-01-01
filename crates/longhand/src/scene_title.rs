//! A title field edits only the writer's title. Navigation can show a
//! short excerpt in its place without writing it to the project.

use longhand_core::scene::{DocumentFile, UNTITLED};

pub fn field_text(title: &str) -> &str {
    if title == UNTITLED { "" } else { title }
}

pub fn stored(text: &str) -> &str {
    let title = text.trim();
    if title.is_empty() { UNTITLED } else { title }
}

pub fn label(scene: &DocumentFile) -> String {
    display(&scene.meta().title, scene.prose())
}

/// Also used with a pending title from the outline or inspector.
pub fn display(title: &str, prose: &str) -> String {
    if !field_text(title).trim().is_empty() {
        return title.to_owned();
    }
    // Keep even a single long word or a script without spaces short.
    let prose = prose.trim_start();
    let opening = prose.get(..prose.floor_char_boundary(1024)).unwrap_or_default();
    let first = longhand_core::text::first_words(opening, 6);
    if first.is_empty() {
        return UNTITLED.to_owned();
    }
    if let Some((end, _)) = first.char_indices().nth(60) {
        return format!("{}…", first.get(..end).unwrap_or_default().trim_end());
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_the_opening_only_until_named() {
        assert_eq!(display(UNTITLED, ""), UNTITLED);
        assert_eq!(display(UNTITLED, "***\n\n> A *quiet* day.\n\nIt was nearly noon."), "A quiet day. It was nearly…");
        assert_eq!(display("Arrival", "A quiet day."), "Arrival");
        assert_eq!(display(UNTITLED, &"風".repeat(70)), format!("{}…", "風".repeat(60)));
    }
}
