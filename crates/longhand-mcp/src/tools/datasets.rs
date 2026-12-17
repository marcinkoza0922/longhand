//! The same bounded, read-only request and result used in the table preview.

use longhand_core::dataset::{self, Page, Query, Source};
use serde_json::{Value, json};

use super::{Tool, ToolResult};

fn source() -> Value {
    json!({"type":"string", "enum": Source::ALL})
}

fn text(value: &impl serde::Serialize) -> ToolResult {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "list_datasets",
        title: "List manuscript datasets",
        description: "List the tables available for a read-only query, the meaning of each row and the book, section level and Codex type IDs for this project.",
        read_only: true,
        properties: || json!({}),
        required: &[],
        run: |server, _| {
            let p = server.project();
            text(&json!({
                "datasets": Source::ALL.map(|s| json!({"source": s, "row": s.row()})),
                "books": p.manuscripts().map(|s| &s.id).collect::<Vec<_>>(),
                "levels": p.levels().iter().map(|l| &l.id).collect::<Vec<_>>(),
                "entry_types": p.entity_types().map(|(id, _)| id).collect::<Vec<_>>(),
            }))
        },
    },
    Tool {
        name: "describe_dataset",
        title: "Describe a dataset",
        description: "Read the typed columns, units, supported filters, measures and scope rules. Select a level for section fields or an entry_type for Codex fields.",
        read_only: true,
        properties: || json!({"source": source(), "level":{"type":"string"}, "entry_type":{"type":"string"}}),
        required: &["source"],
        run: |server, args| {
            let source = serde_json::from_value(json!(args.required_str("source")?)).map_err(|e| e.to_string())?;
            text(&dataset::describe(server.project(), source, args.slug("level")?.as_ref(), args.slug("entry_type")?.as_ref())?)
        },
    },
    Tool {
        name: "query_dataset",
        title: "Query a manuscript dataset",
        description: "Query a saved revision and return rows and source IDs. Use describe_dataset first. For current-book in a series supply book. Order by manuscript or a column (- for descending). Filter before grouping. For another page send page.revision from the previous result.",
        read_only: true,
        properties: || json!({
            "source":source(), "scope":{"enum":["current-book","project","unplaced"]},
            "book":{"type":"string"}, "level":{"type":"string"}, "entry_type":{"type":"string"},
            "columns":{"type":"array","items":{"type":"string"}},
            "filter":{"type":"array","items":{
                "type":"object","required":["field","op"],"additionalProperties":false,
                "properties":{"field":{"type":"string"},"op":{"enum":["eq","ne","lt","le","gt","ge","contains","missing","present"]},"value":{}}
            }},
            "expand":{"type":"string","description":"Expand this list into one record per item before filtering."},
            "group_by":{"type":"array","items":{"type":"string"}},
            "measure":{"type":"string","description":"For example sum(words), count(), count(pov), moving_average(words) or distance(words)."},
            "order":{"type":"string"}, "window":{"type":"integer","minimum":1,"maximum":1000},
            "page":{"type":"object","additionalProperties":false,"properties":{
                "offset":{"type":"integer","minimum":0}, "limit":{"type":"integer","minimum":1,"maximum":dataset::MAX_PAGE},
                "source_offset":{"type":"integer","minimum":0}, "source_limit":{"type":"integer","minimum":1,"maximum":dataset::MAX_PAGE},
                "revision":{"type":"string"}
            }}
        }),
        required: &["source"],
        run: |server, args| {
            let mut raw = args.raw().clone();
            let page: Page = raw.remove("page").map(serde_json::from_value).transpose().map_err(|e| e.to_string())?.unwrap_or_default();
            let request: Query = serde_json::from_value(Value::Object(raw)).map_err(|e| e.to_string())?;
            text(&dataset::query(server.project(), &request, &page)?)
        },
    },
];
