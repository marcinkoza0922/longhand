//! `search` with Find in Project's options (`match_case`, `whole_word`,
//! `regex`, `scope`): the same engine as the app
//! (`longhand_core::search`, `docs/design/editor/find-replace.md`), exact
//! matches only, each with its document, field or paragraph, and byte
//! offset. Read-only: agents change prose through suggestions.

use std::fmt::Write as _;

use longhand_core::search::{self, Corpus, DocRef, Field, Hit, Options, Query, QueryError, Scope};
use longhand_core::text::paragraphs;

use crate::read::paragraph_of;
use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};

/// The arguments that ask for an exact search.
pub const KEYS: [&str; 4] = ["match_case", "whole_word", "regex", "scope"];

pub fn search(server: &Server, args: &Args, limit: usize) -> ToolResult {
    let pattern = args.required_str("query")?;
    if args.str("in")?.is_some() {
        return Err("`in` is for the plain search; with match_case, whole_word, regex or scope, use `scope`".into());
    }
    let key = args.str("scope")?.unwrap_or("everything");
    let scope = Scope::from_key(key)
        .ok_or_else(|| format!("Unknown `scope` value `{key}`. Use manuscript, codex, everything, planning or editorial."))?;
    let options = Options {
        match_case: args.bool("match_case")?,
        whole_word: args.bool("whole_word")?,
        regex: args.bool("regex")?,
        preserve_case: false,
    };
    let query = Query::new(pattern, options).map_err(|e| match e {
        QueryError::Empty => "`query` is empty".to_owned(),
        QueryError::Invalid(_) => format!("`query`: {e}"),
    })?;
    let project = server.project();
    let corpus = Corpus::build(project, scope);
    let results = search::search(&corpus, &query);
    let mut how: Vec<&str> = vec![scope.label()];
    for (on, label) in
        [(options.match_case, "match case"), (options.whole_word, "whole word"), (options.regex, "regular expression")]
    {
        if on {
            how.push(label);
        }
    }
    let how = how.join(", ").to_lowercase();
    if results.total == 0 {
        return Ok(format!("No matches for \"{pattern}\" ({how}).\n"));
    }
    let mut out = format!(
        "{} match{} in {} document{} for \"{pattern}\" ({how}). Offsets are bytes into the field's text \
         (a scene’s internal text, including Markdown formatting marks).\n\n",
        results.total,
        if results.total == 1 { "" } else { "es" },
        results.total_docs,
        plural(results.total_docs),
    );
    let mut shown = 0;
    'docs: for doc in &results.docs {
        let paras = corpus.doc(&doc.doc).and_then(|d| d.text(&Field::Prose)).map(paragraphs).unwrap_or_default();
        for hit in &doc.hits {
            if shown == limit {
                break 'docs;
            }
            shown += 1;
            // Writing to a `String` can't fail.
            writeln!(out, "- {}: {}", place(&doc.doc, hit, &paras, project), snippet(hit)).ok();
        }
    }
    if results.total > shown {
        let more = results.total - shown;
        writeln!(
            out,
            "\n{more} more match{} not shown; narrow the query or raise `limit`.",
            if more == 1 { "" } else { "es" }
        )
        .ok();
    }
    Ok(out)
}

/// `scene `dockside` ¶3 at 120`, `entity `mara-voss` alias at 0`.
fn place(doc: &DocRef, hit: &Hit, paras: &[std::ops::Range<usize>], project: &longhand_core::Project) -> String {
    let what = match doc {
        DocRef::Scene(id) => format!("scene `{id}`"),
        DocRef::Section(id) => format!("section `{id}`"),
        DocRef::Entity(id) => {
            let kind = project.entity(id).map(|e| e.meta().kind.to_string()).unwrap_or_default();
            format!("entity `{id}` ({kind})")
        }
        DocRef::Event(id) => format!("event `{id}`"),
        DocRef::Fact(id) => format!("fact `{id}`"),
        DocRef::Thread(id) => format!("thread `{id}`"),
        DocRef::Note(path) => format!("note `{path}`"),
        DocRef::NoteFolder(path) => format!("folder `{path}`"),
        DocRef::Guide(guide) => format!("editorial `{}`", guide.path()),
    };
    let field = match &hit.field {
        Field::Prose if matches!(doc, DocRef::Scene(_)) => format!("¶{}", paragraph_of(paras, &hit.range)),
        Field::Prose => "prose".to_owned(),
        Field::Value(key) | Field::Item(key, _) => format!("field `{key}`"),
        field @ (Field::Name
        | Field::Alias(_)
        | Field::Title
        | Field::Summary
        | Field::Statement
        | Field::Belief(..)
        | Field::ChangeNote(..)) => field.label().to_lowercase(),
    };
    format!("{what} {field} at {}", hit.range.start)
}

fn snippet(hit: &Hit) -> String {
    format!("{}**{}**{}", hit.snippet.before, hit.snippet.matched, hit.snippet.after)
}
