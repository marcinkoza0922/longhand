//! Compare the MCP result and links with the exact same core request.

use super::*;
use longhand_core::dataset::{self, Page, Query};

#[test]
fn dataset_tools_are_read_only_and_include_revision_and_evidence() {
    let mut h = Harness::new();
    assert!(h.ok("list_datasets", json!({})).contains("scenes"));
    assert!(h.ok("describe_dataset", json!({"source":"scenes"})).contains("start_words"));
    let args = json!({
        "source":"scenes", "group_by":["chapter"], "measure":"sum(words)", "order":"manuscript",
        "filter":[{"field":"pov","op":"eq","value":"mara-voss"}],
    });
    let q: Query = serde_json::from_value(args.clone()).unwrap();
    let expected = dataset::query(h.server.project(), &q, &Page::default()).unwrap();
    let actual: Value = serde_json::from_str(&h.ok("query_dataset", args)).unwrap();
    assert_eq!(actual, json!(expected));
    assert_eq!(actual["rows"][0]["sources"][0]["id"], "dockside");
    assert!(h.err("query_dataset", json!({"source":"scenes","page":{"limit":999}})).contains("200"));
    assert!(h.err("query_dataset", json!({"source":"scenes","measure":"run(words)"})).contains("sum"));
    assert!(h.err("query_dataset", json!({"source":"scenes","page":{"revision":"old"}})).contains("changed"));
}
