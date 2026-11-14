//! Freehold: a STEP or IGES file SolidCraft exported has Z up, as Freehold Solid's own do, so
//! neither is offered a stand-up; another program's file is.

use serde_json::json;

/// Whether opening `part.step` with this originating system offers the stand-up.
fn offered(system: &str) -> bool {
    let mut h = crate::scenario::Harness::new();
    h.app.preferences.up_axis = "z".into();
    h.app.preferences.offer_stand_up = true;
    h.app.preferences.stand_up_unknown = crate::prefs::StandUpUnknown::Ask;
    h.app.run("solid.box", json!({"length": 10, "width": 40, "height": 5})).unwrap();
    super::offer(&mut h.app, "part.step", &[], Some(&json!({"system": system})));
    h.app.stand_up.is_some()
}

#[test]
fn files_solidcraft_exported_are_not_offered_a_stand_up() {
    assert!(offered("Example CAD"), "another program's file is offered");
    assert!(!offered("Freehold Solid"), "this program's own export is not");
    assert!(!offered("SolidCraft"), "SolidCraft's export is not either: it has Z up");
}
