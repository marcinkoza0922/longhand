//! Read a local EPUB snapshot in spine order. Package URLs only name ZIP
//! members. Nothing in the book is extracted, executed or fetched.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Cursor, Read as _};
use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use image::RgbaImage;
use zip::ZipArchive;

use super::convert;
use crate::{Error, Result, items::links};

mod markup;
mod package;
#[cfg(test)]
mod tests;

const MIB: usize = 1 << 20;
const MAX_FILE: usize = 128 * MIB;
const MAX_PART: usize = 8 * MIB;
const MAX_ROWS: usize = 200_000;

pub struct Book {
    digest: String,
    sections: Vec<Section>,
    contents: Vec<Destination>,
    pictures: BTreeMap<String, RgbaImage>,
}

pub struct Section {
    title: String,
    paragraphs: Vec<Paragraph>,
}

#[derive(Default)]
pub struct Paragraph {
    text: String,
    heading: bool,
    image: Option<String>,
    emphasis: Vec<(Range<usize>, Style)>,
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
struct Style {
    bold: bool,
    italic: bool,
}

/// Either a contents entry or a matching passage.
pub struct Destination {
    label: String,
    section: usize,
    paragraph: usize,
    found: Option<Range<usize>>,
}

impl Destination {
    pub fn label(&self) -> &str {
        &self.label
    }
    pub fn section(&self) -> usize {
        self.section
    }
    pub fn paragraph(&self) -> usize {
        self.paragraph
    }
    pub fn found(&self) -> Option<Range<usize>> {
        self.found.clone()
    }
}

impl Section {
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn paragraphs(&self) -> &[Paragraph] {
        &self.paragraphs
    }
}

impl Paragraph {
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn is_heading(&self) -> bool {
        self.heading
    }
    pub fn image(&self) -> Option<&str> {
        self.image.as_deref()
    }

    /// Non-overlapping byte ranges with their bold and italic flags.
    pub fn emphasis(&self) -> impl Iterator<Item = (Range<usize>, bool, bool)> + '_ {
        self.emphasis
            .iter()
            .map(|(range, style)| (range.clone(), style.bold, style.italic))
    }
}

fn invalid() -> Error {
    Error::Invalid("Couldn’t read this EPUB. It may be damaged or protected.".into())
}

fn too_large() -> Error {
    Error::Invalid("This EPUB is too large or complex to display.".into())
}

fn check(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Invalid("Cancelled".into()));
    }
    Ok(())
}

impl Book {
    pub fn open(root: &Path, path: &str, cancel: &AtomicBool) -> Result<Self> {
        let file = links::source(root, path)?;
        let mut source = File::open(&file).map_err(|e| Error::io(&file, e))?;
        let mut data = Vec::new();
        let mut buffer = vec![0; 65536];
        loop {
            check(cancel)?;
            let n = source.read(&mut buffer).map_err(|e| Error::io(&file, e))?;
            if n == 0 {
                break;
            }
            if data.len() + n > MAX_FILE {
                return Err(Error::Invalid("This EPUB exceeds 128 MiB.".into()));
            }
            data.extend_from_slice(buffer.get(..n).ok_or_else(invalid)?);
        }
        Self::read(&data, cancel)
    }

    fn read(data: &[u8], cancel: &AtomicBool) -> Result<Self> {
        let zip = ZipArchive::new(Cursor::new(data)).map_err(|_| invalid())?;
        if zip.len() > 32_768 {
            return Err(too_large());
        }
        let mut archive = Archive {
            zip,
            remaining: 32 * MIB,
        };
        let package = package::read(&mut archive)?;
        let mut sections = Vec::new();
        let mut contents = Vec::new();
        let mut rows = 0;
        let mut images = BTreeSet::new();
        for path in package.spine {
            check(cancel)?;
            let text = archive.text(&path)?;
            let body = markup::parse(&text, &path)?;
            if body.paragraphs.is_empty() {
                continue;
            }
            rows += body.paragraphs.len();
            if rows > MAX_ROWS {
                return Err(too_large());
            }
            for p in &body.paragraphs {
                if let Some(image) = &p.image
                    && images.len() < 512
                {
                    images.insert(image.clone());
                }
            }
            let section = sections.len();
            let start = contents.len();
            for (fragment, label) in package.toc.get(&path).into_iter().flatten() {
                let paragraph = body.anchors.get(fragment).copied().unwrap_or(0);
                if paragraph < body.paragraphs.len() {
                    contents.push(Destination {
                        label: label.clone(),
                        section,
                        paragraph,
                        found: None,
                    });
                }
            }
            let heading = body.paragraphs.iter().find(|p| p.heading);
            let title = contents
                .get(start)
                .map(|d| d.label.clone())
                .or_else(|| heading.map(|p| p.text.chars().take(160).collect()))
                .unwrap_or_else(|| format!("Section {}", section + 1));
            if contents.len() == start {
                contents.push(Destination {
                    label: title.clone(),
                    section,
                    paragraph: 0,
                    found: None,
                });
            }
            if contents.len() > 10_000 {
                return Err(too_large());
            }
            sections.push(Section {
                title,
                paragraphs: body.paragraphs,
            });
        }
        if sections.is_empty() {
            return Err(Error::Invalid("This EPUB has no readable sections.".into()));
        }
        let pictures = archive.pictures(images, cancel)?;
        Ok(Self {
            digest: blake3::hash(data).to_hex().to_string(),
            sections,
            contents,
            pictures,
        })
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }
    pub fn contents(&self) -> &[Destination] {
        &self.contents
    }

    /// Transfer the previews to the renderer without retaining a second pixel buffer.
    pub fn take_pictures(&mut self) -> BTreeMap<String, RgbaImage> {
        std::mem::take(&mut self.pictures)
    }

    pub fn find(&self, query: &str, cancel: &AtomicBool) -> Result<Vec<Destination>> {
        let query = query.split_whitespace().collect::<Vec<_>>().join(" ");
        if query.is_empty() {
            return Err(Error::Invalid("Enter text to find.".into()));
        }
        let pattern = regex::RegexBuilder::new(&regex::escape(&query))
            .case_insensitive(true)
            .build()
            .map_err(|_| Error::Invalid("Try a shorter phrase.".into()))?;
        let mut matches = Vec::new();
        for (section, s) in self.sections.iter().enumerate() {
            check(cancel)?;
            for (paragraph, p) in s.paragraphs.iter().enumerate() {
                if p.image.is_some() {
                    continue;
                }
                if let Some(m) = pattern.find(&p.text) {
                    if matches.len() == 1000 {
                        return Err(Error::Invalid(
                            "Over 1,000 matching passages. Try a longer phrase.".into(),
                        ));
                    }
                    let start = p.text.ceil_char_boundary(m.start().saturating_sub(40));
                    let label = p
                        .text
                        .get(start..)
                        .unwrap_or_default()
                        .chars()
                        .take(120)
                        .collect();
                    matches.push(Destination {
                        label,
                        section,
                        paragraph,
                        found: Some(m.range()),
                    });
                }
            }
        }
        if matches.is_empty() {
            return Err(Error::Invalid("No matching passages.".into()));
        }
        Ok(matches)
    }
}

struct Archive<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    remaining: usize,
}

impl Archive<'_> {
    fn member(&mut self, path: &str, limit: usize) -> Result<Vec<u8>> {
        let file = self.zip.by_name(path).map_err(|_| invalid())?;
        let limit = limit.min(self.remaining);
        let max = u64::try_from(limit).map_err(|_| too_large())?;
        if file.size() > max {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        file.take(max + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid())?;
        if bytes.len() > limit {
            return Err(too_large());
        }
        self.remaining -= bytes.len();
        Ok(bytes)
    }

    fn text(&mut self, path: &str) -> Result<String> {
        let bytes = self.member(path, MAX_PART)?;
        if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(&bytes) {
            let (text, errors) = encoding.decode_with_bom_removal(&bytes);
            if errors {
                return Err(invalid());
            }
            return Ok(text.into_owned());
        }
        String::from_utf8(bytes).map_err(|_| invalid())
    }

    // A missing, oversized or unsupported illustration leaves its alt text.
    fn pictures(
        &mut self,
        images: BTreeSet<String>,
        cancel: &AtomicBool,
    ) -> Result<BTreeMap<String, RgbaImage>> {
        self.remaining = 64 * MIB;
        let mut pictures = BTreeMap::new();
        let mut pixels = 16_000_000_u64;
        for name in images {
            check(cancel)?;
            let Ok(bytes) = self.member(&name, 16 * MIB) else {
                continue;
            };
            let path = Path::new(&name);
            let Ok(format) = convert::guess_format(path, &bytes) else {
                continue;
            };
            let Ok(info) = convert::header(path, &bytes, format) else {
                continue;
            };
            if info.width.max(info.height) > 16384
                || info.width.min(info.height) == 0
                || u64::from(info.width) * u64::from(info.height) > 16_000_000
            {
                continue;
            }
            let Ok(mut image) = convert::decode(path, &bytes, format) else {
                continue;
            };
            if info.width.max(info.height) > 1024 {
                image = image.thumbnail(1024, 1024);
            }
            let size = u64::from(image.width()) * u64::from(image.height());
            if size > pixels {
                break;
            }
            pixels -= size;
            pictures.insert(name, image.into_rgba8());
        }
        Ok(pictures)
    }
}
