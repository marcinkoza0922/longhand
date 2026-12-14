//! What the RTF parser does with each control word: formatting, paragraph
//! and line ends, code pages and fonts, the destinations it skips (and
//! counts), and fields' instructions.

use super::text::{charset, code_page};
use super::{Dest, Parser};
use crate::import::rtf::Dropped;

impl Parser<'_> {
    /// A control word with its parameter.
    pub(super) fn word(&mut self, name: &str, param: Option<i32>) {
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
            "uc" => self.state.uc = param.unwrap_or(1).clamp(0, 16).unsigned_abs(),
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
    pub(super) fn end_field_instruction(&mut self) {
        if self.field_instruction.contains("scrivcmt://") {
            self.dropped.linked += 1;
        }
        self.field_instruction.clear();
    }
}
