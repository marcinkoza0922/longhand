//! Tests for the EPUB writer.
//! This file holds the shared helpers and sample book; the tests are in
//! `package` and `pages`.
use std::collections::BTreeMap;
use std::io::{Cursor, Read as _};

use uuid::Uuid;

use super::*;
use crate::Slug;
use crate::export::EpubOptions;
use crate::manuscript::{Block, Book, Chapter, Inline, Note, Scene};
use crate::scene::DocumentStatus;

mod package;
mod pages;

const OPF_NS: &str = "http://www.idpf.org/2007/opf";
const DC_NS: &str = "http://purl.org/dc/elements/1.1/";
const XHTML_NS: &str = "http://www.w3.org/1999/xhtml";
const OPS_NS: &str = "http://www.idpf.org/2007/ops";
const NCX_NS: &str = "http://www.daisy.org/z3986/2005/ncx/";

fn text(s: &str) -> Inline {
    Inline::Text(s.into())
}

fn para(content: Vec<Inline>) -> Block {
    Block::Paragraph(content)
}

fn scene(id: &str, blocks: Vec<Block>) -> Scene {
    Scene { marker: None, id: Slug::new(id).unwrap(), title: format!("Scene {id}"), status: DocumentStatus::Draft, blocks, words: 10 }
}

/// A book using every block and inline kind, with markup-like text
/// everywhere to check the escaping, and notes in two chapters.
fn sample_book() -> Book {
    let one = Chapter {
        opening: None,
        id: Slug::new("arrival").unwrap(),
        title: "Arrival & <Departure>".into(),
        scenes: vec![
            scene(
                "dockside",
                vec![
                    Block::Quote(vec![para(vec![text("All the sea's a stage."), Inline::LineBreak, text("— Anon")])]),
                    para(vec![
                        text("The ship came in"),
                        Inline::Note(1),
                        text(". "),
                        Inline::Emphasis(vec![text("Mara")]),
                        text(" waited, "),
                        Inline::Strong(vec![text("very "), Inline::Emphasis(vec![text("still")])]),
                        text(" & \"quiet\" <here>."),
                    ]),
                    Block::Heading { level: 2, content: vec![text("The Letter")] },
                    para(vec![text("It read: "), Inline::Raw("<b>{raw}</b>".into()), Inline::Note(2)]),
                    Block::SceneBreak,
                    para(vec![text("After the break.")]),
                ],
            ),
            scene(
                "harbour",
                vec![
                    Block::Centered(vec![para(vec![Inline::SmallCaps(vec![text("The End")])])]),
                    Block::Raw("| a | b |\n|---|---|\n| <1> | 2 |".into()),
                    Block::Heading { level: 9, content: vec![text("Too deep")] },
                ],
            ),
            scene("empty", Vec::new()),
        ],
    };
    let two = Chapter {
        opening: None,
        id: Slug::new("open-water").unwrap(),
        title: String::new(),
        scenes: vec![scene(
            "at-sea",
            vec![para(vec![text("Out at sea"), Inline::Note(3), text(" again"), Inline::Note(3)])],
        )],
    };
    Book {
        id: Uuid::parse_str("6f1c1a8e-2b7d-4a3c-9e5f-0123456789ab").unwrap(),
        title: "Harbour <Lights> & Co".into(),
        author: "Mira Hale".into(),
        byline: "M. K. Hale".into(),
        language: "en-GB".into(),
        scene_break: "~ ❦ ~".into(),
        divisions: Vec::new(),
        navigation: Default::default(),
        chapters: vec![one, two],
        assets: BTreeMap::new(),
        missing_assets: Vec::new(),
        notes: vec![
            Note {
                chapter: 0,
                blocks: vec![para(vec![text("A "), Inline::Emphasis(vec![text("real")]), text(" ship.")])],
            },
            Note {
                chapter: 0,
                blocks: vec![Block::Quote(vec![para(vec![text("Quoted note")])]), para(vec![text("Second <para>.")])],
            },
            Note { chapter: 1, blocks: vec![para(vec![text("Twice referenced"), Inline::Note(1)])] },
        ],
    }
}

fn options() -> EpubOptions {
    EpubOptions { cover: None, modified: Some("2026-12-14T09:30:15.75Z".parse().unwrap()) }
}

/// The entries of a zip, in order.
fn unzip(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut file = archive.by_index(i).unwrap();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            (file.name().unwrap().into_owned(), data)
        })
        .collect()
}

fn files(bytes: &[u8]) -> BTreeMap<String, String> {
    unzip(bytes)
        .into_iter()
        .filter(|(name, _)| !name.ends_with(".jpg") && !name.ends_with(".png"))
        .map(|(name, data)| (name, String::from_utf8(data).unwrap()))
        .collect()
}

fn parse(text: &str) -> roxmltree::Document<'_> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    roxmltree::Document::parse_with_options(text, options).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

fn find<'a, 'i>(doc: &'a roxmltree::Document<'i>, ns: &str, name: &str) -> Vec<roxmltree::Node<'a, 'i>> {
    doc.descendants().filter(|n| n.has_tag_name((ns, name))).collect()
}

fn texts(nodes: &[roxmltree::Node]) -> Vec<String> {
    nodes.iter().map(|n| n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect::<String>()).collect()
}

fn epub_type<'a>(node: &roxmltree::Node<'a, '_>) -> Option<&'a str> {
    node.attribute((OPS_NS, "type"))
}

/// A valid 1×1 PNG.
pub(in crate::export) fn tiny_png() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00,
        0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xFF, 0xFF, 0xFF, 0x7F, 0x00, 0x09, 0xFB, 0x03, 0xFD,
        0x2A, 0x86, 0xE3, 0x8A, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}
