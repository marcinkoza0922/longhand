//! Headless custom views and pending planning changes. No acceptance tool.

use super::{Args, Server, Tool, ToolResult};
use base64::Engine as _;
use longhand_core::{
    Slug,
    fields::Field,
    proposal::Proposal,
    views::{self, View},
};
use serde_json::{Value, json};

fn pending(args: &Args) -> Result<Vec<Slug>, String> {
    args.raw()
        .get("pending")
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .map(Option::unwrap_or_default)
        .map_err(|e| e.to_string())
}

fn dependencies() -> Value {
    json!({"type":"array","maxItems":256,"items":{"type":"string"},
        "description":"Explicit proposal IDs for pending definitions and assessments. Omitted proposals are excluded."})
}

fn view_args(write: bool) -> Value {
    let mut properties = json!({
        "definition":{"type":"string","description":"Full version 1 view TOML. See list_views for examples."},
        "book":{"type":"string","description":"Manuscript ID to resolve current-book in a series."},
        "pending":dependencies()
    });
    if write && let Some(map) = properties.as_object_mut() {
        map.insert("reason".into(), json!({"type":"string"}));
    }
    properties
}

fn submit(server: &mut Server, drafts: &[Proposal]) -> ToolResult {
    let mut ids = Vec::new();
    for p in drafts {
        server.project.submit_plan(p).map_err(|e| format!("Already submitted {ids:?}. {e}"))?;
        server.record_write([Proposal::file_path(&p.id)], format!("Proposed {} ({})", p.path, p.id));
        ids.push(&p.id);
    }
    Ok(json!({"pending":ids,"status":"Awaiting writer review"}).to_string())
}

fn preview(server: &mut Server, args: &Args) -> ToolResult {
    let view = View::parse(args.required_str("definition")?)?;
    let pending = pending(args)?;
    let book = args.slug("book")?;
    let result = server.project.preview_pending(&view, book.as_ref(), &pending).map_err(|e| e.to_string())?;
    let mut tables = result.tables;
    for table in tables.values_mut() {
        table.rows.truncate(10);
        for row in &mut table.rows {
            row.sources.truncate(5);
        }
    }
    let marks = result.graphic.hits.len();
    let mut summary = json!({"name":view.name,"scope":view.query.scope,"book":tables.values().next().and_then(|t| t.book.as_ref()),
        "pending":pending,"warnings":result.warnings,"marks":marks,"sources":tables,
        "summary":format!("{marks} marks. Up to ten rows and five links per row shown per source. Use query_dataset for details.")
    }).to_string();
    if marks > 0 {
        let png = result.graphic.png(&views::Palette::default())?;
        // JSON is one line. The transport sends the PNG in a separate MCP image block.
        summary.push('\n');
        base64::engine::general_purpose::STANDARD.encode_string(png, &mut summary);
    }
    Ok(summary)
}

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "list_views",
        title: "Discover custom views",
        read_only: true,
        description: "List saved views, typed planning fields, supported graphics and bindings. Use describe_dataset for query columns and get_style_sheet for editorial guidance.",
        required: &[],
        properties: || json!({}),
        run: |s, _| {
            let saved = s
                .project
                .views()
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|v| json!({"id":v.id,"definition":v.text,"warning":v.definition.err()}))
                .collect::<Vec<_>>();
            Ok(json!({"views":saved,"fields":s.project.manifest.manuscript.fields,
                "charts":views::Kind::ALL, "marks":["point","line","rectangle","text","arrow","path","bar","network"],
                "scales":["numeric","categorical","calendar","manuscript-scenes","manuscript-words"],
                "bindings":"Layers use source, mark, x, y, optional x2, y2, label, size, color, group, points, hidden and select. Positions take {field, scale} or {value, scale}. Other bindings take {field} or {value}. Scene IDs resolve on manuscript scales. Select open-scene, open-record, open-passage or inspect.",
                "limits":{"layers":views::MAX_LAYERS,"rows":views::MAX_ROWS,"marks":views::MAX_MARKS},
                "example":"version=1\nid='pace'\nname='Pace'\nsource='scenes'\nscope='current-book'\n[chart]\ntype='line'\nx='start_words'\ny='words'\npoints=true\npoint_color='pov'",
                "layered":"version=1\nid='cast'\nname='Cast'\n[sources.cast]\nsource='mentions'\n[scales.words]\ntype='manuscript-words'\n[scales.person]\ntype='categorical'\n[[layers]]\nsource='cast'\nmark='point'\nx={field='word_offset',scale='words'}\ny={field='entry',scale='person'}\nselect='open-passage'"
            }).to_string())
        },
    },
    Tool {
        name: "preview_view",
        title: "Preview a custom view",
        read_only: true,
        description: "Validate a TOML definition on saved data and explicitly named pending proposals in memory. Returns the effective scope, sample rows, warnings and a PNG for graphics. Writes nothing.",
        required: &["definition"],
        properties: || view_args(false),
        run: preview,
    },
    Tool {
        name: "propose_field",
        title: "Propose a planning field",
        read_only: false,
        description: "Suggest a complete new or revised field for writer review. Reuse compatible fields. Include help explaining each option. Never changes the manuscript or its schema directly.",
        required: &["field", "reason"],
        properties: || {
            json!({"reason":{"type":"string"},"field":{
                "type":"object","additionalProperties":false,"required":["target","key","name","kind"],"properties":{
                    "target":{"type":"string","description":"scene or level:<id>"},"key":{"type":"string"},"name":{"type":"string"},
                    "kind":{"enum":["text","longtext","number","enum","list","bool","date","ref","scene","section"]},
                    "help":{"type":"string"},"options":{"type":"array","items":{"type":"string"}},"to":{"type":"string"},
                    "multiple":{"type":"boolean"},"min":{"type":"number"},"max":{"type":"number"}
                }
            }})
        },
        run: |s, a| {
            let field: Field =
                serde_json::from_value(a.raw().get("field").cloned().unwrap_or_default()).map_err(|e| e.to_string())?;
            if !field.extra.is_empty() {
                return Err("Unknown field attribute.".into());
            }
            let p = s.project.propose_field(&s.agent, &field, a.required_str("reason")?).map_err(|e| e.to_string())?;
            submit(s, &[p])
        },
    },
    Tool {
        name: "propose_field_values",
        title: "Propose planning assessments",
        read_only: false,
        description: "Submit up to 200 individually reviewable cells. Give exact supporting passages from read_scene. Skip missing answers. Include pending field definition IDs, if needed. No direct manuscript writes.",
        required: &["values"],
        properties: || {
            json!({"pending":dependencies(),"values":{
                "type":"array","minItems":1,"maxItems":200,"items":{"type":"object","additionalProperties":false,
                "required":["target","item","key","value","reason","reading","passages"],"properties":{
                    "target":{"type":"string","description":"scene or level:<id>"},"item":{"type":"string"},"key":{"type":"string"},
                    "value":{},"reason":{"type":"string"},"reading":{"enum":["subjective","recorded"]},
                    "passages":{"type":"array","items":{"type":"object","required":["scene","quote"],"properties":{
                        "scene":{"type":"string"},"quote":{"type":"string"},"paragraph":{"type":"integer"},"occurrence":{"type":"integer"}
                    }}}
                }}
            }})
        },
        run: |s, a| {
            let values: Vec<_> = serde_json::from_value(a.raw().get("values").cloned().unwrap_or_default())
                .map_err(|e| e.to_string())?;
            let drafts = s.project.propose_values(&s.agent, &values, &pending(a)?).map_err(|e| e.to_string())?;
            submit(s, &drafts)
        },
    },
    Tool {
        name: "propose_view",
        title: "Propose a custom view",
        read_only: false,
        description: "Queue a validated view and its preview dependencies for writer review. Use preview_view first. The writer can accept the view independently of individual field values.",
        required: &["definition", "reason"],
        properties: || view_args(true),
        run: |s, a| {
            let v = View::parse(a.required_str("definition")?)?;
            let p = s
                .project
                .propose_view(&s.agent, &v, a.slug("book")?, &pending(a)?, a.required_str("reason")?)
                .map_err(|e| e.to_string())?;
            submit(s, &[p])
        },
    },
];
