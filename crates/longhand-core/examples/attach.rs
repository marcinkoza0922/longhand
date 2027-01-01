//! Time attaching annotations to a big scene:
//! `cargo run --release -p longhand-core --example attach -- [WORDS] [ANNOTATIONS]`.
//!
//! Builds a scene of WORDS words (8,000 by default) with ANNOTATIONS
//! annotations (300) of 2 to 30 words, then attaches them to the scene
//! unchanged, shifted, with one letter changed in every quote (fuzzy), and
//! with every quote deleted (fuzzy search that finds nothing).

use std::ops::Range;
use std::time::Instant;

use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind, DocumentAnnotations};
use longhand_core::num::LossyFrom;

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<usize>().expect("a number"));
    let words = args.next().unwrap_or(8_000);
    let count = args.next().unwrap_or(300);

    let prose = sample_prose(words);
    let starts: Vec<usize> = prose
        .char_indices()
        .filter(|&(i, c)| c.is_alphabetic() && (i == 0 || prose.get(..i).is_some_and(|s| s.ends_with(' '))))
        .map(|(i, _)| i)
        .collect();
    let ranges: Vec<Range<usize>> = (0..count)
        .filter_map(|n| {
            let first = n * starts.len().saturating_sub(40) / count;
            let start = *starts.get(first)?;
            let end = starts.get(first + 2 + n * 7 % 29)?.checked_sub(1)?;
            Some(start..end)
        })
        .collect();
    let mut set = DocumentAnnotations::default();
    for range in &ranges {
        set.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(range.clone()), &prose);
    }
    let file = set.to_jsonl(&prose);
    println!("{words} words ({} bytes), {count} annotations", prose.len());

    let shifted = format!("A new first paragraph.\n\n{prose}");
    let mut fuzzy = prose.clone();
    let mut deleted = prose.clone();
    for r in ranges.iter().rev() {
        fuzzy.replace_range(r.start + 1..r.start + 2, "#");
        deleted.replace_range(r.clone(), "");
    }
    for (name, text) in [("unchanged", &prose), ("shifted", &shifted), ("one letter changed", &fuzzy), ("deleted", &deleted)] {
        let (mut reread, _) = DocumentAnnotations::parse(&file);
        let t = Instant::now();
        reread.attach(text);
        let ms = t.elapsed().as_secs_f64() * 1000.;
        let orphans = reread.orphans().count();
        println!("{name:>20}: {ms:7.2} ms, {orphans} orphaned");
    }

    // What saving does: rewrite anchors, then attach to the saved prose.
    let t = Instant::now();
    set.reanchor(&prose);
    set.attach(&shifted);
    println!("{:>20}: {:7.2} ms", "reanchor + attach", t.elapsed().as_secs_f64() * 1000.);
}

/// A deterministic scene: words from a small vocabulary, in sentences and
/// paragraphs.
fn sample_prose(words: usize) -> String {
    const WORDS: &[&str] = &[
        "the", "tide", "Mara", "harbour", "gull", "rope", "and", "of", "waited", "said", "dock", "lantern", "a",
        "salt", "grey", "Voss", "captain", "letter", "coat", "night", "wind", "ship", "quietly", "never", "Zoë",
        "café", "over", "under", "her", "his", "was", "in", "nobody", "evening", "storm", "keel", "sails", "broke",
        "turned", "watched", "water", "light", "door", "stone", "window", "cold", "long", "before", "after",
    ];
    let mut rng: u64 = 7;
    let mut out = String::new();
    for i in 0..words {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        out.push_str(WORDS.get(usize::lossy_from(rng >> 33) % WORDS.len()).copied().unwrap_or_default());
        out.push_str(if i % 13 == 12 { ".\n\n" } else if i % 7 == 6 { ", " } else { " " });
    }
    out
}
