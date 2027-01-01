//! Print Markdown styling spans for a file's prose: `cargo run -p longhand-core --example spans -- FILE`.
#![expect(clippy::unwrap_used, reason = "a development tool; a panic is its error report")]

fn main() {
    let path = std::env::args().nth(1).expect("usage: spans FILE");
    let text = std::fs::read_to_string(&path).unwrap();
    let scene = path.ends_with(".html").then(|| {
        longhand_core::scene::DocumentFile::parse(std::path::Path::new(&path), &text, || {
            longhand_core::scene::DocumentMeta::new(longhand_core::Slug::new("scene").unwrap(), "Scene")
        }).unwrap()
    });
    let body = scene.as_ref().map_or_else(|| longhand_core::frontmatter::split(&text).body, |s| s.prose());
    let mut counts = std::collections::BTreeMap::new();
    for span in longhand_core::markdown::spans(body) {
        *counts.entry(format!("{:?}", span.kind)).or_insert(0) += 1;
    }
    println!("{counts:?}");
}
