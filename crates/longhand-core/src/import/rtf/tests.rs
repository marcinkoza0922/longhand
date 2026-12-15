//! Tests for the RTF to Markdown converter.
use super::*;

fn md(rtf: &str) -> String {
    to_markdown(rtf.as_bytes()).markdown
}

/// A document as Scrivener 3 for Mac writes it: Cocoa's RTF, paragraphs
/// ended by a backslash before the newline, cp1252 bytes for Western
/// characters and `\uc0\uN` for the rest. (Cocoa leaves a space at the end
/// of some lines; `concat!` keeps it.)
const COCOA: &str = concat!(
    r"{\rtf1\ansi\ansicpg1252\cocoartf2639
\cocoatextscaling0\cocoaplatform0{\fonttbl\f0\froman\fcharset0 TimesNewRomanPSMT;\f1\froman\fcharset0 TimesNewRomanPS-ItalicMT;
\f2\froman\fcharset0 TimesNewRomanPS-BoldMT;}
{\colortbl;\red255\green255\blue255;}
{\*\expandedcolortbl;;}
\pard\tx720\tx1440\tx2160\pardeftab720\fi720\sl480\slmult1\partightenfactor0

\f0\fs24 \cf0 The ship came in on the evening tide, and ",
    r"
\f1\i nobody
\f0\i0  was waiting.\
\'93Mara,\'94 he said \'97 too late. Caf\'e9 au lait\'85\
\
\pard\tx720\pardeftab720\qc\partightenfactor0
\cf0 #\
\pard\tx720\tx1440\pardeftab720\fi720\sl480\slmult1\partightenfactor0
\cf0 She read the ",
    r"
\f2\b ledger
\f0\b0  twice \uc0\u8212  and smiled \uc0\u55357 \u56832 .}"
);

#[test]
fn reads_cocoa_rtf() {
    assert_eq!(
        md(COCOA),
        "The ship came in on the evening tide, and *nobody* was waiting.\n\n\
         “Mara,” he said — too late. Café au lait…\n\n\
         ***\n\n\
         She read the **ledger** twice — and smiled 😀.\n"
    );
}

/// A document as Scrivener for Windows writes it: `\par`, `\uc1` with a
/// fallback character after each `\uN`, formatting in groups.
const WINDOWS: &str = r"{\rtf1\ansi\ansicpg1252\uc1\deff0
{\fonttbl{\f0\fmodern\fcharset0\fprq2 Sitka Text;}{\f1\fmodern\fcharset0\fprq2 ArialMT;}}
{\colortbl;\red0\green0\blue0;\red255\green255\blue255;}
{\stylesheet{\s0 Normal;}}
{\info{\title Draft}{\author Somebody}}
\paperw12240\paperh15840\margl1800\margr1800\margt1440\margb1440\f0\fs24\cf0
\pard\plain \tx0\tx360\fi360\ltrch\loch {\f0\fs24\b0\i0 It was \u8220\'93cold\u8221\'94, she wrote, }{\f0\fs24\b0\i1 very}{\f0\fs24\b0\i0  cold.}
\par\plain {\f0\fs24\b1\i0 Bold }{\f0\fs24\b1\i1 and both}{\f0\fs24\b0\i0 .}
\par\pard\plain \ltrch\loch
\par\plain {\f0\fs24 A smile: \u-10179\'3f\u-8704\'3f, and \u233\'e9t\u233\'e9.}}";

#[test]
fn reads_windows_rtf() {
    assert_eq!(
        md(WINDOWS),
        "It was “cold”, she wrote, *very* cold.\n\n**Bold *and both***.\n\nA smile: 😀, and été.\n"
    );
}

#[test]
fn emphasis_markers_sit_tight_around_words() {
    assert_eq!(md(r"{\rtf1 a{\i  word }b}"), "a *word* b\n");
    assert_eq!(md(r"{\rtf1 {\b\i both} and {\b\i0 bold}}"), "***both*** and **bold**\n");
    assert_eq!(md(r"{\rtf1 {\i one {\b two} three}}"), "*one **two** three*\n");
    // Formatting runs on, across a space, without closing and reopening.
    assert_eq!(md(r"{\rtf1 \i one\i0 {\i  two}}"), "*one two*\n");
    // Emphasis only on spaces disappears.
    assert_eq!(md(r"{\rtf1 a{\i   }b}"), "a  b\n");
    // \plain ends everything; \b0 and \i0 end one each.
    assert_eq!(md(r"{\rtf1 \b\i x\plain  y \b z\b0  w}"), "***x*** y **z** w\n");
}

#[test]
fn underline_is_plain_text() {
    assert_eq!(md(r"{\rtf1 an {\ul underlined\ulnone} word}"), "an underlined word\n");
}

#[test]
fn escapes_markdown_where_it_would_change_the_meaning() {
    assert_eq!(
        md(r"{\rtf1 2*3*4 and snake_case and _under_ and back\\slash and `code`}"),
        "2\\*3\\*4 and snake_case and \\_under\\_ and back\\\\slash and \\`code\\`\n"
    );
    assert_eq!(
        md(r"{\rtf1 # Not a heading\par > not a quote\par 1. not a list\par - nor this\par + nor this}"),
        "\\# Not a heading\n\n\\> not a quote\n\n1\\. not a list\n\n\\- nor this\n\n\\+ nor this\n"
    );
    assert_eq!(md(r"{\rtf1 <div> and AT&T and &amp; and 3 < 4}"), "\\<div> and AT&T and \\&amp; and 3 < 4\n");
    assert_eq!(
        md(r"{\rtf1 [sic] stays, [a link](x) and [^1] don't}"),
        "\\[sic] stays, \\[a link](x) and \\[^1] don't\n"
    );
    assert_eq!(md(r"{\rtf1 [sic] and [this] are plain}"), "[sic] and [this] are plain\n");
    assert_eq!(
        md(r"{\rtf1 ~~~ fence\par ::: div\par 1984. A year.\par 1984 was a year}"),
        "\\~\\~\\~ fence\n\n\\::: div\n\n1984\\. A year.\n\n1984 was a year\n"
    );
    // Typographic characters stay as they are.
    assert_eq!(
        md(r"{\rtf1 \ldblquote Yes,\rdblquote\~he said\emdash \lquote twice\rquote .}"),
        "“Yes,”\u{a0}he said—‘twice’.\n"
    );
}

#[test]
fn scene_break_lines_stay_scene_breaks() {
    for line in ["#", "* * *", "***", "---", "~~~", "⁂", "# # #"] {
        let rtf = format!("{{\\rtf1 One\\par {}\\par Two}}", line.replace('⁂', "\\uc0\\u8258 "));
        assert_eq!(md(&rtf), "One\n\n***\n\nTwo\n", "{line}");
    }
    // Not a scene break: escaped instead.
    assert_eq!(md(r"{\rtf1 -}"), "\\-\n");
    assert_eq!(md(r"{\rtf1 ## Two}"), "\\## Two\n");
}

#[test]
fn line_breaks_and_empty_paragraphs() {
    assert_eq!(
        md(r"{\rtf1 Roses are red,\line violets\line\line are blue.}"),
        "Roses are red,\\\nviolets\n\nare blue.\n"
    );
    assert_eq!(md("{\\rtf1 \\par\\par  A\\par\\par\\page\\par B \\par \\par}"), "A\n\nB\n");
    assert_eq!(md(r"{\rtf1 trailing\line}"), "trailing\n");
    assert_eq!(md(r"{\rtf1 \tab Indented\tab text}"), "Indented text\n");
    assert_eq!(md(r"{\rtf1 \par \par}"), "");
    assert_eq!(md(r"{\rtf1 }"), "");
}

#[test]
fn skips_destinations() {
    let rtf = r"{\rtf1\ansi{\fonttbl\f0\fnil Helvetica;}{\colortbl;\red255\green0\blue0;}
{\*\expandedcolortbl;;}{\stylesheet{\s1 Heading;}}{\info{\title T}}{\*\generator Riched20;}
{\header Running head}{\footerl Page}{\listtable{\list x}}{\*\listoverridetable x}
{\listtext 1.\tab}Kept{\*\unknown dropped {\nested also}} text.{\*\bkmkstart b}}";
    assert_eq!(md(rtf), "Kept text.\n");
}

#[test]
fn fields_keep_their_result() {
    let rtf = r#"{\rtf1 See {\field{\*\fldinst{HYPERLINK "https://example.com"}}{\fldrslt the site}} now.}"#;
    let converted = to_markdown(rtf.as_bytes());
    assert_eq!(converted.markdown, "See the site now.\n");
    assert!(converted.warnings.is_empty());
}

#[test]
fn scrivener_comments_keep_their_words_and_are_counted() {
    let rtf = r#"{\rtf1 PDF{\field{\*\fldinst{HYPERLINK "scrivcmt://48CDE662-2F4E-4894-BFFF-6BB412A3D4DA"}}{\fldrslt  and DOCX}} too.}"#;
    let conversion = convert(rtf.as_bytes());
    assert_eq!(conversion.markdown, "PDF and DOCX too.\n");
    assert_eq!(conversion.dropped.linked, 1);
    assert_eq!(to_markdown(rtf.as_bytes()).warnings, ["1 comment dropped"]);
}

#[test]
fn footnotes_and_word_comments_are_dropped_and_counted() {
    let rtf = r"{\rtf1 Text{\super\chftn}{\footnote\pard\plain{\super\chftn} The note.} and more{\*\atnid MK}{\*\atnauthor M}\chatn{\*\annotation\pard A comment.}.
{\footnote Another.}}";
    let converted = to_markdown(rtf.as_bytes());
    assert_eq!(converted.markdown, "Text and more.\n");
    assert_eq!(converted.warnings, ["2 footnotes dropped", "1 comment dropped"]);
}

#[test]
fn pictures_are_dropped_and_counted() {
    let rtf = "{\\rtf1 Before{\\pict\\pngblip\\picw10 89504e47}{\\*\\shppict{\\pict\\pngblip 00}}{\\nonshppict{\\pict 00}} \
               after.\\\n{{\\NeXTGraphic Pasted Graphic.tiff \\width2560 \\height1440 \\appleattachmentpadding0 \\appleembedtype0 \\appleaqc\n}\\'ac}\\\nEnd.}";
    let converted = to_markdown(rtf.as_bytes());
    assert_eq!(converted.markdown, "Before after.\n\nEnd.\n");
    assert_eq!(converted.warnings, ["3 pictures dropped"]);
    // A `¬` that isn't an attachment's stays.
    assert_eq!(md(r"{\rtf1 \'ac x}"), "¬ x\n");
}

#[test]
fn scrivener_inline_notes_are_dropped_and_counted() {
    // As Scrivener 2 for Mac writes them: the markers are text, escaped,
    // in other fonts than the note.
    let rtf = r"{\rtf1\ansi\ansicpg1252\cocoartf1038
{\fonttbl\f0\fswiss\fcharset0 Optima-Regular;\f1\fswiss\fcharset0 Helvetica;}
\pard\f0\fs26 \cf0 chicken breasts
\f1\fs24 \{\\Scrv_annot \\color=\{\\R=1.000000\\G=0.000000\\B=0.000000\} \\text=
\f0\fs26  really, no reason you couldn\'92t keep the skin
\f1\fs24 \\end_Scrv_annot\}
\f0\fs26 , boneless.\{\\Scrv_fn=A footnote, {\i italic} in part\\end_Scrv_fn\}\
herbs\
}";
    let conversion = convert(rtf.as_bytes());
    assert_eq!(conversion.markdown, "chicken breasts, boneless.\n\nherbs\n");
    assert_eq!((conversion.dropped.annotations, conversion.dropped.footnotes), (1, 1));
    assert_eq!(to_markdown(rtf.as_bytes()).warnings, ["1 footnote dropped", "1 inline annotation dropped"]);
}

#[test]
fn split_notes_count_once() {
    // A footnote split where its formatting changes, then over two
    // paragraphs as Scrivener for Windows writes it.
    let rtf = r"{\rtf1 Word\{\\Scrv_fn=plain \\end_Scrv_fn\}\{\\Scrv_fn={\i italic}\\end_Scrv_fn\} and
\{\\Scrv_annot \\color=\{\\R=1\\G=0\\B=0\} \\text=one\\end_Scrv_annot\}\par\{\\Scrv_annot \\color=\{\\R=1\\G=0\\B=0\} \\text=two\\end_Scrv_annot\}\par after. Two\{\\Scrv_fn=a\\end_Scrv_fn\} \{\\Scrv_fn=b\\end_Scrv_fn\}.}";
    let conversion = convert(rtf.as_bytes());
    assert_eq!(conversion.markdown, "Word and\n\nafter. Two .\n");
    // One footnote, one annotation (two paragraphs), then two footnotes a
    // space apart.
    assert_eq!((conversion.dropped.footnotes, conversion.dropped.annotations), (3, 1));
}

#[test]
fn notes_typed_one_after_another_are_both_cut() {
    // The second note's opener comes before the first one's closer.
    let rtf = r"{\rtf1 A\{\\Scrv_annot \\color=\{\\R=0\\G=0\\B=1\} \\text=first\{\\Scrv_fn=\\end_Scrv_annot\}second\\end_Scrv_fn\} B}";
    let conversion = convert(rtf.as_bytes());
    assert_eq!(conversion.markdown, "A B\n");
    assert_eq!((conversion.dropped.footnotes, conversion.dropped.annotations), (1, 1));
}

#[test]
fn unpaired_note_markers_stay_as_text() {
    let conversion = convert(br"{\rtf1 A \\end_Scrv_fn\} B \{\\Scrv_fn=never closed}");
    assert_eq!(conversion.markdown, "A \\\\end_Scrv_fn} B {\\\\Scrv_fn=never closed\n");
    assert_eq!(conversion.dropped, Dropped::default());
}

#[test]
fn preserve_formatting_keeps_its_text() {
    assert_eq!(md(r"{\rtf1 Before \{\\Scrv_ps=kept as is\\end_Scrv_ps\} after}"), "Before kept as is after\n");
}

#[test]
fn style_markers_are_removed() {
    let rtf = r"{\rtf1\ansi\ansicpg1252\cocoartf2820
\pard\f0\fs24 \cf0 <$Scr_Ps::0>
\f1 The template is designed.\
\f0 \cf0 <!$Scr_Ps::0>
\f2 \
<$Scr_H::1>A heading<!$Scr_H::1> and <$Scr_Cs::4>{\i code}<!$Scr_Cs::4><$ScrKeepWithNext>\
<$PROJECTTITLE> and <$Scr_Ps::x> stay.}";
    assert_eq!(
        md(rtf),
        "The template is designed.\n\nA heading and *code*\n\n<$PROJECTTITLE> and <$Scr_Ps::x> stay.\n"
    );
}

#[test]
fn hidden_text_is_dropped() {
    assert_eq!(md(r"{\rtf1 seen{\v hidden} seen\v  hidden\v0  too}"), "seen seen too\n");
}

#[test]
fn binary_data_is_skipped() {
    let mut rtf = b"{\\rtf1 A{\\pict\\bin6 ".to_vec();
    rtf.extend_from_slice(b"}{\\}\xff}");
    rtf.extend_from_slice(b"} B {\\bin4 xy}z}C}");
    // `\bin` in text skips its bytes too.
    assert_eq!(to_markdown(&rtf).markdown, "A B C\n");
}

#[test]
fn unicode_fallbacks_are_skipped() {
    assert_eq!(md(r"{\rtf1\uc2 \u8212--x}"), "—x\n");
    assert_eq!(md(r"{\rtf1 \u8212\'97x}"), "—x\n");
    assert_eq!(md(r"{\rtf1\uc0 \u8212 x}"), "—x\n");
    // The fallback stops at the end of a group.
    assert_eq!(md(r"{\rtf1 {\uc3\u8212}x}"), "—x\n");
    // \uc is per group.
    assert_eq!(md(r"{\rtf1 {\uc0 \u8212}\u8211?x}"), "—–x\n");
    // A lone surrogate is dropped.
    assert_eq!(md(r"{\rtf1\uc0 a\u-10179 b}"), "ab\n");
}

#[test]
fn control_symbols() {
    assert_eq!(
        md(r"{\rtf1 non\~breaking, op\-tional, non\_breaking, \{braces\} \bullet  dot}"),
        "non\u{a0}breaking, optional, non-breaking, {braces} • dot\n"
    );
}

#[test]
fn code_pages() {
    // Bytes 0x80–0x9F are Windows-1252's quotes and dashes, never C1
    // controls; undefined ones are dropped.
    assert_eq!(md(r"{\rtf1\ansi \'91a\'92 \'93b\'94 \'96 \'97 \'85\'81}"), "‘a’ “b” – — …\n");
    assert_eq!(md(r"{\rtf1\ansi\ansicpg1251 \'cf\'f0\'e8\'e2\'e5\'f2}"), "Привет\n");
    assert_eq!(md(r"{\rtf1\ansi\ansicpg1250 \'9a\'e8}"), "šč\n");
    // A double-byte code page decodes byte pairs.
    assert_eq!(md(r"{\rtf1\ansi\ansicpg932 \'82\'a0\'82\'a2}"), "あい\n");
    assert_eq!(md(r"{\rtf1\mac caf\'8e}"), "café\n");
    // Raw 8-bit bytes are read in the code page too.
    assert_eq!(to_markdown(b"{\\rtf1\\ansi caf\xe9}").markdown, "café\n");
}

#[test]
fn font_charsets_choose_the_code_page() {
    let rtf = r"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0\froman\fcharset0 Times;}{\f1\froman\fcharset204 Times CYR;}{\f2\fcharset161 Greek;}}
\f0 caf\'e9 {\f1 \'cf\'f0\'e8} \f2 \'e1\'e2 \plain \'e9}";
    assert_eq!(md(rtf), "café При αβ é\n");
}

#[test]
fn plain_text_is_read_as_paragraphs() {
    let converted = to_markdown("First line\r\n\r\nSecond *line*\n# third".as_bytes());
    assert_eq!(converted.markdown, "First line\n\nSecond \\*line\\*\n\n\\# third\n");
    assert_eq!(plain_to_markdown("  "), "");
}

#[test]
fn text_after_the_document_is_ignored() {
    assert_eq!(md(r"{\rtf1 Inside}Outside{\i more}"), "Inside\n");
    assert_eq!(md(r"junk before {\rtf1 Inside}"), "junk before {\\\\rtf1 Inside}\n");
}

#[test]
fn decode_text_handles_bom_line_ends_and_cp1252() {
    assert_eq!(decode_text(b"\xEF\xBB\xBFA\r\nB\rC"), "A\nB\nC");
    assert_eq!(decode_text(b"\x93quoted\x94"), "“quoted”");
}

#[test]
fn malformed_input_never_panics() {
    for input in [
        "{\\rtf1",
        "{\\rtf1 \\",
        "{\\rtf1 \\'",
        "{\\rtf1 \\'4",
        "{\\rtf1 \\'zz",
        "{\\rtf1 \\u",
        "{\\rtf1 \\u-",
        "{\\rtf1 \\u99999999999999999999 x}",
        "{\\rtf1 \\bin99999999999",
        "{\\rtf1 \\bin-5 a}",
        "{\\rtf1 }}}}} a",
        "{\\rtf1 {{{{{{ a",
        "{\\rtf1 \\*",
        "{\\rtf1 {\\*",
        "{\\rtf1 {\\field{\\*\\fldinst",
        "{\\rtf1 \\uc999 \\u8212 abc}",
        "{\\rtf1 \\ansicpg99999 \\'e9}",
        "{\\rtf1 \\f99999999999 \\'e9}",
        "{\\rtf1 \\{\\\\Scrv_annot \\\\text=",
        "{\\rtf1 <$Scr",
        "{\\rtf1 <!$Scr_Ps::",
        "",
    ] {
        let _ = to_markdown(input.as_bytes());
    }
}

/// A tiny deterministic generator, so the fuzzing below needs no crate.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[test]
fn truncated_and_sliced_documents_never_panic() {
    let mut documents = vec![COCOA.as_bytes().to_vec(), WINDOWS.as_bytes().to_vec()];
    documents.push(
        br"{\rtf1 A\{\\Scrv_annot \\color=\{\\R=0\} \\text=x\\end_Scrv_annot\}<$Scr_Ps::0>{\field{\*\fldinst{HYPERLINK scrivcmt://1}}{\fldrslt y}}\u-10179\'3f}"
            .to_vec(),
    );
    let mut rng = Lcg(42);
    for doc in &documents {
        for end in 0..=doc.len() {
            let _ = to_markdown(&doc[..end]);
            let _ = to_markdown(&doc[end..]);
        }
        for _ in 0..500 {
            let a = rng.below(doc.len());
            let b = a + rng.below(doc.len() - a + 1);
            let mut slice = b"{\\rtf1 ".to_vec();
            slice.extend_from_slice(&doc[a..b]);
            let _ = to_markdown(&slice);
        }
    }
}

#[test]
fn random_bytes_never_panic() {
    let alphabet = b"{}\\'*;-0123456789abcdefuvbiparlinetxXScrv_=<>$!:#\xe9\x93 \n";
    let mut rng = Lcg(7);
    for _ in 0..2000 {
        let len = rng.below(200);
        let mut input = b"{\\rtf1 ".to_vec();
        input.extend((0..len).map(|_| alphabet[rng.below(alphabet.len())]));
        let _ = to_markdown(&input);
    }
}

#[test]
fn runs_in_linear_time_on_pathological_input() {
    // Each of these would be quadratic in a naive reader.
    let n = 100_000;
    let inputs = [
        format!("{{\\rtf1 {}", "{".repeat(n)),
        format!("{{\\rtf1 {}", "\\{\\\\Scrv_annot ".repeat(n / 10)),
        format!("{{\\rtf1 {}", "\\\\end_Scrv_fn\\}".repeat(n / 10)),
        format!("{{\\rtf1 {}", "<$Scr_Ps::".repeat(n / 10)),
        format!("{{\\rtf1 {}", "[".repeat(n) + "](x)"),
        format!("{{\\rtf1 {}", "\\i a\\i0 b".repeat(n / 10)),
        format!("{{\\rtf1 {}", "\\{\\\\Scrv_ps=x\\\\end_Scrv_ps\\}".repeat(n / 20)),
    ];
    let start = std::time::Instant::now();
    for input in &inputs {
        let _ = to_markdown(input.as_bytes());
    }
    assert!(start.elapsed().as_secs() < 20, "took {:?}", start.elapsed());
}

#[test]
fn double_byte_characters_may_end_in_an_ascii_character() {
    // テスト: the second bytes are `e`, `X` and `g`.
    assert_eq!(md(r"{\rtf1\ansi\ansicpg932 \'83e\'83X\'83g}"), "テスト\n");
    assert_eq!(md(r"{\rtf1\ansi\ansicpg932 \'83\'65\'83\'58\'83\'67 test}"), "テスト test\n");
    // ソ and ボ end in a backslash and a brace, which RTF escapes.
    assert_eq!(md(r"{\rtf1\ansi\ansicpg932 \'83\\\'83\{}"), "ソボ\n");
    // A font's code page counts, and a line end in the source is nothing.
    assert_eq!(md("{\\rtf1\\ansi{\\fonttbl{\\f1\\fcharset128 Mincho;}}\\f1 \\'83\r\ne}"), "テ\n");
    assert_eq!(md(r"{\rtf1\ansi\ansicpg950 \'a5\\}"), "功\n");
    assert_eq!(md(r"{\rtf1\ansi\ansicpg936 \'81@}"), "丂\n");
    assert_eq!(md(r"{\rtf1\ansi\ansicpg949 \'81A}"), "갂\n");
    // A whole character, then ASCII; and code pages with one byte each.
    assert_eq!(md(r"{\rtf1\ansi\ansicpg932 \'83\'65e}"), "テe\n");
    assert_eq!(md(r"{\rtf1\ansi\ansicpg932 \'b1e}"), "ｱe\n");
    assert_eq!(md(r"{\rtf1\ansi\ansicpg1252 caf\'e9e}"), "cafée\n");
}

#[test]
fn emphasis_ending_in_punctuation_stays_emphasis() {
    assert_eq!(md(r"{\rtf1 {\i wait\emdash }he said}"), "*wait*—he said\n");
    assert_eq!(md(r"{\rtf1 he said{\b \emdash wait}}"), "he said—**wait**\n");
    assert_eq!(md(r"{\rtf1 {\i 5*}x and {\i Wait!} she said}"), "*5*\\*x and *Wait!* she said\n");
}
