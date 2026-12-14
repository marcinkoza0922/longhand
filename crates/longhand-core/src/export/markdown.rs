//! Markdown export (`docs/design.md` §9): one Pandoc-compatible file.
//! Placeholder: the writer lands in milestone 8.

use crate::manuscript::Book;

pub(super) fn write(book: &Book) -> String {
    let mut out = format!("# {}\n", book.title);
    for chapter in &book.chapters {
        out.push_str(&format!("\n# {}\n", chapter.title));
    }
    out
}
