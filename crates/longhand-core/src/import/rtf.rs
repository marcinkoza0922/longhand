//! RTF to Markdown, for Scrivener's documents
//! (`docs/design/import-export/import.md`): paragraphs, italic and bold;
//! code pages, `\uN` with `\ucN`, Cocoa line breaks; pictures, fields'
//! instructions and other destinations skipped.
//!
//! No crate reads Scrivener's RTF well, so this is a small reader of our
//! own, in three steps:
//!
//! 1. `Parser` tokenizes the RTF (control words, control symbols, groups,
//!    text) and keeps a state per group, producing a flat list of
//!    `Atom`s: characters with their bold and italic, line breaks and
//!    paragraph ends. Destinations we don't want (font and color tables,
//!    pictures, headers, fields' instructions, footnotes…) are skipped.
//! 2. `dialect` removes what Scrivener writes *as text* inside its RTF:
//!    inline footnotes and annotations (`{\Scrv_fn=…\end_Scrv_fn}`), and
//!    style markers (`<$Scr_Ps::0>`).
//! 3. `markdown` writes the atoms as Longhand's Markdown: paragraphs,
//!    `*italic*`, `**bold**`, with Markdown's own characters escaped.
//!
//! It never panics, whatever the input (unbalanced braces, a truncated
//! file), and runs in time linear in the input.

mod dialect;
mod markdown;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use encoding_rs::Encoding;

/// A converted document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Converted {
    /// In Longhand's Markdown dialect: paragraphs separated by blank
    /// lines, `*italic*`, `**bold**`.
    pub markdown: String,
    /// What was dropped ("2 inline comments", "1 footnote").
    pub warnings: Vec<String>,
}

/// Convert an RTF document to Markdown. Input that isn't RTF at all is read
/// as plain text, a paragraph per line.
pub fn to_markdown(rtf: &[u8]) -> Converted {
    let conversion = convert(rtf);
    Converted { markdown: conversion.markdown, warnings: conversion.dropped.warnings() }
}

/// What a conversion dropped, counted, so that an import of many documents
/// can report one total.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Dropped {
    /// RTF footnotes (`\footnote`) and Scrivener's inline footnotes.
    pub footnotes: usize,
    /// Scrivener's inline annotations.
    pub annotations: usize,
    /// Word comments (`\annotation`).
    pub comments: usize,
    /// Scrivener's comments and linked footnotes: links to
    /// `scrivcmt://<id>` over the words they mark. Their words are kept;
    /// their bodies live beside the document (`content.comments`), which
    /// tells comments from footnotes.
    pub linked: usize,
    /// Pictures (`\pict`, Cocoa attachments).
    pub pictures: usize,
}

impl Dropped {
    pub fn add(&mut self, other: Dropped) {
        self.footnotes += other.footnotes;
        self.annotations += other.annotations;
        self.comments += other.comments;
        self.linked += other.linked;
        self.pictures += other.pictures;
    }

    /// One line per kind dropped: "2 footnotes dropped". Linked comments
    /// count as comments.
    pub fn warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut line = |n: usize, one: &str, many: &str| {
            if n > 0 {
                out.push(format!("{n} {} dropped", if n == 1 { one } else { many }));
            }
        };
        line(self.footnotes, "footnote", "footnotes");
        line(self.annotations, "inline annotation", "inline annotations");
        line(self.comments + self.linked, "comment", "comments");
        line(self.pictures, "picture", "pictures");
        out
    }
}

/// A conversion with its counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Conversion {
    pub markdown: String,
    pub dropped: Dropped,
}

/// Convert, keeping the counts (see [`to_markdown`]).
pub(crate) fn convert(input: &[u8]) -> Conversion {
    if !is_rtf(input) {
        return Conversion { markdown: plain_to_markdown(&decode_text(input)), dropped: Dropped::default() };
    }
    let mut parser = Parser::new(input);
    parser.run();
    let mut dropped = parser.dropped;
    let atoms = dialect::rewrite(parser.atoms, &mut dropped);
    Conversion { markdown: markdown::write(&atoms), dropped }
}

/// Plain text as Markdown: a paragraph per non-empty line, Markdown's own
/// characters escaped. For synopses and other text files.
pub(crate) fn plain_to_markdown(text: &str) -> String {
    let mut atoms = Vec::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => atoms.push(Atom::Par),
            '\r' => {}
            c => atoms.push(Atom::Char(c, Style::default())),
        }
    }
    markdown::write(&atoms)
}

/// Text from a file Scrivener (or another program) wrote: UTF-8 (without
/// its byte-order mark), or Windows-1252 if it isn't valid UTF-8. Line
/// ends become `\n`. The app reads Markdown and text manuscripts with it.
pub fn decode_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(bytes).0.into_owned(),
    };
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Whether `input` starts like an RTF document (`{\rtf`), after any
/// whitespace or byte-order mark.
fn is_rtf(input: &[u8]) -> bool {
    let input = input.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(input);
    let start = input.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(input.len());
    input[start..].starts_with(b"{\\rtf")
}

/// Character formatting that survives into Markdown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Style {
    pub bold: bool,
    pub italic: bool,
}

impl Style {
    /// What two styles have in common.
    fn and(self, other: Style) -> Style {
        Style { bold: self.bold && other.bold, italic: self.italic && other.italic }
    }
}

/// The reader's output: the document as a flat list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Atom {
    Char(char, Style),
    /// A line break inside a paragraph (`\line`).
    Line,
    /// The end of a paragraph (`\par`, Cocoa's `\` + newline, `\page`).
    Par,
}

/// Where a group's text goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dest {
    /// The document's text.
    Text,
    /// Nowhere: a destination we skip, with everything inside it.
    Skip,
    /// The font table, read for each font's character set.
    FontTable,
    /// A field's instruction (`HYPERLINK "…"`), read to recognize
    /// Scrivener's comment links, then dropped.
    FieldInst,
}

/// The state a group starts with, restored when it ends.
#[derive(Debug, Clone, Copy)]
struct Group {
    dest: Dest,
    bold: bool,
    italic: bool,
    /// Tracked, but plain text in Markdown.
    underline: bool,
    /// Hidden text (`\v`) is dropped.
    hidden: bool,
    /// How many fallback characters follow a `\uN` (`\ucN`, default 1).
    uc: u32,
    /// The current font (`\fN`), for its character set.
    font: Option<i32>,
    /// A Cocoa attachment's group (`\NeXTGraphic`): the `¬` written right
    /// after it stands for the picture and is dropped too.
    attachment: bool,
}

/// Groups nest at most this deep; deeper braces are counted but their state
/// isn't kept.
const MAX_DEPTH: usize = 1000;
/// A field instruction longer than this is cut (Scrivener's are short).
const MAX_FIELD_INSTRUCTION: usize = 1024;

struct Parser<'a> {
    input: &'a [u8],
    pos: usize,
    state: Group,
    stack: Vec<Group>,
    /// Groups opened beyond [`MAX_DEPTH`], still to close.
    overflow: usize,
    /// The document's outermost group has ended: the rest is ignored.
    done: bool,
    /// `\*` was just read: the next control word names a destination to
    /// skip unless we know it.
    ignorable: bool,
    /// Fallback characters still to skip after a `\uN`.
    skip: u32,
    /// The first half of a UTF-16 surrogate pair written as two `\uN`.
    high_surrogate: Option<u16>,
    /// Bytes from `\'hh` (or raw 8-bit text) not yet decoded: decoded
    /// together, so double-byte code pages work.
    bytes: Vec<u8>,
    /// The document's code page (`\ansicpg`, default 1252).
    ansi: &'static Encoding,
    /// The default font (`\deffN`).
    default_font: Option<i32>,
    /// Fonts whose character set implies another code page.
    font_encodings: HashMap<i32, &'static Encoding>,
    /// The font being defined in the font table.
    defining_font: Option<i32>,
    field_instruction: String,
    /// Drop the next character if it is the `¬` of a Cocoa attachment.
    drop_attachment_char: bool,
    atoms: Vec<Atom>,
    dropped: Dropped,
}

impl<'a> Parser<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self {
            input,
            pos: 0,
            state: Group {
                dest: Dest::Text,
                bold: false,
                italic: false,
                underline: false,
                hidden: false,
                uc: 1,
                font: None,
                attachment: false,
            },
            stack: Vec::new(),
            overflow: 0,
            done: false,
            ignorable: false,
            skip: 0,
            high_surrogate: None,
            bytes: Vec::new(),
            ansi: encoding_rs::WINDOWS_1252,
            default_font: None,
            font_encodings: HashMap::new(),
            defining_font: None,
            field_instruction: String::new(),
            drop_attachment_char: false,
            atoms: Vec::with_capacity(input.len() / 2),
            dropped: Dropped::default(),
        }
    }

    fn run(&mut self) {
        // Skip to the document's first group.
        self.pos = self.input.iter().position(|&b| b == b'{').unwrap_or(self.input.len());
        while self.pos < self.input.len() && !self.done {
            let b = self.input[self.pos];
            match b {
                b'{' => {
                    self.pos += 1;
                    self.open_group();
                }
                b'}' => {
                    self.pos += 1;
                    self.close_group();
                }
                b'\\' => self.control(),
                // Line ends in RTF source are only for readability.
                b'\r' | b'\n' => self.pos += 1,
                _ => {
                    self.pos += 1;
                    self.text_byte(b);
                }
            }
        }
        self.flush_bytes();
    }

    fn open_group(&mut self) {
        self.flush_bytes();
        self.skip = 0;
        self.ignorable = false;
        if self.stack.len() >= MAX_DEPTH {
            self.overflow += 1;
            return;
        }
        self.stack.push(self.state);
        self.state.attachment = false;
    }

    fn close_group(&mut self) {
        self.flush_bytes();
        self.skip = 0;
        self.ignorable = false;
        if self.overflow > 0 {
            self.overflow -= 1;
            return;
        }
        // A stray closing brace (more `}` than `{`) is ignored.
        let Some(parent) = self.stack.pop() else { return };
        let ended = std::mem::replace(&mut self.state, parent);
        if ended.dest == Dest::FieldInst && parent.dest != Dest::FieldInst {
            self.end_field_instruction();
        }
        if ended.attachment {
            self.drop_attachment_char = true;
        }
        if self.stack.is_empty() {
            self.done = true;
        }
    }

    /// A backslash: a control word, a control symbol or `\'hh`.
    fn control(&mut self) {
        let Some(&next) = self.input.get(self.pos + 1) else {
            self.pos += 1;
            return;
        };
        if next.is_ascii_alphabetic() {
            self.control_word();
        } else if next == b'\'' {
            self.hex_byte();
        } else {
            self.pos += 2;
            self.control_symbol(next);
        }
    }

    fn control_word(&mut self) {
        self.flush_bytes();
        let input = self.input;
        let start = self.pos + 1;
        let mut end = start;
        while end < input.len() && input[end].is_ascii_alphabetic() {
            end += 1;
        }
        // Only ASCII letters: always valid UTF-8.
        let name = std::str::from_utf8(&input[start..end]).unwrap_or("");
        let mut pos = end;
        let negative = input.get(pos) == Some(&b'-') && input.get(pos + 1).is_some_and(u8::is_ascii_digit);
        if negative {
            pos += 1;
        }
        let digits_start = pos;
        let mut value: i64 = 0;
        while pos < input.len() && input[pos].is_ascii_digit() {
            // Absurdly long numbers are read to their end but saturate.
            value = (value * 10 + i64::from(input[pos] - b'0')).min(i64::from(i32::MAX));
            pos += 1;
        }
        let param = (pos > digits_start).then(|| (if negative { -value } else { value }) as i32);
        // A space after a control word is its delimiter, not text.
        if input.get(pos) == Some(&b' ') {
            pos += 1;
        }
        self.pos = pos;
        if name == "bin" {
            // Raw binary data follows: skip it whatever the destination.
            let len = param.unwrap_or(0).max(0) as usize;
            self.pos = self.pos.saturating_add(len).min(input.len());
            return;
        }
        self.word(name, param);
    }

    /// `\'hh`: a byte in the current code page.
    fn hex_byte(&mut self) {
        let hex = |b: Option<&u8>| b.and_then(|b| (*b as char).to_digit(16));
        let high = hex(self.input.get(self.pos + 2));
        let low = hex(self.input.get(self.pos + 3));
        let (Some(high), Some(low)) = (high, low) else {
            // Malformed: skip the `\'` and whatever valid digit follows.
            self.pos += if high.is_some() { 3 } else { 2 };
            return;
        };
        self.pos += 4;
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        if self.state.dest == Dest::Text && !self.state.hidden {
            self.bytes.push((high * 16 + low) as u8);
        }
    }

    fn control_symbol(&mut self, symbol: u8) {
        self.flush_bytes();
        if symbol == b'*' {
            self.ignorable = true;
            return;
        }
        if symbol == b'\n' || symbol == b'\r' {
            // Cocoa ends paragraphs with a backslash before the newline.
            self.paragraph();
            return;
        }
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        match symbol {
            b'\\' | b'{' | b'}' => self.literal(symbol as char),
            b'~' => self.literal('\u{a0}'),
            // A non-breaking hyphen: a plain hyphen reads (and counts) better.
            b'_' => self.literal('-'),
            // An optional hyphen, and index or formula marks: nothing to show.
            _ => {}
        }
    }

    /// A character of text in the source.
    fn text_byte(&mut self, b: u8) {
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        if b >= 0x80 {
            // Raw 8-bit text, as some writers emit: a byte of the code page.
            if self.state.dest == Dest::Text && !self.state.hidden {
                self.bytes.push(b);
            }
            return;
        }
        self.flush_bytes();
        match b {
            b'\t' => self.literal(' '),
            _ => self.literal(b as char),
        }
    }

    /// A control word with its parameter.
    fn word(&mut self, name: &str, param: Option<i32>) {
        if self.state.dest == Dest::Skip {
            return;
        }
        if std::mem::take(&mut self.ignorable) {
            // `{\*\name …}`: skip it unless it's one we read.
            match name {
                "fldinst" => self.start_field_instruction(),
                "footnote" => self.skip_counted(|d| d.footnotes += 1),
                "annotation" => self.skip_counted(|d| d.comments += 1),
                "shppict" => self.skip_counted(|d| d.pictures += 1),
                _ => self.state.dest = Dest::Skip,
            }
            return;
        }
        match self.state.dest {
            Dest::FontTable => {
                self.font_table_word(name, param);
                return;
            }
            Dest::FieldInst => return,
            Dest::Text | Dest::Skip => {}
        }
        if self.skip > 0 && name != "u" {
            // A control word standing as a `\u`'s fallback.
            self.skip -= 1;
            return;
        }
        let on = param != Some(0);
        match name {
            // Destinations.
            "fonttbl" => self.state.dest = Dest::FontTable,
            "fldinst" => self.start_field_instruction(),
            "pict" => self.skip_counted(|d| d.pictures += 1),
            "NeXTGraphic" => {
                self.skip_counted(|d| d.pictures += 1);
                self.state.attachment = true;
            }
            "footnote" => self.skip_counted(|d| d.footnotes += 1),
            "annotation" => self.skip_counted(|d| d.comments += 1),
            "colortbl" | "expandedcolortbl" | "stylesheet" | "info" | "listtable" | "listoverridetable"
            | "listtext" | "pntext" | "pntxta" | "pntxtb" | "header" | "headerl" | "headerr" | "headerf" | "footer"
            | "footerl" | "footerr" | "footerf" | "ftnsep" | "ftnsepc" | "ftncn" | "aftnsep" | "aftnsepc"
            | "aftncn" | "nonshppict" | "shprslt" | "objdata" | "themedata" | "colorschememapping" | "latentstyles"
            | "datastore" | "xmlnstbl" | "rsidtbl" | "generator" | "revtbl" | "filetbl" | "bkmkstart" | "bkmkend"
            | "xe" | "tc" | "txe" | "template" | "docvar" | "userprops" => self.state.dest = Dest::Skip,
            // Breaks.
            "par" | "sect" | "page" | "column" | "row" => self.paragraph(),
            "line" => self.line(),
            "tab" | "cell" | "nestcell" => self.literal(' '),
            // Character formatting.
            "b" => self.state.bold = on,
            "i" => self.state.italic = on,
            "ul" => self.state.underline = on,
            "ulnone" => self.state.underline = false,
            "v" => self.state.hidden = on,
            "plain" => {
                self.state.bold = false;
                self.state.italic = false;
                self.state.underline = false;
                self.state.hidden = false;
                self.state.font = None;
            }
            "f" => self.state.font = param,
            "uc" => self.state.uc = param.unwrap_or(1).clamp(0, 16) as u32,
            "u" => self.unicode(param.unwrap_or(0)),
            // Characters.
            "emdash" => self.literal('—'),
            "endash" => self.literal('–'),
            "lquote" => self.literal('‘'),
            "rquote" => self.literal('’'),
            "ldblquote" => self.literal('“'),
            "rdblquote" => self.literal('”'),
            "bullet" => self.literal('•'),
            "emspace" => self.literal('\u{2003}'),
            "enspace" => self.literal('\u{2002}'),
            "qmspace" => self.literal('\u{2005}'),
            "zwj" => self.literal('\u{200d}'),
            "zwnj" => self.literal('\u{200c}'),
            "zwbo" => self.literal('\u{200b}'),
            // The document's code page and default font.
            "ansicpg" => {
                if let Some(encoding) = param.and_then(code_page) {
                    self.ansi = encoding;
                }
            }
            "mac" => self.ansi = encoding_rs::MACINTOSH,
            "deff" => self.default_font = param,
            _ => {}
        }
    }

    fn font_table_word(&mut self, name: &str, param: Option<i32>) {
        match name {
            "f" => self.defining_font = param,
            "fcharset" | "cpg" => {
                let encoding = match name {
                    "fcharset" => param.and_then(charset),
                    _ => param.and_then(code_page),
                };
                if let (Some(font), Some(encoding)) = (self.defining_font, encoding) {
                    self.font_encodings.insert(font, encoding);
                }
            }
            _ => {}
        }
    }

    /// Skip the current group, counting what it held.
    fn skip_counted(&mut self, count: impl FnOnce(&mut Dropped)) {
        count(&mut self.dropped);
        self.state.dest = Dest::Skip;
    }

    fn start_field_instruction(&mut self) {
        self.field_instruction.clear();
        self.state.dest = Dest::FieldInst;
    }

    /// A field's instruction has been read: Scrivener's comments and linked
    /// footnotes are links to `scrivcmt://`.
    fn end_field_instruction(&mut self) {
        if self.field_instruction.contains("scrivcmt://") {
            self.dropped.linked += 1;
        }
        self.field_instruction.clear();
    }

    /// `\uN`: a UTF-16 code unit, signed, followed by `\ucN` fallback
    /// characters to skip.
    fn unicode(&mut self, n: i32) {
        let unit = (if n < 0 { n + 0x10000 } else { n }) as u32 & 0xffff;
        self.skip = self.state.uc;
        let c = match unit {
            0xd800..=0xdbff => {
                self.high_surrogate = Some(unit as u16);
                return;
            }
            0xdc00..=0xdfff => match self.high_surrogate.take() {
                Some(high) => char::decode_utf16([high, unit as u16]).next().and_then(Result::ok),
                None => None,
            },
            _ => char::from_u32(unit),
        };
        self.high_surrogate = None;
        if let Some(c) = c {
            self.literal(c);
        }
    }

    /// Decode the pending `\'hh` bytes in the current font's code page.
    fn flush_bytes(&mut self) {
        if self.bytes.is_empty() {
            return;
        }
        let bytes = std::mem::take(&mut self.bytes);
        let font = self.state.font.or(self.default_font);
        let encoding = font.and_then(|f| self.font_encodings.get(&f).copied()).unwrap_or(self.ansi);
        let (text, _) = encoding.decode_without_bom_handling(&bytes);
        for c in text.chars() {
            self.literal(c);
        }
        self.bytes = bytes;
        self.bytes.clear();
    }

    /// A character of text, wherever the current destination sends it.
    fn literal(&mut self, c: char) {
        match self.state.dest {
            Dest::Text if !self.state.hidden => {}
            Dest::FieldInst => {
                if self.field_instruction.len() < MAX_FIELD_INSTRUCTION {
                    self.field_instruction.push(c);
                }
                return;
            }
            _ => return,
        }
        if std::mem::take(&mut self.drop_attachment_char) && c == '¬' {
            return;
        }
        // Control characters, the object replacement character and stray
        // byte-order marks have nothing to show.
        if c.is_control() || c == '\u{fffc}' || c == '\u{feff}' {
            return;
        }
        let style = Style { bold: self.state.bold, italic: self.state.italic };
        self.atoms.push(Atom::Char(c, style));
    }

    fn paragraph(&mut self) {
        self.drop_attachment_char = false;
        if self.state.dest == Dest::Text {
            self.atoms.push(Atom::Par);
        }
    }

    fn line(&mut self) {
        self.drop_attachment_char = false;
        if self.state.dest == Dest::Text && !self.state.hidden {
            self.atoms.push(Atom::Line);
        }
    }
}

/// The encoding of a Windows code page number, for those Scrivener's
/// writers are likely to use.
fn code_page(cp: i32) -> Option<&'static Encoding> {
    let label = match cp {
        874 | 1250..=1258 => format!("windows-{cp}"),
        932 => "shift_jis".into(),
        936 => "gbk".into(),
        949 => "euc-kr".into(),
        950 => "big5".into(),
        866 => "ibm866".into(),
        10000 => "macintosh".into(),
        20866 => "koi8-r".into(),
        21866 => "koi8-u".into(),
        28591..=28606 => format!("iso-8859-{}", cp - 28590),
        65001 => "utf-8".into(),
        _ => return None,
    };
    Encoding::for_label(label.as_bytes())
}

/// The code page a font's `\fcharsetN` implies. Western (0), default (1)
/// and symbol (2) fonts follow the document's code page.
fn charset(charset: i32) -> Option<&'static Encoding> {
    let cp = match charset {
        77 => 10000,
        128 => 932,
        129 => 949,
        134 => 936,
        136 => 950,
        161 => 1253,
        162 => 1254,
        163 => 1258,
        177 => 1255,
        178 => 1256,
        186 => 1257,
        204 => 1251,
        222 => 874,
        238 => 1250,
        _ => return None,
    };
    code_page(cp)
}
