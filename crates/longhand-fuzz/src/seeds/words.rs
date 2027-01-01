//! Dictionary entries for mutating the seeds and corpus.

use crate::SEPARATOR;

pub const MARKDOWN: &[&str] = &[
    "- - -", "[]{.para ", "]{.run ", "align=center", "bold=yes", "style=", "color=#", "size=", "highlight=", "⟪table:2⟫", "⟪grid:2⟫", "⟫⟪", "⟪/⟫",
    "![", "](media/", "){.plate", "){.spread", "::: spread ", "::: right\n", "::: left\n", "width=", "height=", "caption=", "fit=cover", "placement=break",
    "\n\n", "\n", "*", "**", "***", "* * *", "_", "__", "`", "```\n", "~~~\n", "# ", "## ", "> ", ">", "- ", "1. ", "\\\n",
    "  \n", "---\n", "===\n", "[^1]", "[^1]: ", "[^", "]: ", "    ", "::: centered\n", ":::\n", "::: x\n", "[", "]{.smallcaps}",
    "]{.x}", "](", "<b>", "</b>", "<!--", "-->", "&amp;", "&#", "|", "|---|\n", "~", "^", "$", "\u{a0}", "“", "”", "‘", "’", "—", "…",
    "é", "\u{301}", "\u{200b}", "\u{feff}", "\r\n", "\t", "\u{c}", "Chapter ", "\\newpage\n", "* [ ] ", "\n=====\n",
];

pub const JSON: &[&str] = &[
    "\"id\":", "\"kind\":", "\"comment\"", "\"suggestion\"", "\"link\"", "\"no-link\"", "\"anchor\":", "\"quote\":",
    "\"todo\"", "\"provisional\"", "\"next-time\"", "\"cut\"", "\"scene-version\"", "\"reader-highlight\"", "\"expected\":",
    "\"prefix\":", "\"suffix\":", "\"hint\":", "\"body\":", "\"replacement\":", "\"target\":", "\"reply_to\":", "\"issue\":",
    "\"original\":", "\"status\":", "\"open\"", "{", "}", "null", "\\u00e9", "\\n", "\n=====\n", "é", "…",
];

pub const REGEX: &[&str] = &[
    "(?i)", "(?s)", "(?m)", "(?x)", "\\b", "\\B", "\\w+", "\\W*", "\\pL", "[^a]", ".*?", "^", "$", "\\A", "\\z", "|", "(?<a>", ")", "$a",
    "${a}", "$1", "$$", "{2,}", "\\n", "\n=====\n", "İ", "ß", "ſ", "K", "é", "\u{301}", "’s", "'s",
];

pub const FILES: &[&str] = &[
    "reveal_after_page_turn", "show_in_contents = ", "[manuscript.books.harbour]", "[styles.thought]", "format = ", "byline = ", "cover = ",
    "<template id=\"longhand\">", "</template>", "visible_break: true", "<body>", "</body>", "<p>", "</p>", "<hr/>", "<hr data-break=\"- - -\"/>",
    "<em>", "</em>", "<span style=\"", "</span>", "<figure ", "</figure>", "<img ", "src=\"../../media/", "alt=\"", "data-width=", "data-height=",
    "<table><tbody>", "<tr>", "<td>", "</td>", "data-note=", "[]{.para ", "]{.run ", "::: spread ", "::: right\n", "](media/",
    "[[section]]\n", "level = ", "role = ", "hint = ", "in = ", "excluded = ", "opening = ", "scenes = ", "folder", "document", "manuscript", "section",
    "---\n", "...\n", "id: ", "title: ", "time: ", "at: ", "threads: ", "aliases: ", "type: ", "name: ", "|\n  ", ">-\n  ", "- ", "{ }",
    "[]", "null", "~", "true", "!!str ", "&a ", "*a", "<<: ", "# ", "'", "\"", "\\n", "\\u0085", "\u{2028}", "\u{85}", "\r\n", "\t", " = ",
    "[[state]]\n", "changes = ", "[time]\n", "after = { event = \"a\" }", "\"\"\"", "'''", "[[month]]\n", "days = ", "[leap]\n",
    "every = ", "4294967295", "9223372036854775807", "-1", "1e400", "nan", "1979-05-27", "0x", "\n=====\n", "T23:59:59", "color0 #", "#fff",
    "palette = ", "[palette]\n", "[colors]\n", "inherits = ", "modifiers = ", "\"ui.text\"",
];

pub const VIEWS: &[&str] = &[
    "version = 1", "source = ", "scope = ", "book = ", "columns = ", "group_by = ", "measure = ", "order = ", "window = ",
    "filter = ", "field = ", "op = ", "value = ", "scale = ", "moving_average(words)", "count()", "sum(words)", "scenes",
    "issues", "reviews", "mentions", "current-book", "project", "[chart]", "[chart.x_axis]", "[chart.y_axis]", "type = ",
    "[sources.lengths]", "[scales.position]", "[[layers]]", "mark = ", "manuscript-words", "numeric", "categorical",
    "x = ", "y = ", "x2 = ", "y2 = ", "label = ", "size = ", "min = ", "max = ", "nan", "inf", "-1",
];

pub const ODT: &[&str] = &[
    "PK", "content.xml", "styles.xml", SEPARATOR, "<o:body>", "<o:text>", "<t:h>", "</t:h>", "<t:p>", "</t:p>",
    "<t:span>", "</t:span>", "<t:line-break/>", "<t:s/>", "<t:tab/>", "<t:note>", "<t:note-body>", "<o:annotation>",
    "<t:tracked-changes>", "<t:change/>", "<t:hidden-text/>", "t:style-name=", "t:outline-level=", "Quotations",
    "<s:style ", "s:parent-style-name=", "s:family=", "s:name=", "<s:paragraph-properties ", "<s:text-properties ",
    "f:break-after=", "f:font-weight=", "f:font-style=", "f:text-align=", "bold", "italic", "center", "&amp;", "&#x0;",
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
    "list_datasets", "describe_dataset", "query_dataset", "list_views", "preview_view", "propose_view", "reply_to_issue", "suggest_entry_change",
    "get_world_travel", "audit_travel", "estimate_travel", "upsert_route", "upsert_unit", "upsert_travel_mode", "upsert_coordinate_frame",
    "\"definition\":", "\"source\":", "\"filter\":", "\"measure\":", "\"group_by\":", "\"page\":", "\"entry\":", "\"issue\":", "\"reason\":",
    "\"slot\":", "\"replacement\":", "\"from\":", "\"to\":", "\"length\":", "\"untitled-scene\"",
    "project_info", "list_structure", "read_document", "list_types", "list_entries", "read_entry", "search", "list_mentions",
    "list_annotations", "get_timeline", "get_knowledge", "get_threads", "list_stale", "upsert_event", "upsert_fact", "upsert_thread",
    "upsert_entry", "upsert_type", "add_annotation", "resolve_annotation", "list_suggestions", "begin_task", "end_task",
    "list_issues", "add_issue", "update_issue", "\"locations\":", "\"summary\":", "\"plot-hole\"", "\"the-red-ink\"",
    "\"id\":", "\"scene\":", "\"paragraph\":", "\"quote\":", "\"fields\":", "\"time\":", "\"at\":", "\"after\":", "\"offset\":", "\"calendar\":",
    "\"states\":", "\"changes\":", "\"who\":", "\"aliases\":", "\"prose\":", "null", "[]", "{}", "-1", "1e99", "\"../x\"", "\"mara-voss\"",
    "\"the-letter\"", "\"\\u0000\"", "\"\\n---\\n\"", "\"1182-03-14\"", "\n",
];
