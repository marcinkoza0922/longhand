//! How the RTF parser turns text into atoms: `\uN` code units, bytes in the
//! document's or the font's code page, and literal characters, paragraph
//! ends and line breaks; with the Windows code pages and font character
//! sets it knows.

use encoding_rs::Encoding;

use super::{Dest, MAX_FIELD_INSTRUCTION, Parser};
use crate::import::rtf::{Atom, Style};

impl Parser<'_> {
    /// `\uN`: a UTF-16 code unit, signed, followed by `\ucN` fallback
    /// characters to skip.
    pub(super) fn unicode(&mut self, n: i32) {
        // The low 16 bits, whether the writer signed the unit or not.
        let [low, high, _, _] = n.to_le_bytes();
        let unit = u16::from_le_bytes([low, high]);
        self.skip = self.state.uc;
        let c = match unit {
            0xd800..=0xdbff => {
                self.high_surrogate = Some(unit);
                return;
            }
            0xdc00..=0xdfff => match self.high_surrogate.take() {
                Some(high) => char::decode_utf16([high, unit]).next().and_then(Result::ok),
                None => None,
            },
            _ => char::from_u32(u32::from(unit)),
        };
        self.high_surrogate = None;
        if let Some(c) = c {
            self.literal(c);
        }
    }

    /// The code page of the current font, or else the document's.
    fn encoding(&self) -> &'static Encoding {
        let font = self.state.font.or(self.default_font);
        font.and_then(|f| self.font_encodings.get(&f).copied()).unwrap_or(self.ansi)
    }

    /// Take `b`, an ASCII character of the source, as the second byte of a
    /// double-byte character if the pending bytes end halfway through one:
    /// テ in Shift JIS is 0x83 0x65, and may be written `\'83e`.
    pub(super) fn trail_byte(&mut self, b: u8) -> bool {
        let halfway = !self.bytes.is_empty() && takes_trail_byte(self.encoding(), &self.bytes, b);
        // Not a fallback for a `\uN`, which is skipped instead.
        if halfway && self.skip == 0 {
            self.bytes.push(b);
            return true;
        }
        false
    }

    /// Decode the pending `\'hh` bytes in the current font's code page.
    pub(super) fn flush_bytes(&mut self) {
        if self.bytes.is_empty() {
            return;
        }
        let bytes = std::mem::take(&mut self.bytes);
        let (text, _) = self.encoding().decode_without_bom_handling(&bytes);
        for c in text.chars() {
            self.literal(c);
        }
        self.bytes = bytes;
        self.bytes.clear();
    }

    /// A character of text, wherever the current destination sends it.
    pub(super) fn literal(&mut self, c: char) {
        match self.state.dest {
            Dest::Text if !self.state.hidden => {}
            Dest::FieldInst => {
                if self.field_instruction.len() < MAX_FIELD_INSTRUCTION {
                    self.field_instruction.push(c);
                }
                return;
            }
            Dest::Text | Dest::Skip | Dest::FontTable => return,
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

    pub(super) fn paragraph(&mut self) {
        self.drop_attachment_char = false;
        if self.state.dest == Dest::Text {
            self.atoms.push(Atom::Par);
        }
    }

    pub(super) fn line(&mut self) {
        self.drop_attachment_char = false;
        if self.state.dest == Dest::Text && !self.state.hidden {
            self.atoms.push(Atom::Line);
        }
    }
}

/// Whether `bytes`, in `encoding`, end in the first byte of a double-byte
/// character that the ASCII byte `next` can complete.
fn takes_trail_byte(encoding: &'static Encoding, bytes: &[u8], next: u8) -> bool {
    let is_lead = |b: u8| {
        if encoding == encoding_rs::SHIFT_JIS {
            matches!(b, 0x81..=0x9f | 0xe0..=0xfc)
        } else {
            matches!(b, 0x81..=0xfe)
        }
    };
    let is_trail = if encoding == encoding_rs::EUC_KR {
        next.is_ascii_alphabetic()
    } else if [encoding_rs::SHIFT_JIS, encoding_rs::GBK, encoding_rs::BIG5].contains(&encoding) {
        matches!(next, 0x40..=0x7e)
    } else {
        // Single-byte code pages, and UTF-8, whose other bytes are never ASCII.
        false
    };
    // A lead byte takes the byte after it, whatever that is.
    is_trail && bytes.iter().fold(false, |halfway, &b| !halfway && is_lead(b))
}

/// The encoding of a Windows code page number, for those Scrivener's
/// writers are likely to use.
pub(super) fn code_page(cp: i32) -> Option<&'static Encoding> {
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
pub(super) fn charset(charset: i32) -> Option<&'static Encoding> {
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
