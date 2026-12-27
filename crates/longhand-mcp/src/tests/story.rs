//! The story tools on the sample project of `crates/longhand-core/sample`: a
//! calendar of its own, events, facts and threads of every provenance, and
//! two stale records.

use std::fs;
use std::path::Path;

use longhand_core::Project;
use longhand_core::vcs::Vcs;
use serde_json::{Value, json};

use super::Harness;
use crate::Options;

/// The xtask sample (as `cargo xtask shot` makes it), committed.
fn story_harness() -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("harbour");
    let project = Project::create(&root, "Harbour").unwrap();
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../longhand-core/sample"), project.root());
    let manifest = root.join(longhand_core::manifest::MANIFEST_FILE);
    let mut table: toml::Table = fs::read_to_string(&manifest).unwrap().parse().unwrap();
    table.insert("timeline".into(), toml::Table::from_iter([("calendar".to_owned(), "calder".into())]).into());
    fs::write(&manifest, toml::to_string(&table).unwrap()).unwrap();
    let project = Project::open(&root).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let mut vcs = Vcs::open_or_init(&root).unwrap();
    let author = vcs.author(&project.manifest.author);
    vcs.commit_all(Some("Sample project"), &author, &project.manifest.versioning).unwrap();
    Harness::serve(dir, root, project, Options::default())
}

fn copy_dir(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// Change a scene's prose on disk, as the writer does.
fn revise_scene(h: &Harness, scene: &str, extra: &str) {
    let path = h.root.join(format!("manuscript/scenes/{scene}.html"));
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("</body>", &format!("<p>{extra}\n</p>\n</body>"))).unwrap();
}

fn file(h: &Harness, path: &str) -> String {
    fs::read_to_string(h.root.join(path)).unwrap()
}

/// The proposal id in a write's text: "… suggestion `p-…` …".
fn proposal_id(text: &str) -> String {
    let at = text.find("suggestion `p-").expect("a proposal") + "suggestion `".len();
    text[at..].split('`').next().unwrap().to_owned()
}

// ---- Tool definitions ---------------------------------------------------------

/// Check a schema against the JSON Schema keywords the server uses: known
/// keywords only, valid types, `required` naming properties, enum values of
/// the declared type, and subschemas likewise.
fn check_schema(schema: &Value, at: &str) {
    const TYPES: &[&str] = &["string", "number", "integer", "boolean", "object", "array", "null"];
    let object = schema.as_object().unwrap_or_else(|| panic!("{at}: a schema is an object"));
    let types: Vec<&str> = match object.get("type") {
        None => Vec::new(),
        Some(Value::String(t)) => vec![t.as_str()],
        Some(Value::Array(list)) => {
            assert!(!list.is_empty(), "{at}: empty type list");
            list.iter().map(|t| t.as_str().unwrap_or_else(|| panic!("{at}: type names are strings"))).collect()
        }
        Some(other) => panic!("{at}: type is {other}"),
    };
    for t in &types {
        assert!(TYPES.contains(t), "{at}: unknown type {t}");
    }
    for (key, value) in object {
        match key.as_str() {
            "type" => {}
            "description" => assert!(value.is_string(), "{at}: description"),
            "minLength" => assert!(types.contains(&"string") && value.is_u64()),
            "oneOf" => {
                for sub in value.as_array().unwrap() {
                    check_schema(sub, at);
                }
            }
            "not" => check_schema(value, at),
            "minimum" => assert!(value.is_number(), "{at}: minimum"),
            "maximum" => {
                let max = value.as_f64().unwrap_or_else(|| panic!("{at}: maximum must be numeric"));
                if let Some(min) = object.get("minimum").and_then(Value::as_f64) {
                    assert!(min <= max, "{at}: minimum exceeds maximum");
                }
            }
            "properties" => {
                for (name, sub) in value.as_object().unwrap_or_else(|| panic!("{at}: properties")) {
                    check_schema(sub, &format!("{at}.{name}"));
                }
            }
            "required" => {
                for name in value.as_array().unwrap_or_else(|| panic!("{at}: required")) {
                    let name = name.as_str().unwrap();
                    assert!(object.get("properties").is_none_or(|p| p.get(name).is_some()), "{at}: requires {name}");
                }
            }
            "additionalProperties" => match value {
                Value::Bool(_) => {}
                sub => check_schema(sub, &format!("{at}.*")),
            },
            "minItems" | "maxItems" => {
                assert!(types.contains(&"array") && value.is_u64(), "{at}: {key} needs a nonnegative array bound");
                if let (Some(min), Some(max)) = (object.get("minItems"),object.get("maxItems")) {
                    assert!(min.as_u64() <= max.as_u64(), "{at}: minItems exceeds maxItems");
                }
            }
            "items" => check_schema(value, &format!("{at}[]")),
            "enum" => {
                let values = value.as_array().unwrap_or_else(|| panic!("{at}: enum"));
                assert!(!values.is_empty(), "{at}: empty enum");
                for v in values {
                    let kind = match v {
                        Value::String(_) => "string",
                        Value::Bool(_) => "boolean",
                        Value::Null => "null",
                        Value::Number(_) => "number",
                        Value::Array(_) => "array",
                        Value::Object(_) => "object",
                    };
                    assert!(types.is_empty() || types.contains(&kind), "{at}: enum value {v} isn't a {types:?}");
                }
            }
            other => panic!("{at}: unexpected keyword {other}"),
        }
    }
}

#[test]
fn every_tool_has_a_valid_schema() {
    let mut h = story_harness();
    let response = h.request("tools/list", json!({}));
    let tools = response["result"]["tools"].as_array().unwrap();
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        let schema = &tool["inputSchema"];
        check_schema(schema, name);
        assert_eq!(schema["additionalProperties"], false, "{name}");
    }
    let description = |name: &str| {
        let tool = tools.iter().find(|t| t["name"] == name).unwrap();
        tool["description"].as_str().unwrap().to_owned()
    };
    for name in ["upsert_event", "upsert_fact", "upsert_thread"] {
        let text = description(name);
        for needle in ["`sources`", "suggestion", "`human`", "null removes"] {
            assert!(text.contains(needle), "{name} lacks {needle}: {text}");
        }
    }
    let event = description("upsert_event");
    for needle in ["\"1182-03-14\"", "\"from\": \"1182-03\"", "\"offset\": \"2d\"", "\"calendar\"", "\"label\""] {
        assert!(event.contains(needle), "{needle}: {event}");
    }
    let fact = description("upsert_fact");
    for needle in ["believes_false", "\"@reader\"", "at_scene", "\"from\": \"start\""] {
        assert!(fact.contains(needle), "{needle}: {fact}");
    }
    assert!(description("upsert_entry").contains("`sources`"));
    assert!(description("list_stale").contains("read_document"));
}

mod reading;
mod stale;
mod writing;
