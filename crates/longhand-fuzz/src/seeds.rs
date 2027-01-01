//! What the fuzzer starts from: the sample project, the import fixtures and
//! a few lines per target that use every piece of its input; and the words
//! of each format, for libFuzzer's dictionaries.

use longhand_core::export::{self, ManuscriptOptions};
use longhand_core::manifest::{FORMAT_VERSION, Manifest};
use longhand_core::manuscript::Book;

use crate::SEPARATOR;

mod words;
pub use words::*;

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
const SCENE_HTML: &str = r#"<html><head><template id="longhand">id: one
title: Night
visible_break: true
status: draft
</template></head><body data-final-newline="true">
<p style="text-align:center;">Mára <span style="font-weight:bold;">left.</span></p>
<hr data-break="- - -"/>
<p>A <img src="../../media/seal.svg" alt="seal" data-height="1.2em"/>.</p>
<figure class="plate"><img src="../../media/map.png" alt="Map"/></figure>
<table><tbody><tr><td>A</td><td><em>B</em></td></tr></tbody></table>
<div class="grid columns-2"><div class="cell">X</div><div class="cell">Y</div></div>
</body></html>"#;
const BINDER: &str = r#"[[section]]
level = "folder"
role = "manuscript"
id = "harbour"
title = "Harbour"
[[section]]
level = "folder"
hint = "chapter"
id = "ch1"
in = "harbour"
title = "Night"
[[section]]
level = "document"
hint = "section"
id = "item"
in = "ch1"
title = "Arrival"
scenes = ["one"]
opening = "continue"
[[section]]
level = "document"
hint = "plate"
id = "map"
in = "harbour"
title = "Map"
excluded = true
opening = "reveal_after_page_turn"
show_in_contents = false
scenes = ["two"]
"#;
const SPREAD: &str = "::: spread {placement=break}\n![Coast](media/west.png){fit=cover}\n\n::: right\n### Map\n\nPort Calder\n:::\n:::";
const DRAFT: &str = "[]{.para align=justify first=-4 left=8 line=1.5}> [Mára]{.run bold=no color=#1256AB size=12 underline=yes}";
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
    DRAFT,
    SPREAD,
    "One\n\n- - -\n\nTwo ![seal](media/seal.svg){height=1.2em}\n\n![Map](media/map.png){.plate fit=cover}",
];

fn scene_prose(file: &str) -> String {
    longhand_core::scene::DocumentFile::parse(std::path::Path::new("seed.html"), file, || unreachable!())
        .expect("valid sample scene").prose().to_owned()
}

#[test]
fn scene_and_binder_seeds_reach_their_readers() {
    let text = scene_prose(SCENE_HTML);
    assert!(text.contains("⟪table:2⟫") && text.contains("![Map]") && text.contains("- - -"), "{text}");
    let binder: longhand_core::structure::Structure = toml::from_str(BINDER).unwrap();
    binder.validate().unwrap();
    assert_eq!(binder.documents().count(), 2);
    let diff = longhand_core::diff::scene(SCENE_HTML, &SCENE_HTML.replace("Night", "Day").replace("left.", "stayed."));
    assert!(!diff.fields.is_empty() && !diff.hunks.is_empty());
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
    // Command byte then two big-endian byte positions. Include both sides
    // of a hidden delimiter and both states of an explicit scene break.
    bytes([
        "0\0\0\0\x04She *never* said **why**.",
        "1\0\x05\0\x09***Both*** and [Small]{.smallcaps}",
        "2\0\x04\0\x04Mára came.",
        "3\0\x01\0\x0a> One\n\n> Two",
        "4\0\x07\0\x07'tis -- \"so\"...",
        "5\0\x03\0\x03*never*",
        "5\0\x0e\0\x0e⟪table:2⟫A⟫⟪B⟪/⟫",
        "6\0\x05\0\x06*test*é",
        "7\0\0\0\x01*e\u{301}*",
        "8\0\x03\0\x0b[rose]{.run bold=yes} *buds*",
        "9\0\x06\0\x06One\n\n***\n\nTwo",
        "9\0\x06\0\x06One\n\n- - -\n\nTwo",
        ":\0\x02\0\x07**never**",
    ].map(str::to_owned))
}

pub fn motions() -> Seeds {
    // Hidden flag, count and a two-byte position, then the complete text.
    bytes(DIALECT.iter().flat_map(|text| [format!("01\0\0{text}"), format!("13\0\x08{text}")]))
}

pub fn annotations() -> Seeds {
    let edits = "0\u{1}0\u{5}10\u{3}0\u{3}30\u{2}0\u{9}00\u{1}0\u{2}5".repeat(2);
    let short = r#"{"id":"a1","kind":"comment","anchor":{"quote":"never","prefix":"She *","suffix":"* said","hint":5},"body":"?","status":"open"}
{"id":"a2","kind":"comment","reply_to":"a1","body":"!","status":"resolved"}
{"id":"a3","kind":"suggestion","expected":{"quote":"never"},"anchor":{"quote":"never","hint":5},"replacement":"always"}
{"id":"a4","kind":"todo","anchor":{"quote":"She","hint":0}}
{"id":"a5","kind":"provisional","anchor":{"quote":"said","hint":12}}
{"id":"a6","kind":"next-time","anchor":{"quote":"","hint":3}}
{"id":"a7","kind":"reader-highlight","author":"human","anchor":{"quote":"why","hint":19}}
{"id":"a8","kind":"scene-version","body":"First","original":"An early draft."}
{"id":"a9","kind":"cut","anchor":{"quote":"","hint":3},"original":"x","replacement":"","body":"x"}
{"id":"b1","kind":"link","target":"mara-voss","anchor":{"quote":"She","hint":0}}
{"id":"b2","kind":"unknown","extra":"keep"}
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

fn current_manifest() -> String {
    let mut project = Manifest::new("Harbour");
    project.id = uuid::Uuid::from_u128(0x6f0c8a52_6f0b_4c56_9b1c_0d9d1a3f7a11);
    project.format = FORMAT_VERSION;
    project.author = "M. Voss".into();
    project.export.cover = Some("media/sealed-letter.webp".into());
    project.export.scene_break = Some("* * *".into());
    project.goals.daily = Some(500);
    project.styles = longhand_core::draft::default_styles();
    project.styles.retain(|id, _| matches!(id.as_str(), "epigraph" | "thought"));
    let book = longhand_core::Slug::new("harbour").expect("a valid manuscript ID");
    let settings = project.manuscript.books.entry(book).or_default();
    settings.byline = Some("Mára Voss".into());
    settings.goals.words = Some(80_000);
    settings.cover = Some(String::new());
    toml::to_string(&project).expect("a current manifest serializes")
}

#[test]
fn current_manifest_is_deterministic_and_readable() {
    let seed = current_manifest();
    assert_eq!(seed, current_manifest());
    let project: Manifest = toml::from_str(&seed).unwrap();
    assert_eq!(project.format, FORMAT_VERSION);
    project.check_format().unwrap();
}

pub fn files() -> Seeds {
    let manifest = "format = 4\nid = \"6f0c8a52-6f0b-4c56-9b1c-0d9d1a3f7a11\"\ntitle = \"T\"\nauthor = \"A\"\n\n\
                    [export]\nbyline = \"B\"\ninclude = \"draft\"\n\n[goals]\nwords = 10\ndeadline = \"2027-01-01\"\n\n\
                    [[manuscript.level]]\nid = \"act\"\nname = \"Act\"\nrequired = true\nin_book = false\n\n\
                    [[manuscript.level]]\nid = \"chapter\"\nname = \"Chapter\"\n";
    let kind = "name = \"Ship\"\nplural = \"ships\"\n\n[[field]]\nkey = \"captain\"\nkind = \"ref\"\nto = \"character\"\n";
    bytes([
        format!("0{SCENE}"),
        format!("0{SCENE_HTML}"),
        format!("0{SPREAD}"),
        format!("0{DRAFT}"),
        "0[]{.para style=letter first=-14}[Mára [🪶 *nest*]{.run size=17}]{.run color=#1256AB}".into(),
        "0[half *cross]{.run font=Source+Serif+4}* [bad]{.run color=<bad>}".into(),
        "0<body><p style=\"text-align:center;\"><span style=\"--lh-strike:0.06em;\">水</span></p></body>".into(),
        format!("1{ENTITY}"),
        format!("1{}", sample!("codex/events/mara-arrives.md")),
        format!("2{EVENT}"),
        format!("3{FACT}"),
        format!("4{THREAD}"),
        format!("5{manifest}"),
        format!("5{}", current_manifest()),
        format!("6{}", sample!("manuscript/structure.toml")),
        format!("6{BINDER}"),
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

pub fn views() -> Seeds {
    bytes([
        r#"version = 1
id = "mara"
name = "Mara's scenes"
source = "scenes"
columns = ["title", "words"]
filter = [{field = "pov", op = "eq", value = "mara-voss"}]
order = "-words"
[interaction]
select = "open-scene""#,
        r#"version = 1
id = "chapters"
name = "Chapter length"
source = "scenes"
group_by = ["chapter"]
measure = "sum(words)"
[chart]
type = "bar"
x = "chapter"
y = "value"
[chart.y_axis]
min = 0
label = "Words""#,
        r#"version = 1
id = "pace"
name = "Scene lengths"
scope = "project"
[sources.lengths]
source = "scenes"
order = "manuscript"
[scales.position]
type = "manuscript-words"
[scales.length]
type = "numeric"
min = 0
[[layers]]
source = "lengths"
mark = "line"
x = {field = "scene", scale = "position"}
y = {field = "words", scale = "length"}
points = true
[[layers]]
source = "lengths"
mark = "text"
x = {field = "scene", scale = "position"}
y = {field = "words", scale = "length"}
label = {field = "title"}
size = {value = 12}"#,
    ].map(str::to_owned))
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
        format!("3000000100111212031411512{BINDER}"),
    ])
}

pub fn diffs() -> Seeds {
    bytes([
        format!("0{}", joined(&[ENTITY, &ENTITY.replace("Mara", "Nell")])),
        format!("1{}", joined(&[FACT, &FACT.replace("knows", "suspects")])),
        format!("2{}", joined(&["one two three\nfour\nfive\n", "one 2 three\nfour\nsix\nfive"])),
        format!("3{}", joined(&[SCENE_HTML, &SCENE_HTML.replace("Night", "Day").replace("left.", "stayed.")])),
        format!("3{}", joined(&["", SCENE])),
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
    seeds.push(export::docx(&empty_book(), &ManuscriptOptions::default()).expect("DOCX seed"));
    seeds
}

pub fn odt() -> Seeds {
    let namespaces = r#"xmlns:o="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:t="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:s="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:f="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0""#;
    let content = format!(r#"<o:document-content {namespaces}>
<o:automatic-styles>
<s:style s:family="text" s:name="Both" s:parent-style-name="Bold"><s:text-properties f:font-style="italic"/></s:style>
</o:automatic-styles>
<o:body><o:text>
<t:h t:outline-level="1">Night</t:h>
<t:p t:style-name="P">A<t:s/>new <t:span t:style-name="Both">moon</t:span>.<o:annotation><t:p>Comment</t:p></o:annotation></t:p>
<t:p t:style-name="Quotations">Dear<t:tab/>Mara,<t:line-break/>Run.<t:note><t:note-body><t:p>Why?</t:p></t:note-body></t:note></t:p>
</o:text></o:body></o:document-content>"#);
    let styles = format!(r#"<o:document-styles {namespaces}>
<s:style s:family="text" s:name="Bold"><s:text-properties f:font-weight="bold"/></s:style>
<s:style s:family="paragraph" s:name="P"><s:paragraph-properties f:text-align="center" f:break-before="page"/></s:style>
</o:document-styles>"#);
    let mut seeds = bytes([joined(&[&content, &styles]), content]);
    seeds.push(export::odt(&empty_book(), &ManuscriptOptions::default()).expect("ODT seed"));
    seeds
}

fn empty_book() -> Book {
    Book {
        id: uuid::Uuid::nil(),
        title: "T".into(),
        author: "A".into(),
        byline: "A".into(),
        language: "en-US".into(),
        scene_break: "#".into(),
        divisions: Vec::new(),
        navigation: Default::default(),
        chapters: Vec::new(),
        notes: Vec::new(),
        assets: std::collections::BTreeMap::new(),
        missing_assets: Vec::new(),
    }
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
read_document {"scene":"untitled-scene"}"#,
        r#"list_entries {"type":"character"}
read_entry {"id":"mara-voss"}
search {"query":"letter"}
list_mentions {"entity":"mara-voss"}
get_timeline {}
get_knowledge {"fact":"tobin-owes-the-guild"}"#,
        r#"begin_task {"title":"Tidy"}
upsert_entry {"type":"character","name":"Nell","fields":{"aliases":["N"],"role":"ally"},"prose":"Tall."}
add_annotation {"scene":"untitled-scene","kind":"comment","paragraph":1,"quote":"nobody","body":"Nice."}
upsert_event {"title":"Nell arrives","time":{"at":"1182-03-14"},"participants":["mara-voss"]}
end_task {}"#,
        r#"upsert_fact {"statement":"Nell lies","states":{"mara-voss":[{"state":"knows","at_scene":"the-letter"}]}}
upsert_thread {"title":"Nell's lie","kind":"subplot","events":["mara-arrives"]}
upsert_type {"id":"vehicle-ship","parent":"vehicle","name":"Ship","fields":[{"key":"captain","kind":"ref","to":"character"}]}
get_threads {}
list_stale {}
list_suggestions {}"#,
        r#"add_issue {"kind":"loose-end","summary":"The bell.","locations":[{"scene":"untitled-scene","quote":"a bell was ringing","note":"Why?"}],"records":["event:mara-arrives"]}
update_issue {"id":"the-bell","summary":"Which bell?","add_locations":[{"scene":"the-letter","quote":"It was short"}]}
list_issues {"status":"all"}
{"jsonrpc":"2.0","id":3,"method":"prompts/list"}
{"jsonrpc":"2.0","id":4,"method":"prompts/get","params":{"name":"find_problems","arguments":{"scope":"chapter-1","kinds":"plot-hole"}}}
update_issue {"id":"the-bell","withdraw":true}"#,
        r#"list_datasets {}
describe_dataset {"source":"scenes"}
query_dataset {"source":"scenes","filter":[{"field":"pov","op":"eq","value":"mara-voss"}],"group_by":["chapter"],"measure":"sum(words)","page":{"limit":2}}
list_views {}
preview_view {"definition":"version=1\nid='pace'\nname='Pace'\nsource='scenes'\n[chart]\ntype='line'\nx='start_words'\ny='words'"}
propose_view {"definition":"version=1\nid='mara'\nname='Mara'\nsource='scenes'","reason":"Review the draft"}"#,
        r#"upsert_unit {"id":"league","dimension":"length","value":5,"in_unit":"km"}
upsert_travel_mode {"id":"raft","name":"Raft","max_speed":"5 km/h"}
upsert_coordinate_frame {"id":"map","name":"Map","unit":"km"}
upsert_entry {"type":"location","name":"Ashwatch"}
upsert_route {"id":"road","from":"dockside","to":"ashwatch","length":"5 km"}
estimate_travel {"from":"dockside","to":"ashwatch"}"#,
        r#"get_world_travel {}
audit_travel {}
add_issue {"kind":"continuity","summary":"Mara arrives","locations":[{"scene":"untitled-scene","quote":"nobody","paragraph":1},{"entry":"mara-voss","slot":"field","key":"role"}]}
reply_to_issue {"id":"mara-arrives","body":"Check the opening."}
suggest_entry_change {"entry":"mara-voss","fields":{"role":"rival"},"reason":"Her first scene","issue":"mara-arrives"}
add_annotation {"scene":"untitled-scene","kind":"suggestion","quote":"nobody","paragraph":1,"position":"after","replacement":" at all","issue":"mara-arrives"}"#,
    ]
    .map(str::to_owned))
}
