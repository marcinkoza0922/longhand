//! What the fuzzer starts from: the sample project, the import fixtures and
//! a few lines per target that use every piece of its input; and the words
//! of each format, for libFuzzer's dictionaries.

use longhand_core::export::{self, ManuscriptOptions};
use longhand_core::manuscript::Book;

use crate::SEPARATOR;

macro_rules! sample {
    ($path:literal) => {
        include_str!(concat!("../../longhand-core/sample/", $path))
    };
}

macro_rules! fixture {
    ($path:literal) => {
        include_str!(concat!("../../longhand-core/tests/fixtures/scrivener/", $path))
    };
}

type Seeds = Vec<Vec<u8>>;

const SCENE: &str = sample!("manuscript/scenes/the-letter.html");
const LONG_SCENE: &str = sample!("manuscript/scenes/untitled-scene.html");
const ENTITY: &str = sample!("codex/main-characters/mara-voss.md");
const EVENT: &str = "id = \"mara-arrives\"\ntitle = \"Mara arrives\"\ntime = { at = \"1182-01-14T18:00\" }\n";
const FACT: &str = sample!("codex/facts/tobin-owes-the-guild.toml");
const THREAD: &str = sample!("threads/smuggling-ring.toml");
const CALENDAR: &str = sample!("codex/calendars/calder.toml");
const ANNOTATIONS: &str = sample!("annotations/untitled-scene.jsonl");

/// Every construct of the dialect, small.
const DIALECT: &[&str] = &[
    "She *never* said **why**, or ***when***.\n\n* * *\n\n## Two\n\n> Dear _Mara_,\\\n> come home.\n",
    "::: centered\n[The End]{.smallcaps}\n:::\n\nA note[^1] and another[^b].\n\n[^1]: First.\n\n    More.\n[^b]: *Second*.\n",
    "“Is she here?” he asked. Mr. Hale didn’t—couldn’t—answer… `code` <b>x</b> [a](b) &amp; 1\\. no\n\n- list\n\n| a | b |\n|---|---|\n",
    "#\n\n\\# not a heading\\\nline  \nbreak\n\n---\n",
];

fn scene_prose(file: &str) -> String {
    longhand_core::scene::SceneFile::parse(std::path::Path::new("seed.html"), file, || unreachable!())
        .expect("valid sample scene").prose().to_owned()
}

fn bytes(texts: impl IntoIterator<Item = String>) -> Seeds {
    texts.into_iter().map(String::into_bytes).collect()
}

fn joined(parts: &[&str]) -> String {
    parts.join(SEPARATOR)
}

pub fn prose() -> Seeds {
    bytes(DIALECT.iter().copied().map(str::to_owned).chain([scene_prose(SCENE)]))
}

pub fn editing() -> Seeds {
    let texts = DIALECT.iter().copied().chain(["'tis -- \"so\"..."]);
    bytes(texts.enumerate().flat_map(|(i, text)| [format!("{i}0000{text}"), format!("{i}0\u{1}0\u{9}{text}")]))
}

pub fn annotations() -> Seeds {
    let edits = "0\u{1}0\u{5}10\u{3}0\u{3}30\u{2}0\u{9}00\u{1}0\u{2}5".repeat(2);
    let short = r#"{"id":"a1","kind":"comment","anchor":{"quote":"never","prefix":"She *","suffix":"* said","hint":5},"body":"?","status":"open"}
{"id":"a2","kind":"comment","reply_to":"a1","body":"!","status":"resolved"}
{"id":"a3","kind":"revision","pass":"trim","original":"x","anchor":{"quote":"","hint":3},"body":"","status":"open"}
not json"#;
    let prose = DIALECT.first().copied().unwrap_or_default();
    bytes([format!("{edits}{}", joined(&[short, prose])), format!("{edits}{}", joined(&[ANNOTATIONS, &scene_prose(LONG_SCENE)]))])
}

pub fn search() -> Seeds {
    bytes([
        format!("0000{}", joined(&["Mara", "Nell", "Mara's MARA, mara. Maraud"])),
        format!("0101{}", joined(&["harbour", "port", "HARBOUR Harbour harbour harbours"])),
        format!("0010{}", joined(&["(\\w+) (?<b>\\w+)|^x*$", "$b $1$$", "one two\nthree four\n\nİstanbul straße"])),
    ])
}

pub fn files() -> Seeds {
    let manifest = "format = 4\nid = \"6f0c8a52-6f0b-4c56-9b1c-0d9d1a3f7a11\"\ntitle = \"T\"\nauthor = \"A\"\n\n\
                    [export]\nbyline = \"B\"\ninclude = \"draft\"\n\n[goals]\nwords = 10\ndeadline = \"2027-01-01\"\n\n\
                    [[manuscript.level]]\nid = \"act\"\nname = \"Act\"\nrequired = true\nin_book = false\n\n\
                    [[manuscript.level]]\nid = \"chapter\"\nname = \"Chapter\"\n";
    let kind = "name = \"Ship\"\nplural = \"ships\"\n\n[[field]]\nkey = \"captain\"\nkind = \"reference\"\nto = \"character\"\n";
    bytes([
        format!("0{SCENE}"),
        "0[]{.para style=letter first=-14}[Mára [🪶 *nest*]{.run size=17}]{.run color=#1256AB}".into(),
        "0[half *cross]{.run font=Source+Serif+4}* [bad]{.run color=<bad>}".into(),
        "0<body><p data-format=\".para align=center\"><span data-format=\".run strike=yes\">水</span></p></body>".into(),
        format!("1{ENTITY}"),
        format!("2{EVENT}"),
        format!("3{FACT}"),
        format!("4{THREAD}"),
        format!("5{manifest}"),
        format!("6{}", sample!("manuscript/structure.toml")),
        format!("7{kind}"),
        format!("8{CALENDAR}"),
        format!("9{}", sample!("suggestions/p-7c1e.toml")),
        format!(":{}", sample!("issues/whose-letter-it-is.toml")),
        format!(";{}", sample!("stats/sessions.jsonl")),
        format!("<# Mine\n\n{}\nold\n{}\n", longhand_core::generated::BEGIN_MARKER, longhand_core::generated::END_MARKER),
        "<{\"mcpServers\": {\"other\": {}}}".to_owned(),
        format!("={}", sample!("notes/The ferryman.md")),
        "=---\ntags: [a,  b] # mine\n---\nText.\n".to_owned(),
    ])
}

pub fn structure() -> Seeds {
    let sample = sample!("manuscript/structure.toml");
    // A part in a chapter, a level there isn't, and one in itself.
    let mistaken = "[[section]]\nlevel = \"chapter\"\nid = \"a\"\ntitle = \"A\"\nscenes = [\"one\"]\n\n\
                    [[section]]\nlevel = \"part\"\nid = \"b\"\nin = \"a\"\ntitle = \"B\"\nscenes = [\"two\"]\n\n\
                    [[section]]\nlevel = \"verse\"\nid = \"c\"\nin = \"c\"\ntitle = \"C\"\nscenes = [\"three\"]\n";
    bytes([
        format!("1000000100111212031411512{sample}"),
        format!("1100050120121513141021113{sample}"),
        format!("3000051240510251300123456{sample}"),
        format!("1000000111201231041251152{mistaken}"),
    ])
}

pub fn diffs() -> Seeds {
    bytes([
        format!("0{}", joined(&[ENTITY, &ENTITY.replace("Mara", "Nell")])),
        format!("1{}", joined(&[FACT, &FACT.replace("knows", "suspects")])),
        format!("2{}", joined(&["one two three\nfour\nfive\n", "one 2 three\nfour\nsix\nfive"])),
    ])
}

pub fn story() -> Seeds {
    let small = "name = \"C\"\nhours_per_day = 10\nweekdays = [\"A\", \"B\"]\nepoch = { at = \"-5-01-01\", calendar = \"gregorian\" }\n\n\
                 [[month]]\nname = \"M\"\ndays = 3\n\n[leap]\nevery = 4\nexcept_every = 100\nbut_every = 400\nmonth = \"M\"\n";
    bytes([
        joined(&[CALENDAR, "1182-03-14T18:00", "1d 6h"]),
        joined(&[small, "4-1-4", "2w 90m 5s"]),
        joined(&["", "-44-03-15T12:30:01", "3d"]),
    ])
}

pub fn themes() -> Seeds {
    let helix = "\"ui.background\" = { bg = \"bg\" }\n\"ui.text\" = \"fg\"\ncomment = { fg = \"gray\", modifiers = [\"italic\"] }\n\
                 inherits = \"base\"\n[palette]\nbg = \"#101418\"\nfg = \"#d0d4d8\"\n";
    let parent = "\"ui.selection\" = { bg = \"#333\" }\n\"ui.cursor\" = { modifiers = [\"reversed\"] }\n[palette]\ngray = \"#888888\"\n";
    bytes([
        joined(&[helix, parent]),
        "## name: Night Sky\n## license: MIT\nbackground #101418\nforeground #d0d4d8\ncolor4 #5080f0\n".to_owned(),
        "palette = 4=#5080f0\nbackground = 101418\nforeground = #d0d4d8\ncursor-color = #fff\n".to_owned(),
        longhand_theme::LONGHAND_DARK.to_owned(),
    ])
}

pub fn rtf() -> Seeds {
    bytes([
        fixture!("Harbour.scriv/Files/Data/A0000000-0000-4000-8000-000000000003/content.rtf").to_owned(),
        fixture!("Harbour.scriv/Files/Data/A0000000-0000-4000-8000-000000000004/content.rtf").to_owned(),
        fixture!("Lighthouse.scriv/Files/Docs/4.rtf").to_owned(),
        "{\\rtf1\\ansi\\ansicpg1252\\uc1 a\\u8212?b \\'e9 {\\b bold \\i both\\b0  it}\\par {\\*\\x skip}\\\n{\\footnote f}\\line *\\~}".to_owned(),
    ])
}

pub fn docx() -> Seeds {
    let document = r#"<w:document xmlns:w="w"><w:body><w:p><w:pPr><w:pStyle w:val="H"/><w:jc w:val="center"/></w:pPr><w:r><w:t>Chapter One</w:t></w:r></w:p><w:p><w:r><w:rPr><w:i/><w:b w:val="0"/></w:rPr><w:t xml:space="preserve">She </w:t></w:r><w:r><w:t>left.</w:t><w:footnoteReference w:id="2"/><w:endnoteReference w:id="2"/><w:br w:type="page"/></w:r></w:p></w:body></w:document>"#;
    let styles = r#"<w:styles xmlns:w="w"><w:style w:type="paragraph" w:styleId="H"><w:name w:val="heading 1"/><w:basedOn w:val="N"/><w:rPr><w:b/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="N"><w:name w:val="Quote"/></w:style></w:styles>"#;
    let footnotes = r#"<w:footnotes xmlns:w="w"><w:footnote w:id="2"><w:p><w:r><w:t>Note.</w:t></w:r></w:p></w:footnote></w:footnotes>"#;
    let endnotes = r#"<w:endnotes xmlns:w="w"><w:endnote w:id="2"><w:p><w:r><w:t>Another.</w:t></w:r></w:p></w:endnote></w:endnotes>"#;
    let mut seeds = bytes([joined(&[document, styles, footnotes, endnotes])]);
    let empty = Book {
        id: uuid::Uuid::nil(),
        title: "T".into(),
        author: "A".into(),
        byline: "A".into(),
        language: "en-US".into(),
        scene_break: "#".into(),
        divisions: Vec::new(),
        chapters: Vec::new(),
        notes: Vec::new(),
        assets: std::collections::BTreeMap::new(),
        missing_assets: Vec::new(),
    };
    seeds.extend(export::docx(&empty, &ManuscriptOptions::default()).ok());
    seeds
}

pub fn manuscripts() -> Seeds {
    bytes([
        "0000---\ntitle: T\n---\n\n# One\n\nText[^1].\n\n***\n\nMore.\n\n# Two\n\n## Scene\n\n> Quote\n\n[^1]: Note.\n".to_owned(),
        format!("3111{}", joined(&["Chapter #", "Chapter Twenty-One: Home\n\nText.\n\n#\n\nCHAPTER XII\n\n::: centered\nSubtitle\n:::\n\n\\newpage\n\nMore.\n"])),
        "1100# A\n\na\n\n* * *\n\nb\n\n# B\n\nc\n".to_owned(),
    ])
}

pub fn scrivener() -> Seeds {
    let rtf = fixture!("Lighthouse.scriv/Files/Docs/4.rtf");
    bytes([
        joined(&[fixture!("Harbour.scriv/Harbour.scrivx"), rtf]),
        joined(&[fixture!("Lighthouse.scriv/Lighthouse.scrivx"), rtf]),
    ])
}

/// Prose with a title. The PDF target takes the first character as its
/// layout, which is harmless prose to the others.
pub fn titled() -> Seeds {
    let titles = ["The Tide", "#1 & <co> $x$ \\ \"q\" @a", "// *T* _u_ [x] ~ `"];
    bytes(DIALECT.iter().zip(titles.iter().cycle()).enumerate().map(|(i, (prose, title))| {
        format!("{}{}", i % 2, joined(&[&format!("\n\n{prose}"), title, "Part #1 & <co>"]))
    }))
}

pub fn mcp() -> Seeds {
    bytes([
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","clientInfo":{"name":"claude"}}}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
project_info {}
list_structure {}
read_scene {"scene":"untitled-scene"}"#,
        r#"list_entities {"type":"character"}
read_entity {"id":"mara-voss"}
search {"query":"letter"}
list_mentions {"entity":"mara-voss"}
get_timeline {}
get_knowledge {"fact":"tobin-owes-the-guild"}"#,
        r#"begin_task {"title":"Tidy"}
upsert_entity {"type":"character","name":"Nell","fields":{"aliases":["N"],"role":"cook"},"prose":"Tall."}
add_annotation {"scene":"untitled-scene","kind":"comment","paragraph":1,"body":"Nice."}
upsert_event {"title":"Nell arrives","time":{"at":"1182-03-14"},"participants":["mara-voss"]}
end_task {"summary":"Done"}"#,
        r#"upsert_fact {"statement":"Nell lies","states":[{"who":"mara-voss","changes":[{"state":"knows","at_scene":"the-letter"}]}]}
upsert_thread {"title":"Nell's lie","kind":"subplot","events":["mara-arrives"]}
upsert_entity_type {"name":"Ship","plural":"ships","fields":[{"key":"captain","kind":"text"}]}
get_threads {}
list_stale {}
list_proposals {}"#,
        r#"add_finding {"kind":"loose-end","summary":"The bell.","passages":[{"scene":"untitled-scene","quote":"a bell was ringing","note":"Why?"}],"records":["event:mara-arrives"]}
update_finding {"id":"the-bell","summary":"Which bell?","add_passages":[{"scene":"the-letter","quote":"It was short"}],"remove_passages":[1]}
list_findings {"status":"all"}
{"jsonrpc":"2.0","id":3,"method":"prompts/list"}
{"jsonrpc":"2.0","id":4,"method":"prompts/get","params":{"name":"find_problems","arguments":{"scope":"chapter-1","kinds":"plot-hole"}}}
update_finding {"id":"the-bell","withdraw":true}"#,
    ]
    .map(str::to_owned))
}

// ---- Words ----------------------------------------------------------------------

pub const MARKDOWN: &[&str] = &[
    "\n\n", "\n", "*", "**", "***", "* * *", "_", "__", "`", "```\n", "~~~\n", "# ", "## ", "> ", ">", "- ", "1. ", "\\\n",
    "  \n", "---\n", "===\n", "[^1]", "[^1]: ", "[^", "]: ", "    ", "::: centered\n", ":::\n", "::: x\n", "[", "]{.smallcaps}",
    "]{.x}", "](", "<b>", "</b>", "<!--", "-->", "&amp;", "&#", "|", "|---|\n", "~", "^", "$", "\u{a0}", "“", "”", "‘", "’", "—", "…",
    "é", "\u{301}", "\u{200b}", "\u{feff}", "\r\n", "\t", "\u{c}", "Chapter ", "\\newpage\n", "* [ ] ", "\n=====\n",
];

pub const JSON: &[&str] = &[
    "\"id\":", "\"kind\":", "\"comment\"", "\"suggestion\"", "\"revision\"", "\"link\"", "\"no-link\"", "\"anchor\":", "\"quote\":",
    "\"prefix\":", "\"suffix\":", "\"hint\":", "\"body\":", "\"replacement\":", "\"target\":", "\"reply_to\":", "\"pass\":",
    "\"original\":", "\"status\":", "\"open\"", "{", "}", "null", "\\u00e9", "\\n", "\n=====\n", "é", "…",
];

pub const REGEX: &[&str] = &[
    "(?i)", "(?s)", "(?m)", "(?x)", "\\b", "\\B", "\\w+", "\\W*", "\\pL", "[^a]", ".*?", "^", "$", "\\A", "\\z", "|", "(?<a>", ")", "$a",
    "${a}", "$1", "$$", "{2,}", "\\n", "\n=====\n", "İ", "ß", "ſ", "K", "é", "\u{301}", "’s", "'s",
];

pub const FILES: &[&str] = &[
    "---\n", "...\n", "id: ", "title: ", "time: ", "at: ", "threads: ", "aliases: ", "type: ", "name: ", "|\n  ", ">-\n  ", "- ", "{ }",
    "[]", "null", "~", "true", "!!str ", "&a ", "*a", "<<: ", "# ", "'", "\"", "\\n", "\\u0085", "\u{2028}", "\u{85}", "\r\n", "\t", " = ",
    "[[state]]\n", "changes = ", "[time]\n", "after = { event = \"a\" }", "\"\"\"", "'''", "[[month]]\n", "days = ", "[leap]\n",
    "every = ", "4294967295", "9223372036854775807", "-1", "1e400", "nan", "1979-05-27", "0x", "\n=====\n", "T23:59:59", "color0 #", "#fff",
    "palette = ", "[palette]\n", "[colors]\n", "inherits = ", "modifiers = ", "\"ui.text\"",
];

pub const RTF: &[&str] = &[
    "{\\rtf1", "\\ansicpg1252", "\\ansicpg932", "\\uc0", "\\uc2", "\\u-10179?", "\\u8212?", "\\'e9", "\\'", "\\b ", "\\b0", "\\i ", "\\i0", "\\plain",
    "\\par", "\\line", "\\tab", "\\page", "\\\n", "{\\*\\", "\\bin10 ", "\\pict", "{\\footnote", "{\\field{\\*\\fldinst", "{\\fldrslt", "\\fonttbl",
    "\\f0", "\\fcharset128", "{\\Scrv_fn=", "\\end_Scrv_fn}", "{\\Scrv_annot \\color={\\R=1} \\text=", "\\end_Scrv_annot}", "\\{", "\\}",
    "<$Scr_Ps::0>", "<!$Scr_Ps::0>", "scrivcmt://", "\\~", "\\_", "\\-", "99999999999",
];

pub const DOCX: &[&str] = &[
    "<w:p>", "</w:p>", "<w:r>", "</w:r>", "<w:t>", "</w:t>", "<w:pPr>", "<w:rPr>", "<w:i/>", "<w:b/>", "<w:br w:type=\"page\"/>", "<w:br/>", "<w:tab/>",
    "<w:del>", "<w:ins>", "<w:sectPr>", "<w:jc w:val=\"center\"/>", "<w:footnoteReference w:id=\"2\"/>", "<w:endnoteReference w:id=\"2\"/>", "<w:basedOn w:val=\"H\"/>", "<![CDATA[", "]]>",
    "<!--", "-->", "&amp;", "&#x0;", "&#x1F600;", "xml:space=\"preserve\"", "\n=====\n", "<BinderItem UUID=\"", "\" Type=\"Folder\">", "<Children>",
    "</Children>", "<Title>", "</Title>", "</BinderItem>", "<MetaData>", "<FileExtension>", "../", "<LabelID>", "<StatusID>", "ID=\"4\"",
];

pub const MCP: &[&str] = &[
    "project_info", "list_structure", "read_scene", "list_entity_types", "list_entities", "read_entity", "search", "list_mentions",
    "list_annotations", "get_timeline", "get_knowledge", "get_threads", "list_stale", "upsert_event", "upsert_fact", "upsert_thread",
    "upsert_entity", "upsert_entity_type", "add_annotation", "resolve_annotation", "list_proposals", "begin_task", "end_task",
    "list_findings", "add_finding", "update_finding", "\"passages\":", "\"summary\":", "\"plot-hole\"", "\"the-red-ink\"",
    "\"id\":", "\"scene\":", "\"paragraph\":", "\"quote\":", "\"fields\":", "\"time\":", "\"at\":", "\"after\":", "\"offset\":", "\"calendar\":",
    "\"states\":", "\"changes\":", "\"who\":", "\"aliases\":", "\"prose\":", "null", "[]", "{}", "-1", "1e99", "\"../x\"", "\"mara-voss\"",
    "\"the-letter\"", "\"\\u0000\"", "\"\\n---\\n\"", "\"1182-03-14\"", "\n",
];
