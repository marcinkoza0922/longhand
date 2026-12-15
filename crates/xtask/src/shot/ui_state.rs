//! The UI state file that makes Longhand open the item to shoot, with the
//! layout and view state the options ask for.

/// The UI state file that makes Longhand open `item` (and the bottom panel
/// at `panel`).
pub(super) fn ui_state(item: &str, view: &str, panel: Option<&str>) -> String {
    let mut table = toml::Table::new();
    // The manual and Settings are one binder id each; where they are open
    // is the view's state: `manual:keyboard.md#pickers`, `settings:Key bindings`.
    let place = [("manual:", "manual", "location"), ("settings:", "settings", "page")]
        .into_iter()
        .find_map(|(prefix, view, key)| item.strip_prefix(prefix).map(|rest| (prefix, view, key, rest)));
    match place {
        Some((prefix, view, key, rest)) => {
            table.insert("item".into(), prefix.into());
            if !rest.is_empty() {
                let state = toml::Table::from_iter([(key.to_owned(), toml::Value::from(rest))]);
                table.insert("views".into(), toml::Table::from_iter([(view.to_owned(), state.into())]).into());
            }
        }
        None => {
            table.insert("item".into(), item.into());
        }
    }
    table.insert("cursor".into(), 0.into());
    table.insert("view".into(), view.into());
    table.insert("hide_binder".into(), false.into());
    table.insert("hide_inspector".into(), false.into());
    if let Some(tab) = panel {
        table.insert("show_bottom_panel".into(), true.into());
        table.insert("bottom_tab".into(), tab.into());
    }
    toml::to_string(&table).expect("plain values serialize")
}

/// UI state with the panels hidden and what a story view remembers.
pub(super) fn with_layout(state: &str, item: &str, hide_panels: bool, view_state: &[(String, String)]) -> String {
    let mut table: toml::Table = state.parse().expect("ui_state writes TOML");
    if hide_panels {
        table.insert("hide_binder".into(), true.into());
        table.insert("hide_inspector".into(), true.into());
    }
    if let (Some(view), false) = (item.strip_prefix("view:"), view_state.is_empty()) {
        let values = view_state.iter().map(|(key, value)| {
            let parsed = format!("v = {value}").parse::<toml::Table>().ok().and_then(|mut t| t.remove("v"));
            (key.clone(), parsed.unwrap_or_else(|| value.as_str().into()))
        });
        let views = toml::Table::from_iter([(view.to_owned(), toml::Value::Table(values.collect()))]);
        table.insert("views".into(), views.into());
    }
    toml::to_string(&table).expect("plain values serialize")
}
