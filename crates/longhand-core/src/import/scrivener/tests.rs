//! Tests for Scrivener import, on the fixture projects.
//! This file holds the shared helpers; the tests are in `fixtures`, `crafted` and `units`.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::*;
use crate::import::{PlannedScene, PlannedSection};

mod crafted;
mod fixtures;
mod units;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scrivener").join(name)
}

fn layout(plan: &ImportPlan) -> Vec<(String, Vec<String>)> {
    plan.chapters.iter().map(|c| (c.title.clone(), c.scenes.iter().map(|s| s.title.clone()).collect())).collect()
}

fn scene<'a>(plan: &'a ImportPlan, title: &str) -> &'a PlannedScene {
    plan.chapters
        .iter()
        .flat_map(|c| &c.scenes)
        .find(|s| s.title == title)
        .unwrap_or_else(|| panic!("no scene {title}"))
}

fn note<'a>(plan: &'a ImportPlan, path: &str) -> &'a str {
    &plan.notes.iter().find(|n| n.path == Path::new(path)).unwrap_or_else(|| panic!("no note {path}")).text
}

fn extra(pairs: &[(&str, serde_json::Value)]) -> BTreeMap<String, serde_json::Value> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

fn owned(items: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    items.iter().map(|(c, s)| (c.to_string(), s.iter().map(|s| s.to_string()).collect())).collect()
}


/// A `.scriv` folder in a temporary directory: `binder` is the inside of
/// `<Binder>`, `files` are written relative to the folder.
fn project(binder: &str, files: &[(&str, &[u8])]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let scriv = tmp.path().join("Test.scriv");
    std::fs::create_dir_all(&scriv).unwrap();
    let scrivx = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<ScrivenerProject Version="2.0"><Binder>{binder}</Binder>
<LabelSettings><Labels><Label ID="-1">No Label</Label></Labels></LabelSettings>
<StatusSettings><StatusItems><Status ID="-1">No Status</Status><Status ID="0">revised</Status><Status ID="1">Outline</Status></StatusItems></StatusSettings>
</ScrivenerProject>"#
    );
    std::fs::write(scriv.join("Test.scrivx"), scrivx).unwrap();
    for (path, bytes) in files {
        let path = scriv.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    (tmp, scriv)
}

/// A binder item; `attrs` like `UUID="…"`, `inner` its children.
fn item(attrs: &str, kind: &str, title: &str, inner: &str) -> String {
    item_with(attrs, kind, title, "", inner)
}

/// A binder item with more metadata.
fn item_with(attrs: &str, kind: &str, title: &str, meta: &str, inner: &str) -> String {
    format!(
        r#"<BinderItem {attrs} Type="{kind}"><Title>{title}</Title><MetaData><IncludeInCompile>Yes</IncludeInCompile>{meta}</MetaData>{inner}</BinderItem>"#
    )
}

fn children(items: &[String]) -> String {
    format!("<Children>{}</Children>", items.concat())
}

fn draft(items: &[String]) -> String {
    item(r#"UUID="D""#, "DraftFolder", "Draft", &children(items))
}
