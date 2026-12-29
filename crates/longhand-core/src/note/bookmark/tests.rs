//! Provider identity, destination and storage contracts.
use super::*;

fn source(address: &str) -> Bookmark {
    Bookmark {
        address: address.into(),
        ..Default::default()
    }
}

fn reopen(data: &Bookmark) {
    let text = Note::web(data.clone(), "Thoughts").unwrap().to_text();
    let note = Note::parse(&NotePath::new("Port.md").unwrap(), &text);
    assert_eq!(note.bookmark(), Some(data));
    assert_eq!(note.prose(), "Thoughts");
}

#[test]
fn collect_only_the_same_video() {
    let mut data = source("https://youtu.be/abcdef_-123?si=tracking&t=1h2m3s");
    let video = data.video().unwrap();
    assert_eq!(video.start, Some(3723));
    data.moments = video
        .moments(
            "0 Start\n1:23 Bell\n1:02:03 Boat\nhttps://m.youtube.com/watch?v=abcdef_-123#t=3m Dock",
        )
        .unwrap();
    assert_eq!(
        data.moments.iter().map(|m| m.seconds).collect::<Vec<_>>(),
        [0, 83, 3723, 180]
    );
    assert_eq!(
        video.destination(83),
        "https://www.youtube.com/watch?v=abcdef_-123&t=83s"
    );
    reopen(&data);
    assert!(
        data.check_retarget(&source("https://youtu.be/abcdef_-124"))
            .is_err()
    );
    for bad in [
        "1:60",
        "1:02\n62",
        "4294967296",
        "https://youtu.be/abcdef_-124?t=1",
        "https://youtu.be/abcdef_-123?t=1&start=2",
        "https://youtu.be/abcdef_-123?t=9999999h",
    ] {
        assert!(video.moments(bad).is_err(), "{bad}");
    }
    let list = (0..100)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(video.moments(&list).unwrap().len(), 100);
    assert!(
        video
            .moments(&format!("{list}\n\n100"))
            .unwrap_err()
            .contains("Line 102")
    );
    assert!(video.moments(&format!("1 {}", "a".repeat(257))).is_err());
}

#[test]
fn ordinary_bookmarks_are_still_usable() {
    for url in [
        "https://youtube.com.example/watch?v=abcdef_-123",
        "https://youtu.be/abcdef_-123?v=abcdef_-123",
        "https://youtube.com/watch?v=abcdef_-123&v=abcdef_-124",
        "https://youtu.be:123/abcdef_-123",
        "https://en.wikipedia.org.example/wiki/Ship",
    ] {
        let data = source(url);
        assert!(data.video().is_none() && data.article().is_none());
        reopen(&data);
    }
}

#[test]
fn permanent_link_matches_the_edition_and_retains_the_section() {
    let mut data = source("https://en.m.wikipedia.org/wiki/Port_of_Dover#Early%20years");
    data.revision = "https://en.wikipedia.org/w/index.php?title=Port+of+Dover&oldid=42".into();
    let article = data.article().unwrap();
    assert_eq!(article.revision, Some(42));
    assert_eq!(article.destination.fragment(), Some("Early%20years"));
    reopen(&data);
    data.revision.push_str("#Map");
    assert_eq!(data.article().unwrap().destination.fragment(), Some("Map"));
    for bad in [
        "fr.wikipedia.org/wiki/Port_of_Dover?oldid=42",
        "en.wikipedia.org/wiki/Other?oldid=42",
        "en.wikipedia.org/wiki/Port_of_Dover?oldid=0",
        "en.wikipedia.org/wiki/Port_of_Dover?oldid=1&oldid=2",
        "en.wikipedia.org/wiki/Port_of_Dover?oldid=2&action=edit",
    ] {
        data.revision = format!("https://{bad}");
        assert!(Note::web(data.clone(), "").is_err());
    }
    data.revision.clear();
    reopen(&data);
    data.address = format!("https://en.wikipedia.org/wiki/A#{}", "a".repeat(8155));
    data.revision = "https://en.wikipedia.org/wiki/A?oldid=42".into();
    assert!(browser_url(&data.address).is_some());
    assert!(data.article().is_none());
}

#[test]
fn malformed_moments_keep_the_whole_header_visible() {
    for entry in [
        r#"[42,"Bell"]"#,
        r#"{"seconds":42,"seconds":43,"label":"Bell"}"#,
        r#"{"seconds":42,"label":"Bell","extra":true}"#,
    ] {
        let text = format!(
            r#"<!-- longhand-bookmark {{"address":"https://youtu.be/abcdef_-123","moments":[{entry}]}} -->
Notes"#
        );
        let note = Note::parse(&NotePath::new("Source.md").unwrap(), &text);
        assert!(note.bookmark().is_none());
        assert_eq!(note.prose(), text);
    }
}

#[test]
fn changing_a_pinned_article_requires_a_separate_unpin() {
    let mut original = source("https://en.wikipedia.org/wiki/Port_of_Dover");
    original.revision = "https://en.wikipedia.org/wiki/Port_of_Dover?oldid=42".into();
    let mut next = source("https://en.m.wikipedia.org/w/index.php?title=Port+of+Dover#Map");
    assert!(original.check_retarget(&next).is_ok());
    for article in [
        "en.wikipedia.org/wiki/Ship",
        "fr.wikipedia.org/wiki/Port_of_Dover",
    ] {
        next.address = format!("https://{article}");
        next.revision = format!("https://{article}?oldid=43");
        reopen(&next);
        assert!(original.check_retarget(&next).is_err());
        next.revision.clear();
        assert!(original.check_retarget(&next).is_err());
    }
    original.revision.clear();
    assert!(original.check_retarget(&next).is_ok());
}
