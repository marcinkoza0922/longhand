//! A travel deletion goes through the same Issues review as a record edit.

use longhand_core::agent::{Agent, TravelDeletion};
use longhand_core::world::UNITS_FILE;

use super::{ReviewKey, TestAppContext, fs, reveal, run, selected, setup};

#[gpui::test]
fn accepting_a_travel_deletion_preserves_the_other_units(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let path = root.join(UNITS_FILE);
    let unit = |id| {
        format!(
            "[[unit]]\nid = \"{id}\"\nsingular = \"{id}\"\ndimension = \"length\"\nvalue = 2.0\nin_unit = \"km\"\n"
        )
    };
    let kept = format!("# Local measurement\n{}", unit("march"));
    let original = format!("{}\n{kept}", unit("league"));
    fs::write(&path, &original).unwrap();
    let key = workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        let agent = Agent::from_client_name("Editor");
        let (id, _) = ws
            .project
            .suggest_travel_deletion(&agent, TravelDeletion::Unit("league".into()))
            .unwrap();
        ws.review_changed(cx);
        ReviewKey::Record(id)
    });
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    run(cx, "ctrl-shift-r");
    reveal(&workspace, cx, key);
    assert!(
        selected(&workspace, cx)
            .proposal
            .as_ref()
            .unwrap()
            .record
            .contains("league")
    );
    run(cx, "ctrl-alt-a");
    assert_eq!(fs::read_to_string(&path).unwrap().trim(), kept.trim());
    workspace.read_with(cx, |ws, _| {
        let units = ws.project.units().custom();
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].id, "march");
    });
}
